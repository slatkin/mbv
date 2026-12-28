//! The Owner's follower link to another Player owner
//! (owner-publishes-remote-mpris design D7).
//!
//! One thread owns the target and the link:
//!
//! ```text
//! idle --endpoint--> connecting --ok--> linked
//!                     ^   |               |
//!                     |   +--fail: wait---+
//!                     +------drop: wait---+
//!
//! any state: none -> idle;  other endpoint -> disconnect, connecting
//! ```
//!
//! The hook the ctrl protocol calls sends each target into the thread's
//! channel and returns at once, so the daemon loop never waits for a connect.
//! Retry waits start at one second and double to thirty; a link resets them,
//! and a new target interrupts a wait, because the wait is a receive with a
//! timeout on that channel.
//!
//! The live [`RemotePlayer`] sits in the shared [`FollowedPlayer`] cell the
//! MPRIS publishers read, and a disconnected link reads as `None`. The thread
//! drains the `PlayerEvent` receiver `connect_follower` returns, because
//! `RemotePlayer` keeps status and queue state itself.
//!
//! The state change and the retry schedule are pure functions, so the tests
//! here open no socket and sleep nowhere.

use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use mbv_ctrl::TransportCommand;
use mbv_ctrl::player::{PlayerEvent, PlayerStatus};
use mbv_queue::QueueItem;
use mbv_remote_player::{DaemonEndpoint, RemotePlayer};

/// The wait before the first retry, doubled for each further failure.
const FIRST_RETRY: u64 = 1;

/// The longest wait between connect attempts.
const MAX_RETRY: u64 = 30;

/// How often a linked follower polls: it drains the link's events, notices a
/// closed link, and picks up a target reported meanwhile.
const LINK_POLL: Duration = Duration::from_millis(500);

/// The followed Player owner as the publishers read it: the live link, or
/// `None` while none is up (design D7). The follower thread owns the writes.
#[derive(Clone, Debug, Default)]
pub struct FollowedPlayer(Arc<Mutex<Option<RemotePlayer>>>);

impl FollowedPlayer {
    /// The followed owner's playback status, or `None` when no link is up.
    ///
    /// # Panics
    ///
    /// Panics if the followed player's status cell is poisoned: a previous
    /// owner panicked while holding it.
    #[must_use]
    pub fn status(&self) -> Option<PlayerStatus> {
        Some(self.player()?.status_snapshot())
    }

    /// Sends one transport command to the followed owner. A dropped link
    /// ignores it.
    pub fn send(&self, transport: TransportCommand) {
        if let Some(player) = self.player() {
            player.send_transport(transport);
        }
    }

    /// The queue item the followed owner is playing, for its publisher's art
    /// (design D8): the active slot of the queue state the link mirrors.
    ///
    /// # Panics
    ///
    /// Panics if the followed player's queue-state cell is poisoned: a
    /// previous owner panicked while holding it.
    #[must_use]
    pub fn active_item(&self) -> Option<QueueItem> {
        let state = self.player()?.unified_queue_state()?;
        let active = state.active_slot?;
        state
            .slots
            .iter()
            .find(|slot| slot.slot_id == active)
            .map(|slot| slot.item.clone())
    }

    /// The live link, or `None` when none is up. A link whose connection
    /// closed reads as `None` even before the thread clears the cell.
    fn player(&self) -> Option<RemotePlayer> {
        let player = self.0.lock().ok()?.clone()?;
        (!player.is_disconnected()).then_some(player)
    }

    /// Publishes the live link, or that none is up.
    fn set(&self, player: Option<RemotePlayer>) {
        if let Ok(mut cell) = self.0.lock() {
            *cell = player;
        }
    }
}

