//! The Services section's commands (`add-gui-settings-screen` design D5, row
//! 5.2): the two setup submissions, the Service actions, and a form's refusal.
//! Each one fills or clears the `App`'s own setup state and runs the shared
//! submit, so the GUI and the TUI validate with one code path.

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
                let Some([server_url, username, password, layout]) = setup_field_values(fields)
                else {
                    return;
                };
                self.apply_gui_settings_emby_setup(server_url, username, password, layout);
            }
            GuiSetupService::Audiobookshelf => {
                let Some([server_url, api_key]) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_audiobookshelf_setup(server_url, api_key);
            }
            GuiSetupService::Subsonic => {
                let Some([server_url, username, password, layout]) = setup_field_values(fields)
                else {
                    return;
                };
                self.apply_gui_settings_subsonic_setup(server_url, username, password, layout);
            }
            GuiSetupService::Opds => {
                let Some([server_url, username, password]) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_opds_setup(server_url, username, password);
            }
            GuiSetupService::Snapcast => {
                let Some(fields) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_snapcast_setup(fields);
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
                // The Test checks the connection alone: the layout field rides
                // the command but saves nothing (change
                // `unify-service-setup-lifecycle`, design D9).
                let Some([server_url, username, password, _layout]) = setup_field_values(fields)
                else {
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
                // The Test checks the connection alone: the layout field rides
                // the command but saves nothing (change
                // `unify-service-setup-lifecycle`, design D9).
                let Some([server_url, username, password, _layout]) = setup_field_values(fields)
                else {
                    return;
                };
                self.apply_gui_settings_subsonic_setup_test(&server_url, &username, &password);
            }
            GuiSetupService::Opds => {
                let Some([server_url, username, password]) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_opds_setup_test(&server_url, &username, &password);
            }
            GuiSetupService::Snapcast => {
                let Some(fields) = setup_field_values(fields) else {
                    return;
                };
                self.apply_gui_settings_snapcast_setup_test(fields);
            }
        }
    }

    /// Row 5.2's `embySetup` arm: fill the Emby setup form with the command's
    /// fields, in [`EMBY_SETUP_RULES`](mbv_client_core::forms::EMBY_SETUP_RULES)
    /// order — the Library layout pick included, which the commit writes
    /// (change `unify-service-setup-lifecycle`, design D9) — and submit it
    /// through the shared validation.
    pub(super) fn apply_gui_settings_emby_setup(
        &mut self,
        server_url: String,
        username: String,
        password: String,
        layout: String,
    ) {
        self.app
            .fill_emby_setup_form(server_url, username, password, layout);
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
    /// fill the Subsonic setup form with the command's fields, in
    /// [`SUBSONIC_SETUP_RULES`](mbv_client_core::forms::SUBSONIC_SETUP_RULES)
    /// order — the Library layout pick included, which the commit writes
    /// (change `unify-service-setup-lifecycle`, design D9) — and submit it
    /// through the shared validation.
    pub(super) fn apply_gui_settings_subsonic_setup(
        &mut self,
        server_url: String,
        username: String,
        password: String,
        layout: String,
    ) {
        self.app
            .fill_subsonic_setup_form([server_url, username, password, layout]);
        self.app.submit_subsonic_setup();
    }

    /// The OPDS page's Save arm (change `add-opds-ebook-reader`, design D3):
    /// fill the OPDS setup form with the command's three fields — the server
    /// URL, the username, and the password, in `OPDS_SETUP_RULES` order — and
    /// submit it through the shared validation.
    pub(super) fn apply_gui_settings_opds_setup(
        &mut self,
        server_url: String,
        username: String,
        password: String,
    ) {
        self.app
            .fill_opds_setup_form([server_url, username, password]);
        self.app.submit_opds_setup();
    }

    /// The Snapcast page's Save arm (change `unify-service-setup-lifecycle`,
    /// row 3.1, design D10): fill the Snapcast setup form with the command's
    /// fields — the connection's and the local Snapclient's — in
    /// `SNAPCAST_SETUP_RULES` order, and submit it through the shared
    /// validation.
    pub(super) fn apply_gui_settings_snapcast_setup(&mut self, fields: [String; 11]) {
        self.app.fill_snapcast_setup_form(fields);
        self.app.submit_snapcast_setup();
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

    /// The Snapcast page's Test arm, as
    /// [`GuiCore::apply_gui_settings_emby_setup_test`] is for Emby: the typed
    /// certificate fields ride the form, so the Test checks the same TLS
    /// connection a Save would (change `add-snapcast-wss`).
    pub(super) fn apply_gui_settings_snapcast_setup_test(&mut self, fields: [String; 11]) {
        self.app.fill_snapcast_setup_form(fields.clone());
        let [host, port, ..] = fields;
        self.app.test_snapcast_setup(&host, &port);
    }

    /// The OPDS page's Test arm, as
    /// [`GuiCore::apply_gui_settings_subsonic_setup_test`] is for Subsonic: the
    /// typed values are checked against the catalog's root feed and nothing is
    /// saved.
    pub(super) fn apply_gui_settings_opds_setup_test(
        &mut self,
        server_url: &str,
        username: &str,
        password: &str,
    ) {
        self.app.test_opds_setup(server_url, username, password);
    }

    /// Row 5.2's `serviceAction` arm: run one Service action through the
    /// shared routing. The GUI sends only the setup pages' Remove intents
    /// (design D5): the overview's Manage feeds action is gone with the
    /// overview, and a stale frame's `ManageFeeds` reaches the shared routing,
    /// whose TUI request the GUI drops.
    pub(super) fn apply_gui_settings_service_action(&mut self, action: ServiceActionIntent) {
        self.app.route_service_action(action);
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
            GuiSetupService::Opds => self.app.clear_opds_setup_refusal(field),
            GuiSetupService::Snapcast => self.app.clear_snapcast_setup_refusal(field),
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
