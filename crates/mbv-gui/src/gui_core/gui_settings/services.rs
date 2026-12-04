//! The Services section's commands (`add-gui-settings-screen` design D5, row
//! 5.2): the two setup form submissions, the Service actions, and the setup
//! cancellations. Each one fills or clears the `App`'s own setup state and
//! runs the shared submit, so the GUI and the TUI validate with one code path.

use mbv_ui_model::settings::ServiceActionIntent;

use super::{GuiSettingsSection, GuiSetupService};
use crate::gui_core::GuiCore;

impl GuiCore {
    /// Row 5.2's `embySetup` arm: fill the Emby setup form with the command's
    /// fields and submit it through the shared validation.
    pub(super) fn apply_gui_settings_emby_setup(
        &mut self,
        server_url: String,
        username: String,
        password: String,
    ) {
        self.app
            .fill_emby_setup_form(server_url, username, password);
        self.app.submit_emby_setup();
    }

    /// Row 5.2's `audiobookshelfSetup` arm: fill the Audiobookshelf setup form
    /// with the command's fields and submit it through the shared validation.
    pub(super) fn apply_gui_settings_audiobookshelf_setup(
        &mut self,
        server_url: String,
        api_key: String,
    ) {
        self.app.fill_audiobookshelf_setup_form(server_url, api_key);
        self.app.submit_audiobookshelf_setup();
    }

    /// The Sources pane's Emby Test arm: check the typed values against the
    /// Service without saving them.
    pub(super) fn apply_gui_settings_emby_setup_test(
        &mut self,
        server_url: &str,
        username: &str,
        password: &str,
    ) {
        self.app.test_emby_setup(server_url, username, password);
    }

    /// The Sources pane's Audiobookshelf Test arm, as
    /// [`GuiCore::apply_gui_settings_emby_setup_test`] is for Emby.
    pub(super) fn apply_gui_settings_audiobookshelf_setup_test(
        &mut self,
        server_url: &str,
        api_key: &str,
    ) {
        self.app.test_audiobookshelf_setup(server_url, api_key);
    }

    /// Row 5.2's `serviceAction` arm: run one Service action through the
    /// shared routing. `ManageFeeds` is the exception (design D5): routing it
    /// raises the TUI's `OpenFeedsManage` request, which the GUI presents
    /// nothing for, so it shows the Feeds page instead.
    pub(super) fn apply_gui_settings_service_action(&mut self, action: ServiceActionIntent) {
        if action == ServiceActionIntent::ManageFeeds {
            self.select_gui_settings_section(GuiSettingsSection::ServiceFeeds);
            return;
        }
        self.app.route_service_action(action);
    }

    /// Row 5.2's `cancelSetup` arm: abandon the named setup form, cancelling
    /// its generation as the TUI's Esc does.
    pub(super) fn apply_gui_settings_cancel_setup(&mut self, service: GuiSetupService) {
        match service {
            GuiSetupService::Emby => self.app.cancel_emby_setup(),
            GuiSetupService::Audiobookshelf => self.app.cancel_audiobookshelf_setup(),
        }
    }
}
