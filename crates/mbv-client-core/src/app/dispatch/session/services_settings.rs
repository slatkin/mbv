use super::services_forms::{AudiobookshelfSetupForm, EmbySetupForm, SetupForm, SnapcastSetupForm};
use crate::app::App;
use crate::app::dispatch::session::snapcast_setup_input;
use crate::app::{ConfirmAction, ConfirmModal};
use crate::forms;
use mbv_core::service_runtime::ServiceState;
use mbv_ui_model::settings::{ServiceActionIntent, ServiceEntry, SettingsDestination};

impl App {
    pub(crate) fn open_services_settings(&mut self) {
        self.request_sidebar_open(mbv_ui_model::overlay::SidebarId::Settings);
        self.settings_destination = SettingsDestination::Services;
    }

    pub(in crate::app) fn open_keys_settings(&mut self) {
        self.request_sidebar_open(mbv_ui_model::overlay::SidebarId::Settings);
        self.settings_destination = SettingsDestination::Keys;
    }

    pub(in crate::app) fn open_panel_settings(&mut self) {
        self.request_sidebar_open(mbv_ui_model::overlay::SidebarId::Settings);
        self.settings_destination = SettingsDestination::Panel;
    }

    fn open_emby_setup(&mut self) {
        let previous = self.emby_runtime.state;
        let config = self.config.lock().unwrap().clone();
        self.setup.emby_setup_form = Some(EmbySetupForm::new(&config, previous));
    }

    /// Fill the Emby setup form with a submitted command's fields
    /// (`add-gui-settings-screen` design D5's `embySetup`): the window content
    /// sends a form's values as one command, and the shared submit validates
    /// them. An open form keeps its generation, so a resubmit while one runs
    /// is refused by [`Self::submit_emby_setup`] instead of orphaning it.
    pub fn fill_emby_setup_form(&mut self, server_url: String, username: String, password: String) {
        if self.setup.emby_setup_form.is_none() {
            self.open_emby_setup();
        }
        if let Some(form) = self.setup.emby_setup_form.as_mut() {
            form.fields = [server_url, username, password];
        }
    }

    /// Fill the Audiobookshelf setup form with a submitted command's fields
    /// (design D5's `audiobookshelfSetup`), as [`Self::fill_emby_setup_form`]
    /// does for Emby.
    pub fn fill_audiobookshelf_setup_form(&mut self, server_url: String, api_key: String) {
        if self.setup.audiobookshelf_setup_form.is_none() {
            self.open_audiobookshelf_setup();
        }
        if let Some(form) = self.setup.audiobookshelf_setup_form.as_mut() {
            form.fields = [server_url, api_key];
        }
    }

    fn open_snapcast_setup(&mut self) {
        let config = self.config.lock().unwrap().clone();
        self.open_snapcast_setup_from(&config);
    }

    fn open_snapcast_setup_from(&mut self, config: &crate::app::config::Config) {
        self.setup.snapcast_setup_form = Some(Self::snapcast_form(
            config,
            self.snapcast_runtime.gate.state,
        ));
    }

    /// The Snapcast setup form a fresh Services view starts from: its fields
    /// carry the committed setup (empty while Snapcast is Not configured, so
    /// the empty port names the default control port; a TLS host carries its
    /// `wss://` prefix), and the form holds no attempt.
    fn snapcast_form(
        config: &crate::app::config::Config,
        previous_state: ServiceState,
    ) -> SnapcastSetupForm {
        SnapcastSetupForm::fresh(
            snapcast_setup_input::setup_form_fields(config.snapcast_setup.as_ref()),
            previous_state,
        )
    }

