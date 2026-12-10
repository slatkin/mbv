//! The Snapcast Service's commands in the Services section (spec
//! `gui-settings-screen`, `add-snapcast-service`): its remove confirmation. Its
//! setup form — the connection and the local Snapclient's fields alike — submits
//! through the shared `SetupSave` and `SetupTest` commands (change
//! `unify-service-setup-lifecycle`, design D2, D10), because the window holds its
//! fields.
//! The upstream `ServiceEntry` set in `mbv-ui-model` is closed, so Snapcast
//! takes its own command surface; each command calls the one `App` intent that
//! owns the work, so the GUI and the core validate and save with one code path.

use crate::gui_core::GuiCore;

/// One Snapcast Service command: the remove confirmation. The set is closed, so
/// a new command is one variant here and one arm in each of its two matches, and
/// nothing else changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapcastSettingsCommand {
    /// Raise the Snapcast remove confirmation.
    Remove,
}

impl GuiCore {
    /// Run the one `App` action a Snapcast command names: every variant has
    /// its own arm, so a new command cannot reach the App through a wildcard.
    pub(super) fn apply_gui_settings_snapcast_command(&mut self, command: SnapcastSettingsCommand) {
        match command {
            SnapcastSettingsCommand::Remove => self.apply_gui_settings_snapcast_remove(),
        }
    }

    /// Raise the Snapcast remove confirmation; the confirmation's own answer
    /// clears the setup.
    pub(super) fn apply_gui_settings_snapcast_remove(&mut self) {
        self.app.request_snapcast_removal();
    }
}
