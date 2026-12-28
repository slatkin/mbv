// One publisher code path serves both MPRIS bus names (design D2/D4): the local
// player's publisher holds `LOCAL_PLAYER_NAME`, and the local Owner's second
// publisher holds `REMOTE_PLAYER_NAME` for the Player owner it follows. A
// publisher holds its name exactly while its `publish` rule says so (the rule
// in `rule.rs`), so no process polls for a free name and no handoff can leave
// a gap.
//
// In test builds the D-Bus-serving machinery below is compiled out: nothing
// may claim an MPRIS bus name on the real session bus from a test process
// (issue #757), so `start_publisher` is only reachable from production.
// Production builds keep full dead-code checking.

#[cfg(not(test))]
use std::collections::HashMap;
use std::path::PathBuf;
#[cfg(not(test))]
use std::sync::{Arc, Mutex};
#[cfg(not(test))]
use std::thread;
#[cfg(not(test))]
use std::time::Duration;

#[cfg(not(test))]
use zbus::zvariant;
#[cfg(not(test))]
use zbus::{connection, interface};

use mbv_ctrl::TransportCommand;
#[cfg(not(test))]
use mbv_ctrl::player::PlayerCommand;
use mbv_ctrl::player::PlayerStatus;
#[cfg(not(test))]
use mbv_emby_model::{TICKS_PER_SECOND, saturating_i64_from_f64};

#[cfg(not(test))]
use claim::NameClaim;
#[cfg(not(test))]
use metadata::make_metadata;
#[cfg(not(test))]
use tick::{SignalCache, emit_changes, read_tick};

#[cfg(not(test))]
mod claim;
#[cfg(not(test))]
mod metadata;
mod rule;
#[cfg(test)]
mod tests;
#[cfg(not(test))]
mod tick;

pub use rule::remote_publishes;

/// The bus name the local player's publisher holds (design D2).
pub const LOCAL_PLAYER_NAME: &str = "org.mpris.MediaPlayer2.mbv";

/// The bus name the publisher of the followed Player owner holds (design D2).
///
/// The MPRIS Bus Name Policy asks for a dot and a unique identifier that does
/// not start with a digit, and one Owner runs per user, so the followed player
/// takes a fixed sibling name: a desktop consumer keeps its state across
/// window restarts.
pub const REMOTE_PLAYER_NAME: &str = "org.mpris.MediaPlayer2.mbv.remote";

#[cfg(not(test))]
struct MediaPlayer2;

#[cfg(not(test))]
#[interface(name = "org.mpris.MediaPlayer2")]
impl MediaPlayer2 {
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn quit(&self) {}
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn raise(&self) {}

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn can_quit(&self) -> bool {
        false
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn can_raise(&self) -> bool {
        false
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn identity(&self) -> &'static str {
        "Emby Browser"
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec![]
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![]
    }
}

/// Everything one MPRIS publisher needs (design D4).
///
/// Each member is a plain closure so callers hand over behavior, not shared
/// state: `status` returns a fresh snapshot per call, `send` delivers one
/// transport command, `publish` answers whether this publisher holds `name`
/// right now (`rule.rs`), and `art` answers the current item's cached cover
/// art. Nothing re-points a publisher any more, so the source needs no lock of
/// its own: only the snapshot the property getters read is shared.
pub struct PublisherConfig {
    /// The bus name this publisher claims while `publish` holds.
    pub name: &'static str,
    /// The live playback status, read once per poll tick and per property read.
    pub status: Box<dyn Fn() -> PlayerStatus + Send + Sync>,
    /// Sends a transport command to the player this publisher serves.
    pub send: Box<dyn Fn(TransportCommand) + Send + Sync>,
    /// Whether the name should be on the bus right now.
    pub publish: Box<dyn Fn() -> bool + Send + Sync>,
    /// The current item's cached cover art, or `None` when it has none yet.
    pub art: Box<dyn Fn() -> Option<PathBuf> + Send + Sync>,
}

impl std::fmt::Debug for PublisherConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PublisherConfig")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[cfg(not(test))]
struct MediaPlayer2Player {
    /// The behavior this publisher serves, shared with the polling thread.
    config: Arc<PublisherConfig>,
    /// Snapshot updated every 500ms by the polling loop so all property reads
    /// within one D-Bus call batch see consistent state.
    snapshot: Arc<Mutex<PlayerStatus>>,
}

/// The `file://` form of the publisher's current cover art, or `None` when it
/// has none yet.
///
/// Per the #158 triage decision this must NEVER fall back to an Emby image
/// URL: that would embed the API token in a query string and leak it onto the
/// session D-Bus. An uncached track simply omits `mpris:artUrl`.
///
/// `art` answers a path from the on-disk image cache only, so the cache-key
/// order stays in the resolver that fills it (design D8) and never drifts from
/// what wrote the file.
#[cfg(not(test))]
fn art_url(art: &dyn Fn() -> Option<PathBuf>) -> Option<String> {
    art().map(|path| format!("file://{}", path.display()))
}

/// Convert a microsecond position to seconds; exact while |µs| < 2^53 (about 285 years of media).
#[cfg(not(test))]
#[expect(
    clippy::cast_precision_loss,
    reason = "MPRIS microseconds are exact as f64 below 2^53 µs, about 285 years of media"
)]
fn us_to_seconds(microseconds: i64) -> f64 {
    microseconds as f64 / 1_000_000.0
}