/// Starts the follower thread and answers the hook that reports targets to it
/// (design D7): the daemon loop's half of the link.
pub fn start(followed: FollowedPlayer) -> Box<dyn Fn(Option<String>) + Send> {
    let (targets, reports) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("owner-remote-follow".to_string())
        .spawn(move || run(&followed, &reports));
    if let Err(error) = spawned {
        tracing::error!(
            name: "owner.remote_follow.spawn_failed",
            target: "remote_follow",
            error = %error,
            "follower thread failed to start"
        );
    }
    Box::new(move |endpoint| {
        // The daemon loop never waits for a connect: the thread owns the
        // attempt. A send failure means the thread is gone, so no Owner
        // follows anything.
        if targets.send(endpoint).is_err() {
            tracing::warn!(
                name: "owner.remote_follow.report_dropped",
                target: "remote_follow",
                "follower thread is gone; the target was not reported"
            );
        }
    })
}

/// The follower's state (design D7's state machine) as one pure value.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
enum FollowState {
    /// Nothing to follow: no link and no attempt.
    #[default]
    Idle,
    /// A link to `target` is due, after `failures` failed attempts when it
    /// already failed.
    Connecting {
        target: DaemonEndpoint,
        failures: u32,
    },
    /// The link to `target` is up.
    Linked { target: DaemonEndpoint },
}

/// What the follower thread observed.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Event {
    /// The hook reported a target: the endpoint text the Client sent.
    Target(Option<String>),
    /// A connect attempt linked.
    Linked,
    /// A connect attempt failed.
    Failed,
    /// The live link closed.
    Dropped,
}

impl FollowState {
    /// The state one observation leads to.
    fn on(self, event: Event) -> Self {
        match event {
            Event::Target(reported) => self.retarget(tcp_target(reported)),
            Event::Linked => match self {
                Self::Connecting { target, .. } => Self::Linked { target },
                other => other,
            },
            Event::Failed => match self {
                Self::Connecting { target, failures } => Self::Connecting {
                    target,
                    failures: failures.saturating_add(1),
                },
                other => other,
            },
            // A dropped link waits one second before the next attempt, which
            // is what a link that just worked resets the schedule to.
            Event::Dropped => match self {
                Self::Linked { target } => Self::Connecting {
                    target,
                    failures: 1,
                },
                other => other,
            },
        }
    }

    /// The wait before the next connect attempt, or `None` when one is due at
    /// once: nothing is followed, the link is up, or the target is new.
    fn wait(&self) -> Option<Duration> {
        match self {
            Self::Connecting { failures, .. } if *failures > 0 => Some(retry_delay(*failures)),
            _ => None,
        }
    }

    /// The state a target report leads to: the same target keeps the live
    /// link, a report mid-connect makes the attempt due at once, and no target
    /// or another target comes to rest.
    fn retarget(self, target: Option<DaemonEndpoint>) -> Self {
        match (self, target) {
            (_, None) => Self::Idle,
            // The report the Client sends on every reattach keeps the link
            // that is already up.
            (Self::Linked { target }, Some(endpoint)) if target == endpoint => {
                Self::Linked { target }
            }
            // Someone reported the endpoint again, so they want it now: the
            // attempt is due at once, not after the retry wait that would
            // otherwise hide the reconnect for up to `MAX_RETRY` seconds.
            (Self::Connecting { target, .. }, Some(endpoint)) if target == endpoint => {
                Self::Connecting {
                    target,
                    failures: 0,
                }
            }
            (_, Some(endpoint)) => Self::Connecting {
                target: endpoint,
                failures: 0,
            },
        }
    }
}

/// The retry schedule (design D7): waits start at a second and double for
/// each further failure, up to [`MAX_RETRY`]. `failures` counts failed
/// attempts since the last link, so 1 is the first retry.
fn retry_delay(failures: u32) -> Duration {
    let doublings = failures.saturating_sub(1).min(5);
    let seconds = FIRST_RETRY.saturating_mul(1u64 << doublings).min(MAX_RETRY);
    Duration::from_secs(seconds)
}

