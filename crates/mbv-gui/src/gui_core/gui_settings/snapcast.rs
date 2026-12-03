//! The Snapcast Service's commands in the Services section (spec
//! `gui-settings-screen`, `add-snapcast-service`): its setup form, its remove
//! confirmation, and its play-here preference with the Snapclient overrides.
//! The upstream `ServiceEntry` set in `mbv-ui-model` is closed, so Snapcast
//! takes its own command surface; each command calls the one `App` intent that
//! owns the work, so the GUI and the core validate and save with one code path.

use crate::gui_core::GuiCore;

impl GuiCore {
    /// Fill the Snapcast setup form, opening it while it is closed: the shared
    /// submit then validates the typed host and port.
    pub(super) fn apply_gui_settings_snapcast_setup_form(&mut self, host: String, port: String) {
        self.app.fill_snapcast_setup_form(host, port);
    }

    /// Change the Snapcast setup form's host field, as its field's keystroke
    /// reports it: only the edited field changes.
    pub(super) fn apply_gui_settings_snapcast_setup_host(&mut self, host: String) {
        self.app.fill_snapcast_setup_host(host);
    }

    /// Change the Snapcast setup form's port field, as its field's keystroke
    /// reports it: only the edited field changes.
    pub(super) fn apply_gui_settings_snapcast_setup_port(&mut self, port: String) {
        self.app.fill_snapcast_setup_port(port);
    }

    /// Submit the Snapcast setup form through the shared validation.
    pub(super) fn apply_gui_settings_snapcast_submit(&mut self) {
        self.app.submit_snapcast_setup();
    }

    /// Test the typed Snapcast setup against its Snapserver without saving it.
    pub(super) fn apply_gui_settings_snapcast_test(&mut self, host: &str, port: &str) {
        self.app.test_snapcast_setup(host, port);
    }

    /// Abandon the Snapcast setup form, cancelling its validation.
    pub(super) fn apply_gui_settings_snapcast_cancel_setup(&mut self) {
        self.app.cancel_snapcast_setup();
    }

    /// Raise the Snapcast remove confirmation; the confirmation's own answer
    /// clears the setup.
    pub(super) fn apply_gui_settings_snapcast_remove(&mut self) {
        self.app.request_snapcast_removal();
    }

    /// Save the Snapclient host override, saved and sent at once.
    pub(super) fn apply_gui_settings_snapcast_snapclient_host(&mut self, host: &str) {
        self.app.snapcast_set_snapclient_host(host);
    }

    /// Save the Snapclient port override, saved and sent at once.
    pub(super) fn apply_gui_settings_snapcast_snapclient_port(&mut self, port: Option<u16>) {
        self.app.snapcast_set_snapclient_port(port);
    }
}
