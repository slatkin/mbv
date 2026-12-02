//! The GUI Snapcast content's Client-core state (`add-snapcast-service` design
//! D8): the semantic requests its rows send and the frame section it paints.
//! The rows paint in the Settings screen's Snapcast section (user decision
//! 2026-12-02); the window content owns the interaction state (the pick, the
//! row menus, the rename draft, the Offline section's open state), and the
//! App owns the Snapcast data and its marks.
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
use crate::gui_core::{GuiCore, GuiSettingsSection};

/// The Snapcast screen's requests (window content → core). Identities are
/// Snapserver ids, never row positions, so a request built from a stale frame
/// addresses what that frame painted or nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiSnapcastCommand {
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
    /// The Snapcast rows' frame: the Service state and the host, and the
    /// Ready content when the Service is Ready. The Settings screen's
    /// Snapcast section and the top bar's toggle both read it.
    #[must_use]
    pub fn gui_snapcast_frame(&self) -> GuiSnapcastFrame {
        let read = self.app.snapcast_service_read();
        neutral::frame(
            &self.app.snapcast_view(),
            read.host,
            read.port,
            read.play_here,
            &self.app.snapcast_this_machine_id(),
        )
    }

    /// The command one Snapcast row act runs: the rows' own command set,
    /// resolved from the neutral act.
    #[must_use]
    pub fn resolve_gui_snapcast_list(&self, act: &GuiListAct) -> Option<GuiSnapcastCommand> {
        let frame = self.gui_snapcast_frame();
        resolve::resolve(&frame, act)
    }

    /// Queue the stream rows' artwork (design D8 of `add-snapcast-service`):
    /// each stream's reported art URL, fetched with a plain GET under the
    /// `snapcast:` cache key the row's image URL names. The section shows all
    /// its streams at once, so no rows-in-view report gates these fetches, and
    /// a key the cache already holds or is fetching is skipped. The fetches
    /// run while the Settings screen shows the Snapcast section — the place
    /// the rows paint now — and read the frame the caller adopts.
    pub(crate) fn gui_snapcast_request_stream_art(&mut self, frame: &GuiSnapcastFrame) {
        if !self.gui_settings_is_open()
            || self
                .gui
                .settings_screen
                .as_ref()
                .is_none_or(|state| state.section != GuiSettingsSection::Snapcast)
        {
            return;
        }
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
