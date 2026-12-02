//! The GUI Snapcast screen's Client-core state (`add-snapcast-service` design
//! D8): whether the screen is open, the semantic requests its window content
//! sends, and the frame section the screen paints. The screen takes the
//! Library panel's slot under the top bar; the window content owns its
//! interaction state (the pick, the row menus, the rename draft, the Offline
//! section's open state), and the App owns the Snapcast data and its marks.
//!
//! The bridge's halves live in the children: `commands` holds the screen's
//! requests, `neutral` the frame it paints, and `resolve` the neutral row acts
//! those rows send back.

mod commands;
pub(super) mod neutral;
pub(super) mod resolve;

use mbv_client_core::{SnapcastMoveTarget, StreamControlCommand};
use mbv_core::service_runtime::ServiceState;

use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::intent::GuiListAct;
use crate::gui_core::GuiCore;

/// The Snapcast screen's requests (window content → core). Identities are
/// Snapserver ids, never row positions, so a request built from a stale frame
/// addresses what that frame painted or nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiSnapcastCommand {
    /// Open the screen, and close it while it shows. The top bar's Snapcast
    /// control sends it.
    Toggle,
    /// Close the screen.
    Close,
    /// Set one Snapclient's volume percent.
    SetClientVolume { id: String, percent: i64 },
    /// Flip one Snapclient's mute.
    ToggleClientMute { id: String },
    /// Move a group's volume, keeping its members in proportion.
    SetGroupVolume { group_id: String, percent: i64 },
    /// Flip one group's mute.
    ToggleGroupMute { group_id: String },
    /// Move one group to another stream.
    SetGroupStream { group_id: String, stream_id: String },
    /// Rename one Snapclient on the server.
    RenameClient { id: String, name: String },
    /// Rename one group on the server.
    RenameGroup { group_id: String, name: String },
    /// Set one Snapclient's latency in milliseconds.
    SetLatency { id: String, ms: i64 },
    /// Move Snapclients into one group, or each into a group of its own.
    MoveClients {
        ids: Vec<String>,
        target: SnapcastMoveTarget,
    },
    /// Raise the removal confirmation for an offline Snapclient.
    DeleteClient { id: String },
    /// Send one play control to a stream.
    StreamControl {
        stream_id: String,
        command: StreamControlCommand,
    },
    /// Open the Settings screen at Services: the Not-configured screen's setup
    /// action.
    OpenSetup,
    /// Save the play-here preference: the header's Play here toggle, which the
    /// local Owner process applies at once.
    PlayHere { on: bool },
}

impl GuiCore {
    /// Whether the Snapcast screen is open: the fact the top bar's control and
    /// the dismissal read.
    #[must_use]
    pub fn gui_snapcast_is_open(&self) -> bool {
        self.gui.snapcast_screen_open
    }

    /// Open the screen. The Snapcast and Playlists screens never show together,
    /// so the open closes Playlists. The Settings screen opens over the
    /// Snapcast screen as it opens over the Library panel, so an open leaves it
    /// alone.
    pub fn open_gui_snapcast(&mut self) {
        self.close_gui_playlists();
        self.gui.snapcast_screen_open = true;
    }

    /// Close the screen.
    pub fn close_gui_snapcast(&mut self) {
        self.gui.snapcast_screen_open = false;
    }

    /// Open the screen when closed, close it when open.
    pub fn toggle_gui_snapcast(&mut self) {
        if self.gui.snapcast_screen_open {
            self.close_gui_snapcast();
        } else {
            self.open_gui_snapcast();
        }
    }

    /// The Snapcast screen's frame section, `None` while the screen is closed:
    /// the Service state and the host, and the Ready content when the Service
    /// is Ready.
    #[must_use]
    pub fn gui_snapcast_frame(&self) -> Option<GuiSnapcastFrame> {
        if !self.gui.snapcast_screen_open {
            return None;
        }
        let read = self.app.snapcast_service_read();
        Some(neutral::frame(
            &self.app.snapcast_view(),
            read.host,
            read.port,
            read.play_here,
            &self.app.snapcast_this_machine_id(),
        ))
    }

    /// The command one Snapcast row act runs: the screen's own command set,
    /// resolved from the neutral act.
    #[must_use]
    pub fn resolve_gui_snapcast_list(&self, act: &GuiListAct) -> Option<GuiSnapcastCommand> {
        let frame = self.gui_snapcast_frame()?;
        resolve::resolve(&frame, act)
    }

    /// Queue the stream rows' artwork (design D8 of `add-snapcast-service`):
    /// each stream's reported art URL, fetched with a plain GET under the
    /// `snapcast:` cache key the row's image URL names. The screen shows all
    /// its streams at once, so no rows-in-view report gates these fetches, and
    /// a key the cache already holds or is fetching is skipped.
    pub(crate) fn gui_snapcast_request_stream_art(&mut self) {
        let Some(frame) = self.gui_snapcast_frame() else {
            return;
        };
        if frame.state != ServiceState::Ready || !self.app.image_cache().protocol_enabled() {
            return;
        }
        for stream in &frame.streams {
            let Some(art_url) = stream.art_url.clone() else {
                continue;
            };
            let req = mbv_images::ImageFetchReq {
                cache_key: mbv_images::snapcast_art_cache_key(&art_url),
                item_id: stream.id.clone(),
                series_id: String::new(),
                types: Vec::new(),
                source: mbv_images::ImageSource::Snapcast { art_url },
                rendition: mbv_images::ImageRendition::Row(mbv_images::RowRendition {
                    square: true,
                    emby: None,
                }),
            };
            self.app.fetch_sized_image(req);
        }
    }

    /// Log the Snapcast request whose frame is stale: it changes nothing.
    fn log_ignored_gui_snapcast_command(command: &str, reason: impl std::fmt::Display) {
        tracing::debug!(
            name: "gui_snapcast.command.ignored",
            target: "gui_snapcast",
            command,
            reason = %reason,
            "the Snapcast command changed nothing"
        );
    }
}
