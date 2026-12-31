use crate::app::App;
use crate::app::dispatch::session::service_startup::{
    SnapcastSetupRequest, start_emby_saved_credential_test, start_saved_credential_setup,
    start_setup,
};
use crate::app::dispatch::session::snapcast_setup_input;
use crate::app::state::service_setup::SetupService;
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

    /// Mount the setup forms the Service pages' always-visible fields read.
    /// Every Remote Service now keeps its fields in the window, so nothing is
    /// mounted in the core until 7.1 removes this hook.
    pub fn ensure_services_setup_forms(&mut self) {}

    /// Drop the Snapcast form's refusal when it names `field`, as
    /// [`Self::clear_emby_setup_refusal`] does for Emby.
    pub fn clear_snapcast_setup_refusal(&mut self, field: &str) {
        self.clear_setup_refusal(SetupService::Snapcast, field);
    }

    /// Drop the Emby form's refusal when it names `field` (change
    /// `per-source-settings-pages`, design D11 *Timing*): the refused field's
    /// own keystroke clears it, and a keystroke in another field leaves it
    /// standing.
    pub fn clear_emby_setup_refusal(&mut self, field: &str) {
        self.clear_setup_refusal(SetupService::Emby, field);
    }

    /// Drop the Audiobookshelf form's refusal when it names `field`, as
    /// [`Self::clear_emby_setup_refusal`] does for Emby.
    pub fn clear_audiobookshelf_setup_refusal(&mut self, field: &str) {
        self.clear_setup_refusal(SetupService::Audiobookshelf, field);
    }

    /// Submit the Snapcast setup (spec `snapcast-service`, change
    /// `add-snapcast-wss`): the shared check refuses an empty or invalid
    /// connection first, [`snapcast_setup_input::SnapclientValues::of_fields`]
    /// refuses a bad Snapclient value under its field, and validation runs off
    /// the core thread through the shared setup lifecycle. A running attempt on
    /// this Service ignores the submit.
    pub fn submit_snapcast_setup(&mut self, fields: [String; 11]) {
        if self.setup_attempt_runs(SetupService::Snapcast) {
            return;
        }
        let input = match check_snapcast_setup(&fields) {
            Ok(input) => input,
            Err(refusal) => {
                self.refuse_setup(SetupService::Snapcast, refusal);
                return;
            }
        };
        let snapclient = match snapcast_setup_input::SnapclientValues::of_fields(&fields) {
            Ok(snapclient) => snapclient,
            Err(refusal) => {
                self.refuse_setup(SetupService::Snapcast, refusal);
                return;
            }
        };
        let rx = (self.snapcast_setup_validation)(SnapcastSetupRequest { input, snapclient });
        self.begin_setup_save(SetupService::Snapcast, |s| &mut s.snapcast, rx);
    }

    /// Check the Audiobookshelf setup a Save or a Test submits, and return the
    /// server URL and the API key the attempt validates. The required check
    /// refuses the first empty field. An empty key keeps the saved one where it
    /// covers the typed server URL; a changed server URL is a connection the
    /// saved key cannot cover, and no saved key leaves the typed key as the only
    /// source (design D11).
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    fn check_audiobookshelf_setup(
        &self,
        fields: [String; 2],
    ) -> Result<(String, String), forms::FormRefusal> {
        let [server_url, typed_key] = fields;
        let values = forms::normalize_setup_values(
            &forms::AUDIOBOOKSHELF_SETUP_RULES,
            &[server_url, typed_key],
        );
        let server_url = values[0].clone();
        let saved_key = covering_audiobookshelf_key(&self.config.lock().unwrap(), &server_url);
        let saved = saved_key.is_some();
        forms::check_required(&forms::AUDIOBOOKSHELF_SETUP_RULES, &values, saved)?;
        let api_key = match saved_key {
            Some(key) if forms::value_is_empty(&values[1]) => key,
            _ => values[1].clone(),
        };
        Ok((server_url, api_key))
    }

    /// Submit the Audiobookshelf setup: the shared check refuses it, or the
    /// Save arms its validation. A running attempt on this Service ignores the
    /// submit.
    pub fn submit_audiobookshelf_setup(&mut self, fields: [String; 2]) {
        if self.setup_attempt_runs(SetupService::Audiobookshelf) {
            return;
        }
        match self.check_audiobookshelf_setup(fields) {
            Ok((server_url, api_key)) => {
                let rx = crate::app::dispatch::session::service_startup::start_audiobookshelf_setup(
                    server_url, api_key,
                );
                self.begin_setup_save(SetupService::Audiobookshelf, |s| &mut s.audiobookshelf, rx);
            }
            Err(refusal) => self.refuse_setup(SetupService::Audiobookshelf, refusal),
        }
    }

    /// Check the Emby setup a Save or a Test submits, in
    /// [`forms::EMBY_SETUP_RULES`] order. The values are normalized, and the
    /// required check runs with the saved credential's cover: an empty password
    /// keeps the saved credential where it covers the typed connection, and
    /// otherwise the check refuses it (design D11).
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    fn check_emby_setup(
        &self,
        fields: [String; 4],
    ) -> Result<CheckedEmbySetup, forms::FormRefusal> {
        let values = forms::normalize_setup_values(&forms::EMBY_SETUP_RULES, &fields);
        let config = self.config.lock().unwrap().clone();
        let saved = emby_credential_covers(&config, &values[0], &values[1]);
        forms::check_required(&forms::EMBY_SETUP_RULES, &values, saved)?;
        let [server_url, username, password, layout] = values;
        Ok(CheckedEmbySetup {
            password_kept: forms::value_is_empty(&password),
            levels: forms::levels_for_layout(&layout),
            server_url,
            username,
            password,
            config,
        })
    }

    /// Submit the Emby setup (the Save button): the shared check refuses it, or
    /// the Save arms its validation. An empty password validates the saved
    /// credential, and a typed one exchanges it. A running attempt on this
    /// Service ignores the submit.
    pub fn submit_emby_setup(&mut self, fields: [String; 4]) {
        if self.setup_attempt_runs(SetupService::Emby) {
            return;
        }
        match self.check_emby_setup(fields) {
            Ok(checked) => {
                let rx = if checked.password_kept {
                    start_saved_credential_setup(checked.config, checked.levels)
                } else {
                    start_setup(
                        checked.config,
                        checked.server_url,
                        checked.username,
                        checked.password,
                        checked.levels,
                    )
                };
                self.begin_setup_save(SetupService::Emby, |s| &mut s.emby, rx);
            }
            Err(refusal) => self.refuse_setup(SetupService::Emby, refusal),
        }
    }

    /// Test the typed Emby setup against its Service (the Service page's Test
    /// button): the shared check runs, and the Test validates the values
    /// without saving them, without changing the committed record, the worker,
    /// or the Owner signal. An empty password tests the saved credential. A
    /// running attempt on this Service ignores the Test.
    pub fn test_emby_setup(&mut self, fields: [String; 4]) {
        if self.setup_attempt_runs(SetupService::Emby) {
            return;
        }
        match self.check_emby_setup(fields) {
            Ok(checked) => {
                let rx = if checked.password_kept {
                    start_emby_saved_credential_test(checked.config)
                } else {
                    (self.emby_setup_test)(
                        checked.config,
                        checked.server_url,
                        checked.username,
                        checked.password,
                    )
                };
                self.begin_setup_test(SetupService::Emby, |s| &mut s.emby, rx);
            }
            Err(refusal) => self.refuse_setup(SetupService::Emby, refusal),
        }
    }

    /// Test the typed Audiobookshelf setup against its Service, saving
    /// nothing: the shared check refuses it, or the Test arms its probe. A
    /// running attempt on this Service ignores the Test.
    pub fn test_audiobookshelf_setup(&mut self, fields: [String; 2]) {
        if self.setup_attempt_runs(SetupService::Audiobookshelf) {
            return;
        }
        match self.check_audiobookshelf_setup(fields) {
            Ok((server_url, api_key)) => {
                let rx = (self.audiobookshelf_setup_test)(server_url, api_key);
                self.begin_setup_test(SetupService::Audiobookshelf, |s| &mut s.audiobookshelf, rx);
            }
            Err(refusal) => self.refuse_setup(SetupService::Audiobookshelf, refusal),
        }
    }

    /// Test the typed Snapcast setup against its Snapserver, saving nothing:
    /// the shared check refuses it, or the Test arms its probe. A running
    /// attempt on this Service ignores the Test.
    pub fn test_snapcast_setup(&mut self, fields: [String; 11]) {
        if self.setup_attempt_runs(SetupService::Snapcast) {
            return;
        }
        match check_snapcast_setup(&fields) {
            Ok(input) => {
                let rx = (self.snapcast_setup_test)(input);
                self.begin_setup_test(SetupService::Snapcast, |s| &mut s.snapcast, rx);
            }
            Err(refusal) => self.refuse_setup(SetupService::Snapcast, refusal),
        }
    }

    pub fn route_service_action(&mut self, intent: ServiceActionIntent) {
        match intent {
            ServiceActionIntent::ManageFeeds => {
                self.pending_overlay = Some(mbv_ui_model::overlay::OverlayRequest::OpenFeedsManage);
            }
            ServiceActionIntent::RemoveAudiobookshelf => self.request_audiobookshelf_removal(),
            ServiceActionIntent::RemoveSubsonic => self.request_subsonic_removal(),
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
            return;
        }
        if mbv_config::load_service_secret(mbv_queue::ServiceKind::Emby).is_none() {
            self.emby_runtime.state = ServiceState::NeedsAuthentication;
            return;
        }
        let generation = self.emby_runtime.begin_setup();
        self.setup.emby_startup_rx = Some(crate::app::dispatch::session::service_startup::start(
            config, generation,
        ));
    }
}

/// Check the Snapcast connection fields a Save or a Test submits, in
/// [`forms::SNAPCAST_SETUP_RULES`] order.
fn check_snapcast_setup(
    fields: &[String; snapcast_setup_input::SETUP_FIELDS],
) -> Result<snapcast_setup_input::SnapcastSetupInput, forms::FormRefusal> {
    forms::check_required(&forms::SNAPCAST_SETUP_RULES, fields, false)?;
    snapcast_setup_input::parse_setup_form(fields)
}

/// The state's label for a Service row. The wording lives in
/// [`ServiceState::label`], so this crate and the GUI's Snapcast twin paint
/// the same word for the same state.
fn service_state_label(state: ServiceState) -> &'static str {
    state.label()
}

/// The Emby setup a Save or a Test submits, checked by
/// [`App::check_emby_setup`]: the normalized connection, the typed password (empty
/// when the saved credential covers it), the Library layout's levels, and the
/// committed configuration the attempt runs against.
struct CheckedEmbySetup {
    config: crate::app::config::Config,
    server_url: String,
    username: String,
    password: String,
    levels: Vec<String>,
    password_kept: bool,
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