/// The endpoint a report names, or `None` for no target (design D5).
///
/// Only `DaemonEndpoint::Tcp` is a target, as in `resolve_library_route`:
/// `DaemonEndpoint::parse` treats text without `://` — including
/// `DaemonEndpoint::Local`'s display text — as a `Unix` path, and a `Unix`
/// socket on this machine is not another owner to follow.
fn tcp_target(reported: Option<String>) -> Option<DaemonEndpoint> {
    let text = reported?;
    if let Ok(endpoint @ DaemonEndpoint::Tcp(_)) = DaemonEndpoint::parse(&text) {
        Some(endpoint)
    } else {
        tracing::debug!(
            name: "owner.remote_follow.target_skipped",
            target: "remote_follow",
            endpoint = %text,
            "the reported target is not a TCP endpoint; nothing is followed"
        );
        None
    }
}

/// A live follower link: the player the publishers read, and the event
/// channel this thread keeps empty.
struct Link {
    player: RemotePlayer,
    events: mpsc::Receiver<PlayerEvent>,
}

impl Link {
    /// Opens the follower link to `endpoint`.
    fn open(endpoint: &DaemonEndpoint) -> Result<Self, mbv_remote_player::RemotePlayerError> {
        let (player, events) = RemotePlayer::connect_follower(endpoint)?;
        Ok(Self { player, events })
    }

    /// Drains the link's events, and answers [`Event::Dropped`] when the link
    /// closed. `RemotePlayer` keeps status and queue state itself, so the
    /// events are discarded rather than applied.
    fn poll(&mut self) -> Option<Event> {
        for _ in self.events.try_iter() {}
        self.player.is_disconnected().then_some(Event::Dropped)
    }
}

/// What one turn of the loop found.
enum Turn {
    /// Nothing changed.
    Quiet,
    /// Apply this observation to the state.
    Observed(Event),
    /// The hook is gone, so nothing can report a target again.
    Done,
}

/// The follower thread: the connect attempts, the retries, and the drain.
fn run(followed: &FollowedPlayer, targets: &mpsc::Receiver<Option<String>>) {
    let mut state = FollowState::Idle;
    let mut live: Option<Link> = None;
    loop {
        let event = match observe(&state, followed, targets, &mut live) {
            Turn::Observed(event) => event,
            Turn::Quiet => continue,
            Turn::Done => {
                // Nothing can report a target again, so the link goes rather
                // than holding a connection nothing reads.
                set_live(followed, &mut live, None);
                return;
            }
        };
        state = state.on(event);
        // The cell names the live link and nothing else, so a publisher reads
        // `None` exactly while no link is up.
        if !matches!(state, FollowState::Linked { .. }) {
            set_live(followed, &mut live, None);
        }
    }
}

/// Waits for one observation, the way `state` calls for it.
fn observe(
    state: &FollowState,
    followed: &FollowedPlayer,
    targets: &mpsc::Receiver<Option<String>>,
    live: &mut Option<Link>,
) -> Turn {
    match state {
        FollowState::Idle => match targets.recv() {
            Ok(reported) => Turn::Observed(Event::Target(reported)),
            Err(_) => Turn::Done,
        },
        FollowState::Connecting { target, .. } => match state.wait() {
            // The first attempt for a target needs no wait.
            None => Turn::Observed(attempt(followed, live, target)),
            // A retry waits, and a new target interrupts the wait.
            Some(wait) => match targets.recv_timeout(wait) {
                Ok(reported) => Turn::Observed(Event::Target(reported)),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    Turn::Observed(attempt(followed, live, target))
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => Turn::Done,
            },
        },
        FollowState::Linked { .. } => match targets.recv_timeout(LINK_POLL) {
            Ok(reported) => Turn::Observed(Event::Target(reported)),
            Err(mpsc::RecvTimeoutError::Disconnected) => Turn::Done,
            Err(mpsc::RecvTimeoutError::Timeout) => match live.as_mut().and_then(Link::poll) {
                Some(event) => Turn::Observed(event),
                None => Turn::Quiet,
            },
        },
    }
}

/// One connect attempt. It records the link when it opens, and logs a failure
/// so the retry that follows is visible.
fn attempt(followed: &FollowedPlayer, live: &mut Option<Link>, endpoint: &DaemonEndpoint) -> Event {
    match Link::open(endpoint) {
        Ok(link) => {
            tracing::info!(
                name: "owner.remote_follow.linked",
                target: "remote_follow",
                endpoint = %endpoint,
                "following the player owner"
            );
            set_live(followed, live, Some(link));
            Event::Linked
        }
        Err(error) => {
            tracing::warn!(
                name: "owner.remote_follow.connect_failed",
                target: "remote_follow",
                endpoint = %endpoint,
                error = %error,
                "cannot follow the player owner"
            );
            Event::Failed
        }
    }
}