#[cfg(not(test))]
impl MediaPlayer2Player {
    /// Reads a fresh status through the config's closure. There is no source
    /// lock to hold: nothing re-points a publisher, so the closure cannot be
    /// swapped under a reader (design D4).
    fn current_status(&self) -> PlayerStatus {
        (self.config.status)()
    }

    /// Dispatches a transport command through the config's sender closure.
    fn dispatch_transport(&self, transport: TransportCommand) {
        (self.config.send)(transport);
    }
}

#[cfg(not(test))]
#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl MediaPlayer2Player {
    fn play(&self) {
        if let Some(cmd) = self.current_status().toggle_to_reach(false) {
            self.dispatch_transport(TransportCommand::Player(cmd));
        }
    }

    fn pause(&self) {
        if let Some(cmd) = self.current_status().toggle_to_reach(true) {
            self.dispatch_transport(TransportCommand::Player(cmd));
        }
    }

    fn play_pause(&self) {
        self.dispatch_transport(TransportCommand::Player(PlayerCommand::TogglePause));
    }

    fn stop(&self) {
        self.dispatch_transport(TransportCommand::Stop);
    }

    fn next(&self) {
        self.dispatch_transport(TransportCommand::Step(mbv_ctrl::Direction::Next));
    }

    fn previous(&self) {
        self.dispatch_transport(TransportCommand::Step(mbv_ctrl::Direction::Previous));
    }

    fn seek(&self, offset_us: i64) {
        let secs = us_to_seconds(offset_us);
        // Clamp seek to reasonable bounds (avoid seeking hours into the future).
        if secs.abs() > 86400.0 {
            return;
        }
        self.dispatch_transport(TransportCommand::Player(PlayerCommand::Seek(secs)));
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus interface method signature is fixed by the macro dispatch (approved, issue #804)"
    )]
    fn set_position(&self, track_id: zvariant::ObjectPath<'_>, position_us: i64) {
        // Per MPRIS spec: ignore if track_id doesn't match current track or position is negative.
        if track_id.as_str() != "/org/mpris/MediaPlayer2/TrackList/Track1" {
            return;
        }
        if position_us < 0 {
            return;
        }
        let runtime_us = self.current_status().runtime_ticks * 1_000_000 / TICKS_PER_SECOND;
        if runtime_us > 0 && position_us > runtime_us {
            return;
        }
        self.dispatch_transport(TransportCommand::Player(PlayerCommand::SeekAbsolute(
            us_to_seconds(position_us),
        )));
    }

    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn open_uri(&self, uri: &str) {
        let _ = uri;
    }

    #[zbus(property)]
    fn playback_status(&self) -> String {
        let s = self.snapshot.lock().unwrap();
        if !s.active {
            "Stopped".into()
        } else if s.paused {
            "Paused".into()
        } else {
            "Playing".into()
        }
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn loop_status(&self) -> &'static str {
        "None"
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn shuffle(&self) -> bool {
        // There is no playback order to report (queue-content-shuffle task
        // 5.2/5.4): the property is false at all times.
        false
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, zvariant::Value<'static>> {
        make_metadata(&self.snapshot.lock().unwrap(), &*self.config.art)
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        let volume = self.snapshot.lock().unwrap().volume;
        mbv_emby_model::i64_to_f64_saturating(volume) / 100.0
    }

    #[zbus(property)]
    fn set_volume(&self, vol: f64) {
        self.dispatch_transport(TransportCommand::Player(PlayerCommand::SetVolume(
            saturating_i64_from_f64((vol * 100.0).round()),
        )));
    }

    #[zbus(property)]
    fn position(&self) -> i64 {
        self.snapshot.lock().unwrap().position_ticks * 1_000_000 / TICKS_PER_SECOND
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn minimum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn maximum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn can_go_next(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        // Previous follows the queue: there is a slot before the active one
        // to step to (queue-content-shuffle design D7).
        self.snapshot.lock().unwrap().current_idx > 0
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn can_play(&self) -> bool {
        true
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn can_pause(&self) -> bool {
        true
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn can_seek(&self) -> bool {
        true
    }
    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "zbus interface macro mandates the &self receiver; the method carries no per-instance state (approved, issue #804)"
    )]
    fn can_control(&self) -> bool {
        true
    }
}

/// The polling loop every publisher runs (design D2/D4).
///
/// Every 500 ms it re-reads the config, refreshes the snapshot the property
/// getters read, keeps the config's name claimed exactly while its publish rule
/// holds, and signals whatever property changed. A publisher that holds no name
/// publishes no property signals, so a released name stays silent.
#[cfg(not(test))]
async fn poll_status(
    conn: zbus::Connection,
    config_poll: Arc<PublisherConfig>,
    snapshot_poll: Arc<Mutex<PlayerStatus>>,
) {
    let mut claim = NameClaim::default();
    let mut cache = SignalCache::empty();

    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let (status, tick) = read_tick(&config_poll);
        let publish = tick.publish;
        *snapshot_poll.lock().unwrap() = status;
        // A name that has just appeared on the bus reports its full state:
        // drop the change caches so nothing is suppressed by a value carried
        // over from before.
        if claim.sync(&conn, config_poll.name, publish).await {
            cache = SignalCache::empty();
        }
        // A publisher that holds no name emits nothing, and one whose rule says
        // no stays silent even while a failed release leaves it on the bus.
        if !publish || !claim.held {
            continue;
        }
        emit_changes(&conn, &tick, &mut cache).await;
    }
}

/// Serves both MPRIS interfaces at `/org/mpris/MediaPlayer2` on a session
/// connection that requests no name (design D4): each publisher claims its own
/// name from the polling loop, so the interfaces are live before any claim.
#[cfg(not(test))]
async fn serve_session(player_iface: MediaPlayer2Player) -> Result<zbus::Connection, zbus::Error> {
    connection::Builder::session()?
        .serve_at("/org/mpris/MediaPlayer2", MediaPlayer2)?
        .serve_at("/org/mpris/MediaPlayer2", player_iface)?
        .build()
        .await
}

/// Starts the publisher thread `start_publisher` runs (design D2/D4).
///
/// The thread builds its own single-threaded runtime, serves the interfaces,
/// and runs [`poll_status`] until the process ends. A runtime or connection
/// failure is logged and parks the thread: a missing session bus is not an
/// error, and playback never depends on it.
#[cfg(not(test))]
fn spawn_publisher(config: PublisherConfig, snapshot: Arc<Mutex<PlayerStatus>>) {
    thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(r) => r,
            Err(e) => {
                tracing::error!(
                    name: "mpris.runtime.build.failed",
                    target: "mpris",
                    error = %e,
                    "MPRIS runtime failed to start"
                );
                return;
            }
        };
        rt.block_on(async move {
            let config = Arc::new(config);
            let player_iface = MediaPlayer2Player {
                config: Arc::clone(&config),
                snapshot: Arc::clone(&snapshot),
            };
            let conn = match serve_session(player_iface).await {
                Ok(c) => c,
                Err(e) => {
                    tracing::error!(
                        name: "mpris.dbus.connect.failed",
                        target: "mpris",
                        error = %e,
                        "MPRIS D-Bus session connection failed"
                    );
                    return;
                }
            };

            poll_status(conn, config, snapshot).await;
        });
    });
}

/// Starts an MPRIS publisher (design D2/D4).
///
/// The one entry point for both bus names: callers differ only in the
/// [`PublisherConfig`] they pass, so nothing re-points a live registration and
/// no source needs a lock. Every 500 ms the polling loop reads `config.status`,
/// keeps `config.name` claimed exactly while `config.publish` holds, and
/// republishes whatever changed. A missing session bus is not an error (design
/// D4): it is logged and the thread parks, and a claim the bus refuses is
/// retried on the next tick.
///
/// # Panics
///
/// This call and the publisher thread panic if `config.status` panics (for
/// example because the cell it reads behind is poisoned).
#[cfg(not(test))]
pub fn start_publisher(config: PublisherConfig) {
    // The property getters read this snapshot, never the live status source:
    // the poll writes the snapshot every tick, so sharing the live source would
    // let a poll that read the status before an update write the older value
    // back over it.
    let snapshot = Arc::new(Mutex::new((config.status)()));
    spawn_publisher(config, snapshot);
}