    /// Mount the three setup forms the Service pages' always-visible fields
    /// read (`add-snapcast-service`, the visible-fields requirement):
    /// a missing form mounts seeded from the committed setup, and an idle
    /// mounted form re-seeds the same way, so arriving at the pane shows the
    /// saved values. A form an attempt or a message still owns is left alone:
    /// a running validation, a saved setup the Snapcast form keeps open until
    /// Ready, and a reported failure or success keep their fields until they
    /// end, whatever the pane shows meanwhile.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub fn ensure_services_setup_forms(&mut self) {
        let config = self.config.lock().unwrap().clone();
        if !self
            .setup
            .emby_setup_form
            .as_ref()
            .is_some_and(SetupForm::holds)
        {
            let state = self.emby_runtime.state;
            self.setup.emby_setup_form = Some(EmbySetupForm::new(&config, state));
        }
        if !self
            .setup
            .audiobookshelf_setup_form
            .as_ref()
            .is_some_and(SetupForm::holds)
        {
            self.open_audiobookshelf_setup_from(&config);
        }
        if !self
            .setup
            .snapcast_setup_form
            .as_ref()
            .is_some_and(SetupForm::holds)
        {
            self.open_snapcast_setup_from(&config);
        }
        self.ensure_subsonic_setup_form(&config);
    }

    /// Fill the Snapcast setup form with a submitted command's fields, as
    /// [`Self::fill_emby_setup_form`] does for Emby: the window content sends
    /// a form's values as one command, and the shared submit validates them.
    pub fn fill_snapcast_setup_form(&mut self, host: String, port: String) {
        self.fill_snapcast_setup_field(snapcast_setup_input::HOST_FIELD, host);
        self.fill_snapcast_setup_field(snapcast_setup_input::PORT_FIELD, port);
    }

    /// Change the Snapcast setup form's host field with one field's keystroke:
    /// only the edited field changes, so a keystroke in one field never
    /// carries the other field's value captured at a stale render (PR 1091
    /// review, 2026-12-03). The whole-form fill stays for a command that sets
    /// both fields.
    pub fn fill_snapcast_setup_host(&mut self, host: String) {
        self.fill_snapcast_setup_field(snapcast_setup_input::HOST_FIELD, host);
    }

    /// Change the Snapcast setup form's port field with one field's keystroke,
    /// as [`Self::fill_snapcast_setup_host`] changes the host.
    pub fn fill_snapcast_setup_port(&mut self, port: String) {
        self.fill_snapcast_setup_field(snapcast_setup_input::PORT_FIELD, port);
    }

    /// Change the Snapcast setup form's CA file field (change
    /// `add-snapcast-wss`), as [`Self::fill_snapcast_setup_host`] changes the
    /// host.
    pub fn fill_snapcast_setup_ca_file(&mut self, path: String) {
        self.fill_snapcast_setup_field(snapcast_setup_input::CA_FILE_FIELD, path);
    }

    /// Change the Snapcast setup form's client certificate field.
    pub fn fill_snapcast_setup_cert_file(&mut self, path: String) {
        self.fill_snapcast_setup_field(snapcast_setup_input::CERT_FILE_FIELD, path);
    }

    /// Change the Snapcast setup form's client key field.
    pub fn fill_snapcast_setup_key_file(&mut self, path: String) {
        self.fill_snapcast_setup_field(snapcast_setup_input::KEY_FILE_FIELD, path);
    }

    /// Change one Snapcast setup form field, opening the form while it is
    /// closed: only that field changes, and a refusal the form holds for this
    /// field clears with the keystroke (change `per-source-settings-pages`,
    /// design D11 *Timing*).
    fn fill_snapcast_setup_field(&mut self, field: usize, value: String) {
        if self.setup.snapcast_setup_form.is_none() {
            self.open_snapcast_setup();
        }
        if let Some(form) = self.setup.snapcast_setup_form.as_mut() {
            form.fields[field] = value;
            form.clear_refusal_in(forms::SNAPCAST_SETUP_RULES[field].name);
        }
    }

    /// Drop the Emby form's refusal when it names `field` (change
    /// `per-source-settings-pages`, design D11 *Timing*): the refused field's
    /// own keystroke clears it, and a keystroke in another field leaves it
    /// standing.
    pub fn clear_emby_setup_refusal(&mut self, field: &str) {
        if let Some(form) = self.setup.emby_setup_form.as_mut() {
            form.clear_refusal_in(field);
        }
    }

    /// Drop the Audiobookshelf form's refusal when it names `field`, as
    /// [`Self::clear_emby_setup_refusal`] does for Emby.
    pub fn clear_audiobookshelf_setup_refusal(&mut self, field: &str) {
        if let Some(form) = self.setup.audiobookshelf_setup_form.as_mut() {
            form.clear_refusal_in(field);
        }
    }

    /// Cancel the Snapcast setup form: the fields are always visible, so the
    /// form stays mounted and its fields revert to the committed setup while
    /// a running validation is cancelled.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub fn cancel_snapcast_setup(&mut self) {
        if let Some(form) = self.setup.snapcast_setup_form.as_mut()
            && let Some(generation) = form.generation.take()
        {
            self.snapcast_runtime
                .cancel_setup(generation, form.previous_state);
        }
        // A cancelled re-setup leaves the previous worker running; re-adopt
        // it so its events apply under the generation the cancellation left.
        self.snapcast_runtime.readopt_worker();
        self.setup.snapcast_setup_rx = None;
        let config = self.config.lock().unwrap().clone();
        if let Some(form) = self.setup.snapcast_setup_form.as_mut() {
            *form = Self::snapcast_form(&config, self.snapcast_runtime.gate.state);
        } else {
            self.open_snapcast_setup_from(&config);
        }
    }

    /// Submit the Snapcast setup form (spec `snapcast-service`, change
    /// `add-snapcast-wss`): the required check
    /// ([`crate::forms::check_required`]) refuses an empty host or port first,
    /// the form's one parse
    /// ([`snapcast_setup_input::parse_setup_form`]) refuses a bad value with
    /// its message, and
    /// validation runs off the core thread with a generation-guarded
    /// completion. A resubmit while one validation runs is refused. The form
    /// keeps the typed values through validation and connecting: only a Ready
    /// Service (or an explicit cancel) closes it.
    pub fn submit_snapcast_setup(&mut self) {
        let Some(form) = self.setup.snapcast_setup_form.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        if let Err(refusal) =
            forms::check_required(&forms::SNAPCAST_SETUP_RULES, &form.fields, false)
        {
            form.refuse(refusal);
            return;
        }
        form.clear_refusal();
        let input = match snapcast_setup_input::parse_setup_form(&form.fields) {
            Ok(input) => input,
            Err(refusal) => {
                form.refuse(refusal);
                return;
            }
        };
        for field in &mut form.fields {
            *field = field.trim().to_owned();
        }
        // A submit of a form a previous save kept open re-arms the hold: the
        // new attempt decides again whether the Service completes it.
        form.close_on_ready = false;
        // The rollback target is the Service state as of this submit: the
        // form a saved setup keeps open survives a successful save while the
        // Service connects, so a failed re-submit must restore the state the
        // runtime was in when the user submitted — not the state the form
        // opened from, which would park a saved, connected setup behind a
        // Not-configured state no intent acts on (PR 1091 review,
        // 2026-12-03).
        form.previous_state = self.snapcast_runtime.gate.state;
        let generation = self.snapcast_runtime.begin_setup();
        form.generation = Some(generation);
        form.busy = true;
        // The attempt arms over the form's whole report: a success line an
        // earlier Test left must not paint beside this attempt's outcome.
        form.success.clear();
        form.error = "Validating Snapcast setup…".into();
        let previous = form.previous_state;
        let rx = (self.snapcast_setup_validation)(input, generation, previous);
        self.setup.snapcast_setup_rx = Some(rx);
    }

    fn open_audiobookshelf_setup(&mut self) {
        let config = self.config.lock().unwrap().clone();
        self.open_audiobookshelf_setup_from(&config);
    }

    fn open_audiobookshelf_setup_from(&mut self, config: &crate::app::config::Config) {
        self.setup.audiobookshelf_setup_form = Some(AudiobookshelfSetupForm::fresh(
            [
                config
                    .audiobookshelf_setup
                    .as_ref()
                    .map_or_else(String::new, |s| s.server_url.clone()),
                String::new(),
            ],
            self.audiobookshelf_runtime.state,
        ));
    }

    /// Cancel the Emby setup form: the fields are always visible, so the
    /// form stays mounted and its fields revert to the committed values while
    /// a running validation is cancelled.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub fn cancel_emby_setup(&mut self) {
        if let Some(form) = self.setup.emby_setup_form.as_mut()
            && let Some(generation) = form.generation.take()
        {
            self.emby_runtime
                .cancel_setup(generation, form.previous_state);
        }
        self.setup.emby_setup_rx = None;
        let config = self.config.lock().unwrap().clone();
        let state = self.emby_runtime.state;
        self.setup.emby_setup_form = Some(EmbySetupForm::new(&config, state));
    }

    /// Cancel the Audiobookshelf setup form, as [`Self::cancel_emby_setup`]
    /// does for Emby.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub fn cancel_audiobookshelf_setup(&mut self) {
        if let Some(form) = self.setup.audiobookshelf_setup_form.as_mut()
            && let Some(generation) = form.generation.take()
        {
            self.audiobookshelf_runtime
                .cancel_setup(generation, form.previous_state);
        }
        self.setup.audiobookshelf_setup_rx = None;
        let config = self.config.lock().unwrap().clone();
        self.open_audiobookshelf_setup_from(&config);
    }

    /// Submit the Audiobookshelf setup form: the required check
    /// ([`crate::forms::check_required`]) refuses the first empty field, then
    /// the submit either keeps the saved key or spends the typed one.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn submit_audiobookshelf_setup(&mut self) {
        let Some(form) = self.setup.audiobookshelf_setup_form.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        let config = self.config.lock().unwrap().clone();
        let values =
            forms::normalize_setup_values(&forms::AUDIOBOOKSHELF_SETUP_RULES, &form.fields);
        let server_url = values[0].clone();
        // An empty API key keeps the saved one, which the worker validates
        // against the typed server URL; a changed server URL is a connection
        // the saved key cannot cover, and no saved key leaves the field as the
        // only source (design D11).
        let saved_key = covering_audiobookshelf_key(&config, &server_url);
        let saved = saved_key.is_some();
        if let Err(refusal) =
            forms::check_required(&forms::AUDIOBOOKSHELF_SETUP_RULES, &values, saved)
        {
            form.refuse(refusal);
            return;
        }
        form.clear_refusal();
        form.fields[0].clone_from(&server_url);
        let api_key = match saved_key {
            Some(key) if forms::value_is_empty(&values[1]) => key,
            _ => std::mem::take(&mut form.fields[1]),
        };
        // The rollback target is the Service state as of this submit, as the
        // Snapcast submit captures it: the always-mounted form outlives the
        // state it was seeded from.
        form.previous_state = self.audiobookshelf_runtime.state;
        let generation = self.audiobookshelf_runtime.begin_setup();
        form.generation = Some(generation);
        form.busy = true;
        // The attempt arms over the form's whole report, as the Snapcast
        // submit does: an earlier Test's success line does not survive it.
        form.success.clear();
        form.error = "Validating Audiobookshelf setup…".into();
        self.setup.audiobookshelf_setup_rx = Some(
            crate::app::dispatch::session::service_startup::start_audiobookshelf_setup(
                server_url,
                api_key,
                generation,
                form.previous_state,
            ),
        );
    }

    /// Test the typed Emby setup against its Service (the Service pages'
    /// always-visible forms, add-snapcast-service): the typed values are
    /// validated without saving them, without changing the committed record,
    /// the worker, or the Owner signal. The result lands in the form's
    /// success or error line.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub fn test_emby_setup(&mut self, server_url: &str, username: &str, password: &str) {
        let Some(form) = self.setup.emby_setup_form.as_mut() else {
            return;
        };
        let values = forms::normalize_setup_values(
            &forms::EMBY_SETUP_RULES,
            &[
                server_url.to_owned(),
                username.to_owned(),
                password.to_owned(),
            ],
        );
        let server_url = values[0].clone();
        let username = values[1].clone();
        let config = self.config.lock().unwrap().clone();
        // An empty password tests the saved credential against the committed
        // setup, as the keep-save does; a typed password tests the typed
        // values. A saved credential cannot cover a changed connection, so the
        // check refuses an empty field over a changed identity (design D11).
        let saved = emby_credential_covers(&config, &server_url, &username);
        if let Err(refusal) = forms::check_required(&forms::EMBY_SETUP_RULES, &values, saved) {
            form.success.clear();
            form.refuse(refusal);
            return;
        }
        form.clear_refusal();
        form.success.clear();
        form.error = "Testing Emby connection…".into();
        if forms::value_is_empty(&values[2]) {
            // The check admitted the empty password for a saved credential.
            self.setup.emby_test_rx = Some(
                crate::app::dispatch::session::service_startup::start_emby_saved_credential_test(
                    config,
                ),
            );
            return;
        }
        self.setup.emby_test_rx = Some((self.emby_setup_test)(
            config,
            server_url,
            username,
            values[2].clone(),
        ));
    }

    /// Test the typed Audiobookshelf setup against its Service, as
    /// [`Self::test_emby_setup`] does for Emby.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn test_audiobookshelf_setup(&mut self, server_url: &str, api_key: &str) {
        let Some(form) = self.setup.audiobookshelf_setup_form.as_mut() else {
            return;
        };
        let values = forms::normalize_setup_values(
            &forms::AUDIOBOOKSHELF_SETUP_RULES,
            &[server_url.to_owned(), api_key.to_owned()],
        );
        let server_url = values[0].clone();
        let config = self.config.lock().unwrap().clone();
        // An empty API key tests the saved one against the typed server URL,
        // as the keep-save validates it.
        let saved_key = covering_audiobookshelf_key(&config, &server_url);
        let saved = saved_key.is_some();
        if let Err(refusal) =
            forms::check_required(&forms::AUDIOBOOKSHELF_SETUP_RULES, &values, saved)
        {
            form.success.clear();
            form.refuse(refusal);
            return;
        }
        form.clear_refusal();
        let api_key = match saved_key {
            Some(key) if forms::value_is_empty(&values[1]) => key,
            _ => values[1].clone(),
        };
        form.success.clear();
        form.error = "Testing Audiobookshelf connection…".into();
        self.setup.audiobookshelf_test_setup_rx =
            Some((self.audiobookshelf_setup_test)(server_url, api_key));
    }

    /// Test the typed Snapcast setup against its Snapserver, as
    /// [`Self::test_emby_setup`] does for Emby: `host` and `port` are the
    /// typed pair, and the certificate fields come from the form, so the Test
    /// runs the same TLS connection a Save would (change `add-snapcast-wss`).
    /// The values go through the same required check and the same parse as
    /// Save.
    pub fn test_snapcast_setup(&mut self, host: &str, port: &str) {
        let Some(form) = self.setup.snapcast_setup_form.as_mut() else {
            return;
        };
        let mut fields = form.fields.clone();
        host.clone_into(&mut fields[snapcast_setup_input::HOST_FIELD]);
        port.clone_into(&mut fields[snapcast_setup_input::PORT_FIELD]);
        form.success.clear();
        if let Err(refusal) = forms::check_required(&forms::SNAPCAST_SETUP_RULES, &fields, false) {
            form.refuse(refusal);
            return;
        }
        form.clear_refusal();
        let input = match snapcast_setup_input::parse_setup_form(&fields) {
            Ok(input) => input,
            Err(refusal) => {
                form.refuse(refusal);
                return;
            }
        };
        form.error = "Testing Snapcast connection…".into();
        self.setup.snapcast_test_rx = Some((self.snapcast_setup_test)(input));
    }

    pub(in crate::app) fn handle_emby_setup_worker_disconnect(&mut self) {
        let Some(form) = self.setup.emby_setup_form.as_mut() else {
            self.setup.emby_setup_rx = None;
            return;
        };
        if let Some(generation) = form.generation {
            self.emby_runtime
                .cancel_setup(generation, form.previous_state);
        } else {
            self.emby_runtime.state = form.previous_state;
        }
        form.busy = false;
        form.fields[2].clear();
        form.error = "Emby setup stopped unexpectedly; check the server and retry".into();
        self.setup.emby_setup_rx = None;
    }

    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn submit_emby_setup(&mut self) {
        let Some(form) = self.setup.emby_setup_form.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        let values = forms::normalize_setup_values(&forms::EMBY_SETUP_RULES, &form.fields);
        let server_url = values[0].clone();
        let username = values[1].clone();
        // An empty password keeps the saved credential: the worker revalidates
        // it against the committed setup, so a Save the user made to rename
        // nothing (or to refresh the connection) does not demand a password
        // they have long stopped remembering (change
        // `per-source-settings-pages`). A changed server URL or username is a
        // new connection, and the saved credential cannot cover it, so the
        // required check refuses the empty password (design D11).
        let config = self.config.lock().unwrap().clone();
        let saved = emby_credential_covers(&config, &server_url, &username);
        if let Err(refusal) = forms::check_required(&forms::EMBY_SETUP_RULES, &values, saved) {
            form.refuse(refusal);
            return;
        }
        form.clear_refusal();
        let password_kept = forms::value_is_empty(&values[2]);
        form.fields[0].clone_from(&server_url);
        form.fields[1].clone_from(&username);
        // The rollback target is the Service state as of this submit, as the
        // Snapcast submit captures it: the always-mounted form outlives the
        // state it was seeded from.
        form.previous_state = self.emby_runtime.state;
        let generation = self.emby_runtime.begin_setup();
        form.generation = Some(generation);
        form.busy = true;
        // The attempt arms over the form's whole report, as the Snapcast
        // submit does: an earlier Test's success line does not survive it.
        form.success.clear();
        form.error = "Validating Emby setup…".into();
        let previous = form.previous_state;
        if password_kept {
            self.setup.emby_setup_rx = Some(
                crate::app::dispatch::session::service_startup::start_saved_credential_setup(
                    config, generation, previous,
                ),
            );
            return;
        }
        let password = std::mem::take(&mut form.fields[2]);
        self.setup.emby_setup_rx =
            Some(crate::app::dispatch::session::service_startup::start_setup(
                config, server_url, username, password, generation, previous,
            ));
    }

    pub fn route_service_action(&mut self, intent: ServiceActionIntent) {
        match intent {
            ServiceActionIntent::ManageFeeds => {
                self.pending_overlay = Some(mbv_ui_model::overlay::OverlayRequest::OpenFeedsManage);
            }
            ServiceActionIntent::SetupAudiobookshelf
            | ServiceActionIntent::ReplaceAudiobookshelf => {
                self.open_audiobookshelf_setup();
            }
            ServiceActionIntent::TestAudiobookshelf => self.test_audiobookshelf_connection(),
            ServiceActionIntent::RemoveAudiobookshelf => self.request_audiobookshelf_removal(),
            ServiceActionIntent::RemoveSubsonic => self.request_subsonic_removal(),
            ServiceActionIntent::SetupEmby | ServiceActionIntent::RepairEmby => {
                self.open_emby_setup();
            }
            ServiceActionIntent::RemoveEmby => self.request_emby_removal(),
            ServiceActionIntent::RetryEmby => self.retry_emby(),
        }
    }

    pub fn request_emby_removal(&mut self) {
        if self.emby_runtime.state == ServiceState::NotConfigured {
            return;
        }
        self.ask_confirm(ConfirmModal::two_button(
            "Remove Emby? Service-owned setup and state will be cleared.".into(),
            "Confirm",
            "Cancel",
            ConfirmAction::RemoveEmby,
        ));
    }

    pub(in crate::app) fn request_audiobookshelf_removal(&mut self) {
        if self.audiobookshelf_runtime.state == ServiceState::NotConfigured {
            return;
        }
        self.ask_confirm(ConfirmModal::two_button(
            "Remove Audiobookshelf? Service-owned setup and state will be cleared.".into(),
            "Confirm",
            "Cancel",
            ConfirmAction::RemoveAudiobookshelf,
        ));
    }

    /// Raise the Snapcast removal confirmation (spec `gui-settings-screen`:
    /// "Remove SHALL ask for confirmation").
    pub fn request_snapcast_removal(&mut self) {
        if self.snapcast_runtime.gate.state == ServiceState::NotConfigured {
            return;
        }
        self.ask_confirm(ConfirmModal::two_button(
            "Remove Snapcast? Service-owned setup and state will be cleared.".into(),
            "Confirm",
            "Cancel",
            ConfirmAction::RemoveSnapcast,
        ));
    }

    pub fn service_state_label(&self, entry: ServiceEntry) -> &'static str {
        match entry {
            ServiceEntry::Emby => service_state_label(self.emby_runtime.state),
            ServiceEntry::Audiobookshelf => service_state_label(self.audiobookshelf_runtime.state),
            ServiceEntry::Subsonic => service_state_label(self.subsonic_runtime.gate.state),
            // Feeds holds no runtime state of its own, so the enabled flag is
            // the one fact that can disable it: a disabled Feeds Service
            // reports the same state a disabled worker would.
            ServiceEntry::Feeds => {
                if self.service_enabled(entry.service()) {
                    service_state_label(ServiceState::Ready)
                } else {
                    service_state_label(ServiceState::Disabled)
                }
            }
        }
    }

    fn retry_emby(&mut self) {
        if self.emby_runtime.state != ServiceState::Unavailable {
            return;
        }
        let config = self.config.lock().unwrap().clone();
        if config.emby_setup.is_none() {
            self.emby_runtime.state = ServiceState::NotConfigured;
            self.open_emby_setup();
            return;
        }
        if mbv_config::load_service_secret(mbv_queue::ServiceKind::Emby).is_none() {
            self.emby_runtime.state = ServiceState::NeedsAuthentication;
            self.open_emby_setup();
            return;
        }
        let generation = self.emby_runtime.begin_setup();
        self.setup.emby_startup_rx = Some(crate::app::dispatch::session::service_startup::start(
            config, generation,
        ));
    }
}