/// Replaces the live link, disconnecting the one it replaces so the followed
/// owner sees the follower leave at once, and keeping the shared cell equal to
/// the live link.
fn set_live(followed: &FollowedPlayer, live: &mut Option<Link>, next: Option<Link>) {
    if let Some(previous) = live.take() {
        previous.player.disconnect();
    }
    followed.set(next.as_ref().map(|link| link.player.clone()));
    *live = next;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use mbv_remote_player::DaemonEndpoint;
    use rstest::rstest;

    use super::{Event, FollowState};

    /// The TCP endpoint a test follows.
    const ENDPOINT: &str = "tcp://127.0.0.1:4899";

    /// A follower that has just been told to follow `reported`, the way the
    /// hook reports it.
    fn following(reported: Option<&str>) -> FollowState {
        FollowState::default().on(Event::Target(reported.map(str::to_string)))
    }

    /// Contract: the same endpoint keeps the link (design D7). A second
    /// report of the endpoint it already follows changes nothing, so the live
    /// link survives the report the Client sends on every reattach.
    #[test]
    fn the_same_endpoint_keeps_the_link() {
        let linked = following(Some(ENDPOINT)).on(Event::Linked);
        assert_eq!(
            linked,
            FollowState::Linked {
                target: DaemonEndpoint::parse(ENDPOINT).expect("the test endpoint parses"),
            }
        );
        assert_eq!(
            linked.clone().on(Event::Target(Some(ENDPOINT.to_string()))),
            linked
        );
    }

    /// Contract: a different endpoint or none drops the link (design D7).
    /// Every report that names no TCP endpoint means no target (design D5).
    #[rstest]
    #[case::another_tcp_endpoint(Some("tcp://127.0.0.1:4900"), Some("tcp://127.0.0.1:4900"))]
    #[case::a_local_endpoint(Some("local"), None)]
    #[case::a_unix_endpoint(Some("unix:///tmp/mbv.sock"), None)]
    #[case::text_that_does_not_parse(Some("not an endpoint"), None)]
    #[case::no_endpoint(None, None)]
    fn a_different_endpoint_or_none_drops_the_link(
        #[case] reported: Option<&str>,
        #[case] target: Option<&str>,
    ) {
        let linked = following(Some(ENDPOINT)).on(Event::Linked);
        let after = linked.on(Event::Target(reported.map(str::to_string)));
        assert_eq!(after, following(target));
    }

    /// Contract: the retry wait doubles to 30 seconds and resets after a link
    /// (design D7).
    #[test]
    fn the_retry_wait_doubles_to_thirty_seconds_and_resets_after_a_link() {
        // The first attempt for a new target needs no wait.
        let mut state = following(Some(ENDPOINT));
        assert_eq!(state.wait(), None);
        for (retry, seconds) in [(1, 1), (2, 2), (3, 4), (4, 8), (5, 16), (6, 30), (7, 30)] {
            state = state.on(Event::Failed);
            assert_eq!(
                state.wait(),
                Some(Duration::from_secs(seconds)),
                "wait before retry {retry}"
            );
        }
        // A link resets the schedule, and a link that drops waits a second.
        let linked = state.on(Event::Linked);
        assert_eq!(linked.wait(), None);
        let dropped = linked.on(Event::Dropped);
        assert_eq!(dropped.wait(), Some(Duration::from_secs(1)));
        // A report of the endpoint mid-connect makes the attempt due at once,
        // so a user who reconnects never waits out the retry.
        let reconnecting = dropped.on(Event::Failed);
        assert!(reconnecting.wait().is_some());
        assert_eq!(
            reconnecting
                .on(Event::Target(Some(ENDPOINT.to_string())))
                .wait(),
            None
        );
    }
}
