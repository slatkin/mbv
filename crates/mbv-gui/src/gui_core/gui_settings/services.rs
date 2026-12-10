//! The Services section's commands (`add-gui-settings-screen` design D5, row
//! 5.2): the two setup submissions, the Service actions, and the setup
//! cancellations. Each one fills or clears the `App`'s own setup state and
//! runs the shared submit, so the GUI and the TUI validate with one code path.

use mbv_ui_model::settings::ServiceActionIntent;

use super::{GuiSetupService, SetupSecret};
use crate::gui_core::GuiCore;

impl GuiCore {
    /// Design D2's `setupSave` arm: fill the named Service's setup form with
    /// the command's fields, in that Service's rule order, and submit it
    /// through the shared validation.
    pub(super) fn apply_gui_settings_setup_save(
        &mut self,
        service: GuiSetupService,
        fields: Vec<SetupSecret>,
    ) {
        match service {
            GuiSetupService::Emby => {
                let Some([server_url, username, password]) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_emby_setup(server_url, username, password);
            }
            GuiSetupService::Audiobookshelf => {
                let Some([server_url, api_key]) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_audiobookshelf_setup(server_url, api_key);
            }
            GuiSetupService::Subsonic => {
                let Some([server_url, username, password]) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_subsonic_setup(server_url, username, password);
            }
        }
    }

    /// Design D2's `setupTest` arm: check the named Service's typed setup
    /// against the Service and save nothing, as
    /// [`Self::apply_gui_settings_setup_save`] does for the Save.
    pub(super) fn apply_gui_settings_setup_test(
        &mut self,
        service: GuiSetupService,
        fields: Vec<SetupSecret>,
    ) {
        match service {
            GuiSetupService::Emby => {
                let Some([server_url, username, password]) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_emby_setup_test(&server_url, &username, &password);
            }
            GuiSetupService::Audiobookshelf => {
                let Some([server_url, api_key]) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_audiobookshelf_setup_test(&server_url, &api_key);
            }
            GuiSetupService::Subsonic => {
                let Some([server_url, username, password]) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_subsonic_setup_test(&server_url, &username, &password);
            }
        }
    }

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

    /// The Subsonic page's Save arm (change `add-subsonic-service`, row 8.3):
    /// fill the Subsonic setup form with the command's fields and submit it
    /// through the shared validation.
    pub(super) fn apply_gui_settings_subsonic_setup(
        &mut self,
        server_url: String,
        username: String,
        password: String,
    ) {
        self.app
            .fill_subsonic_setup_form(server_url, username, password);
        self.app.submit_subsonic_setup();
    }

    /// The Emby page's Test arm: check the typed values against the
    /// Service without saving them.
    pub(super) fn apply_gui_settings_emby_setup_test(
        &mut self,
        server_url: &str,
        username: &str,
        password: &str,
    ) {
        self.app.test_emby_setup(server_url, username, password);
    }

    /// The Audiobookshelf page's Test arm, as
    /// [`GuiCore::apply_gui_settings_emby_setup_test`] is for Emby.
    pub(super) fn apply_gui_settings_audiobookshelf_setup_test(
        &mut self,
        server_url: &str,
        api_key: &str,
    ) {
        self.app.test_audiobookshelf_setup(server_url, api_key);
    }

    /// The Subsonic page's Test arm, as
    /// [`GuiCore::apply_gui_settings_emby_setup_test`] is for Emby.
    pub(super) fn apply_gui_settings_subsonic_setup_test(
        &mut self,
        server_url: &str,
        username: &str,
        password: &str,
    ) {
        self.app.test_subsonic_setup(server_url, username, password);
    }

    /// Row 5.2's `serviceAction` arm: run one Service action through the
    /// shared routing. The GUI sends only the setup pages' Remove intents
    /// (design D5): the overview's Manage feeds action is gone with the
    /// overview, and a stale frame's `ManageFeeds` reaches the shared routing,
    /// whose TUI request the GUI drops.
    pub(super) fn apply_gui_settings_service_action(&mut self, action: ServiceActionIntent) {
        self.app.route_service_action(action);
    }

    /// Row 5.2's `cancelSetup` arm: abandon the named setup form, cancelling
    /// its generation as the TUI's Esc does.
    pub(super) fn apply_gui_settings_cancel_setup(&mut self, service: GuiSetupService) {
        match service {
            GuiSetupService::Emby => self.app.cancel_emby_setup(),
            GuiSetupService::Audiobookshelf => self.app.cancel_audiobookshelf_setup(),
            GuiSetupService::Subsonic => self.app.cancel_subsonic_setup(),
        }
    }

    /// Drop a setup form's refusal at the refused field's own keystroke
    /// (change `per-source-settings-pages`, design D11 *Timing*). The core
    /// keeps the refusal, so it decides that only the field the refusal names
    /// clears it.
    pub(super) fn apply_gui_settings_clear_setup_refusal(
        &mut self,
        service: GuiSetupService,
        field: &str,
    ) {
        match service {
            GuiSetupService::Emby => self.app.clear_emby_setup_refusal(field),
            GuiSetupService::Audiobookshelf => self.app.clear_audiobookshelf_setup_refusal(field),
            GuiSetupService::Subsonic => self.app.clear_subsonic_setup_refusal(field),
        }
    }
}

/// A setup command's field values, in the order its Service's rules declare,
/// or `None` when the command carries another count: the window always sends
/// every field, so a command that carries the wrong count names no Service
/// form this build paints and changes nothing.
fn setup_field_values<const N: usize>(fields: Vec<SetupSecret>) -> Option<[String; N]> {
    fields
        .into_iter()
        .map(|field| field.expose().to_owned())
        .collect::<Vec<String>>()
        .try_into()
        .ok()
}