/// The state's label for a Service row. The wording lives in
/// [`ServiceState::label`], so this crate and the GUI's Snapcast twin paint
/// the same word for the same state.
fn service_state_label(state: ServiceState) -> &'static str {
    state.label()
}

/// Whether the saved Emby credential covers the connection the form submits:
/// a credential exists and the committed setup still names that connection
/// (design D11). A legacy setup whose record holds no username covers an empty
/// typed name only, as the identity guard answers.
fn emby_credential_covers(
    config: &crate::app::config::Config,
    server_url: &str,
    username: &str,
) -> bool {
    mbv_config::load_service_secret(mbv_queue::ServiceKind::Emby).is_some()
        && config.emby_setup.as_ref().is_some_and(|setup| {
            forms::identity_unchanged(&setup.server_url, &setup.username, server_url, username)
        })
}

/// The saved Audiobookshelf key where it covers the server the form submits,
/// as [`emby_credential_covers`] answers for Emby: the setup holds no account
/// name, so the server URL is the whole connection.
fn covering_audiobookshelf_key(
    config: &crate::app::config::Config,
    server_url: &str,
) -> Option<String> {
    config
        .audiobookshelf_setup
        .as_ref()
        .filter(|setup| forms::identity_unchanged(&setup.server_url, "", server_url, ""))
        .and_then(|_| mbv_config::load_service_secret(mbv_queue::ServiceKind::Audiobookshelf))
}
