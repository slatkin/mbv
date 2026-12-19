//! The Snapcast screen's commands: each runs the one `App` intent method that
//! owns the work, addressed by Snapserver id, never by a row position. The
//! `App` already no-ops a request whose runtime is not Ready or whose id it no
//! longer holds; this module adds the screen's own gate (a stale command from a
//! closed screen changes nothing) and the setup action's destination.

use mbv_core::service_runtime::ServiceState;

use super::GuiSnapcastCommand;
use crate::gui_core::{GuiCore, GuiSettingsSection};

impl GuiCore {
    /// Apply one Snapcast command. A command built from a stale frame — the
    /// Service is not Ready, so the rows it names are gone — logs its receipt
    /// at debug level and changes nothing. The Connect to Snapserver toggle
    /// saves a preference whatever the runtime state is, and the setup action
    /// is the Not-configured state's: neither waits for Ready.
    pub fn apply_gui_snapcast_command(&mut self, command: GuiSnapcastCommand) {
        tracing::debug!(
            name: "gui_snapcast.command",
            target: "gui_snapcast",
            command = ?command,
            "the GUI Snapcast rows sent a command"
        );
        let screen_wide = matches!(
            command,
            GuiSnapcastCommand::Toggle
                | GuiSnapcastCommand::Close
                | GuiSnapcastCommand::OpenSetup
                | GuiSnapcastCommand::PlayHere { .. }
        );
        if !screen_wide && !self.gui.snapcast_screen_open {
            Self::log_ignored_gui_snapcast_command("stale", "the Snapcast screen is closed");
            return;
        }
        if !screen_wide && self.app.snapcast_state() != ServiceState::Ready {
            Self::log_ignored_gui_snapcast_command(
                "stale",
                format_args!("Snapcast is {:?}", self.app.snapcast_state()),
            );
            return;
        }
        match command {
            GuiSnapcastCommand::Toggle => self.toggle_gui_snapcast(),
            GuiSnapcastCommand::Close => self.close_gui_snapcast(),
            GuiSnapcastCommand::OpenSetup => {
                // The Snapcast Service's settings live on its own page under
                // the Services header (change `per-source-settings-pages`,
                // design D6), so the setup action opens there.
                self.open_gui_settings_at(GuiSettingsSection::ServiceSnapcast);
            }
            GuiSnapcastCommand::PlayHere { on } => {
                self.app.snapcast_set_play_here(on);
            }
            GuiSnapcastCommand::SetClientVolume { id, percent } => {
                self.app.snapcast_set_client_volume(&id, percent);
            }
            GuiSnapcastCommand::ToggleClientMute { id } => {
                self.app.snapcast_toggle_client_mute(&id);
            }
            GuiSnapcastCommand::SetGroupVolume { group_id, percent } => {
                self.app.snapcast_set_group_volume(&group_id, percent);
            }
            GuiSnapcastCommand::ToggleGroupMute { group_id } => {
                self.app.snapcast_toggle_group_mute(&group_id);
            }
            GuiSnapcastCommand::SetGroupStream {
                group_id,
                stream_id,
            } => self.app.snapcast_set_group_stream(&group_id, &stream_id),
            GuiSnapcastCommand::RenameClient { id, name } => {
                self.app.snapcast_rename_client(&id, &name);
            }
            GuiSnapcastCommand::RenameGroup { group_id, name } => {
                self.app.snapcast_rename_group(&group_id, &name);
            }
            GuiSnapcastCommand::SetLatency { id, ms } => {
                self.app.snapcast_set_client_latency(&id, ms);
            }
            GuiSnapcastCommand::MoveClients { ids, target } => {
                self.app.snapcast_move_clients(&ids, &target);
            }
            GuiSnapcastCommand::StreamControl { stream_id, command } => {
                self.app.snapcast_stream_control(&stream_id, command);
            }
        }
    }
}
