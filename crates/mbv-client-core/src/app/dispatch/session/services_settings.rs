use crate::app::App;
use crate::app::{ConfirmAction, ConfirmModal};
use mbv_core::service_runtime::ServiceState;
use mbv_ui_model::settings::{ServiceActionIntent, ServiceEntry, SettingsDestination};

pub(in crate::app) struct EmbySetupForm {
    pub(in crate::app) fields: [String; 3],
    pub(in crate::app) focus: usize,
    pub(in crate::app) busy: bool,
    pub(in crate::app) error: String,
    /// The success line a Test left, empty while it reports none.
    pub(in crate::app) success: String,
    pub(in crate::app) generation: Option<mbv_core::service_runtime::SetupGeneration>,
    pub(in crate::app) previous_state: ServiceState,
}

pub(in crate::app) struct AudiobookshelfSetupForm {
    pub(in crate::app) fields: [String; 2],
    pub(in crate::app) focus: usize,
    pub(in crate::app) busy: bool,
    pub(in crate::app) error: String,
    /// The success line a Test left, empty while it reports none.
    pub(in crate::app) success: String,
    pub(in crate::app) generation: Option<mbv_core::service_runtime::SetupGeneration>,
    pub(in crate::app) previous_state: ServiceState,
}

/// The Snapcast setup form (`add-snapcast-service`, design D7): field 0 is
/// the host, field 1 the port. An empty port means the Snapserver HTTP
/// control port (1780).
pub(in crate::app) struct SnapcastSetupForm {
    pub(in crate::app) fields: [String; 2],
    pub(in crate::app) focus: usize,
    pub(in crate::app) busy: bool,
    pub(in crate::app) error: String,
    /// The success line a Test left, empty while it reports none.
    pub(in crate::app) success: String,
    pub(in crate::app) generation: Option<mbv_core::service_runtime::SetupGeneration>,
    pub(in crate::app) previous_state: ServiceState,
    /// The form's validation saved the setup, so the form carries its values
    /// until the Service reports Ready and closes with it. A cancel no longer
    /// rolls the runtime back: the saved setup owns the connection.
    pub(in crate::app) close_on_ready: bool,
}

impl EmbySetupForm {
    fn new(config: &crate::app::config::Config, previous_state: ServiceState) -> Self {
        Self {
            fields: [
                config.emby_setup.as_ref().map_or_else(
                    || config.server_url.trim_end_matches('/').to_string(),
                    |setup| setup.server_url.clone(),
                ),
                String::new(),
                String::new(),
            ],
            focus: 1,
            busy: false,
            error: String::new(),
            success: String::new(),
            generation: None,
            previous_state,
        }
    }
}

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
        self.setup.snapcast_setup_form =
            Some(Self::snapcast_form(config, self.snapcast_runtime.state));
    }

    /// The Snapcast setup form a fresh Services view starts from: its fields
    /// carry the committed setup (empty while Snapcast is Not configured, so
    /// the empty port names the default control port), and the form holds no
    /// attempt.
    fn snapcast_form(
        config: &crate::app::config::Config,
        previous_state: ServiceState,
    ) -> SnapcastSetupForm {
        SnapcastSetupForm {
            fields: [
                config
                    .snapcast_setup
                    .as_ref()
                    .map_or_else(String::new, |s| s.host.clone()),
                config
                    .snapcast_setup
                    .as_ref()
                    .map_or_else(String::new, |s| s.port.to_string()),
            ],
            focus: 0,
            busy: false,
            error: String::new(),
            success: String::new(),
            generation: None,
            previous_state,
            close_on_ready: false,
        }
    }

    /// Mount the three setup forms the Sources pane's always-visible fields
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
            .is_some_and(emby_form_holds)
        {
            let state = self.emby_runtime.state;
            self.setup.emby_setup_form = Some(EmbySetupForm::new(&config, state));
        }
        if !self
            .setup
            .audiobookshelf_setup_form
            .as_ref()
            .is_some_and(audiobookshelf_form_holds)
        {
            let state = self.audiobookshelf_runtime.state;
            self.setup.audiobookshelf_setup_form = Some(AudiobookshelfSetupForm {
                fields: [
                    config
                        .audiobookshelf_setup
                        .as_ref()
                        .map_or_else(String::new, |s| s.server_url.clone()),
                    String::new(),
                ],
                focus: 1,
                busy: false,
                error: String::new(),
                success: String::new(),
                generation: None,
                previous_state: state,
            });
        }
        if !self
            .setup
            .snapcast_setup_form
            .as_ref()
            .is_some_and(snapcast_form_holds)
        {
            let state = self.snapcast_runtime.state;
            self.setup.snapcast_setup_form = Some(Self::snapcast_form(&config, state));
        }
    }

    /// Fill the Snapcast setup form with a submitted command's fields, as
    /// [`Self::fill_emby_setup_form`] does for Emby: the window content sends
    /// a form's values as one command, and the shared submit validates them.
    pub fn fill_snapcast_setup_form(&mut self, host: String, port: String) {
        if self.setup.snapcast_setup_form.is_none() {
            self.open_snapcast_setup();
        }
        if let Some(form) = self.setup.snapcast_setup_form.as_mut() {
            form.fields = [host, port];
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
            *form = Self::snapcast_form(&config, self.snapcast_runtime.state);
        } else {
            self.open_snapcast_setup_from(&config);
        }
    }

    /// Submit the Snapcast setup form (spec `snapcast-service`): the host is
    /// required, an empty port means the default Snapserver control port, and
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
        let host = form.fields[0].trim().to_string();
        if host.is_empty() {
            form.error = "Host is required".into();
            form.focus = 0;
            return;
        }
        let port_text = form.fields[1].trim().to_string();
        let port = if port_text.is_empty() {
            mbv_config::DEFAULT_SNAPCAST_PORT
        } else if let Ok(port @ 1..) = port_text.parse::<u16>() {
            port
        } else {
            form.error = "Port must be a number between 1 and 65535".into();
            form.focus = 1;
            return;
        };
        form.fields[0].clone_from(&host);
        form.fields[1].clone_from(&port_text);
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
        form.previous_state = self.snapcast_runtime.state;
        let generation = self.snapcast_runtime.begin_setup();
        form.generation = Some(generation);
        form.busy = true;
        form.error = "Validating Snapcast setup…".into();
        let previous = form.previous_state;
        let rx = (self.snapcast_setup_validation)(host, port, generation, previous);
        self.setup.snapcast_setup_rx = Some(rx);
    }

    fn open_audiobookshelf_setup(&mut self) {
        let config = self.config.lock().unwrap().clone();
        self.open_audiobookshelf_setup_from(&config);
    }

    fn open_audiobookshelf_setup_from(&mut self, config: &crate::app::config::Config) {
        self.setup.audiobookshelf_setup_form = Some(AudiobookshelfSetupForm {
            fields: [
                config
                    .audiobookshelf_setup
                    .as_ref()
                    .map_or_else(String::new, |s| s.server_url.clone()),
                String::new(),
            ],
            focus: 1,
            busy: false,
            error: String::new(),
            success: String::new(),
            generation: None,
            previous_state: self.audiobookshelf_runtime.state,
        });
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

    pub fn submit_audiobookshelf_setup(&mut self) {
        let Some(form) = self.setup.audiobookshelf_setup_form.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        let server_url = form.fields[0].trim().trim_end_matches('/').to_string();
        if server_url.is_empty() || form.fields[1].trim().is_empty() {
            form.error = "Server URL and API key are required".into();
            form.fields[1].clear();
            form.focus = usize::from(!server_url.is_empty());
            return;
        }
        form.fields[0].clone_from(&server_url);
        let api_key = std::mem::take(&mut form.fields[1]);
        // The rollback target is the Service state as of this submit, as the
        // Snapcast submit captures it: the always-mounted form outlives the
        // state it was seeded from.
        form.previous_state = self.audiobookshelf_runtime.state;
        let generation = self.audiobookshelf_runtime.begin_setup();
        form.generation = Some(generation);
        form.busy = true;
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

    /// Test the typed Emby setup against its Service (the Sources pane's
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
        let server_url = server_url.trim().trim_end_matches('/').to_string();
        let username = username.trim().to_string();
        if server_url.is_empty() || username.is_empty() || password.is_empty() {
            form.success.clear();
            form.error = "Server URL, username, and password are required".into();
            return;
        }
        form.success.clear();
        form.error = "Testing Emby connection…".into();
        let config = self.config.lock().unwrap().clone();
        self.setup.emby_test_rx = Some((self.emby_setup_test)(
            config,
            server_url,
            username,
            password.to_string(),
        ));
    }

    /// Test the typed Audiobookshelf setup against its Service, as
    /// [`Self::test_emby_setup`] does for Emby.
    pub fn test_audiobookshelf_setup(&mut self, server_url: &str, api_key: &str) {
        let Some(form) = self.setup.audiobookshelf_setup_form.as_mut() else {
            return;
        };
        let server_url = server_url.trim().trim_end_matches('/').to_string();
        if server_url.is_empty() || api_key.trim().is_empty() {
            form.success.clear();
            form.error = "Server URL and API key are required".into();
            return;
        }
        form.success.clear();
        form.error = "Testing Audiobookshelf connection…".into();
        self.setup.audiobookshelf_test_setup_rx = Some((self.audiobookshelf_setup_test)(
            server_url,
            api_key.to_string(),
        ));
    }

    /// Test the typed Snapcast setup against its Snapserver, as
    /// [`Self::test_emby_setup`] does for Emby: an empty port names the
    /// default Snapserver control port.
    pub fn test_snapcast_setup(&mut self, host: &str, port: &str) {
        let Some(form) = self.setup.snapcast_setup_form.as_mut() else {
            return;
        };
        let host = host.trim().to_string();
        if host.is_empty() {
            form.success.clear();
            form.error = "Host is required".into();
            return;
        }
        let port_text = port.trim().to_string();
        let port = if port_text.is_empty() {
            mbv_config::DEFAULT_SNAPCAST_PORT
        } else if let Ok(port @ 1..) = port_text.parse::<u16>() {
            port
        } else {
            form.success.clear();
            form.error = "Port must be a number between 1 and 65535".into();
            return;
        };
        form.success.clear();
        form.error = "Testing Snapcast connection…".into();
        self.setup.snapcast_test_rx = Some((self.snapcast_setup_test)(host, port));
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
        let server_url = form.fields[0].trim().trim_end_matches('/').to_string();
        let username = form.fields[1].trim().to_string();
        if server_url.is_empty() || username.is_empty() || form.fields[2].is_empty() {
            form.error = "Server URL, username, and password are required".into();
            form.fields[2].clear();
            form.focus = if server_url.is_empty() {
                0
            } else if username.is_empty() {
                1
            } else {
                2
            };
            return;
        }
        form.fields[0].clone_from(&server_url);
        form.fields[1].clone_from(&username);
        let password = std::mem::take(&mut form.fields[2]);
        // The rollback target is the Service state as of this submit, as the
        // Snapcast submit captures it: the always-mounted form outlives the
        // state it was seeded from.
        form.previous_state = self.emby_runtime.state;
        let generation = self.emby_runtime.begin_setup();
        form.generation = Some(generation);
        form.busy = true;
        form.error = "Validating Emby setup…".into();
        let previous = form.previous_state;
        let config = self.config.lock().unwrap().clone();
        self.setup.emby_setup_rx =
            Some(crate::app::dispatch::session::service_startup::start_setup(
                config, server_url, username, password, generation, previous,
            ));
    }

    pub fn activate_service_entry(&mut self, entry: ServiceEntry) {
        let intent = match entry {
            ServiceEntry::Emby => match self.emby_runtime.state {
                ServiceState::NotConfigured | ServiceState::NeedsAuthentication => {
                    ServiceActionIntent::SetupEmby
                }
                ServiceState::Connecting => return,
                ServiceState::Ready => ServiceActionIntent::RepairEmby,
                ServiceState::Unavailable => ServiceActionIntent::RetryEmby,
            },
            ServiceEntry::Audiobookshelf => match self.audiobookshelf_runtime.state {
                ServiceState::NotConfigured | ServiceState::NeedsAuthentication => {
                    ServiceActionIntent::SetupAudiobookshelf
                }
                ServiceState::Connecting => return,
                ServiceState::Ready => ServiceActionIntent::SetupAudiobookshelf,
                ServiceState::Unavailable => ServiceActionIntent::TestAudiobookshelf,
            },
            ServiceEntry::Feeds => ServiceActionIntent::ManageFeeds,
        };
        self.route_service_action(intent);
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
            ServiceActionIntent::SetupEmby | ServiceActionIntent::RepairEmby => {
                self.open_emby_setup();
            }
            ServiceActionIntent::RemoveEmby => self.request_emby_removal(),
            ServiceActionIntent::RetryEmby => self.retry_emby(),
        }
    }

    #[must_use]
    pub fn service_entry_name(entry: ServiceEntry) -> &'static str {
        match entry {
            ServiceEntry::Emby => "Emby",
            ServiceEntry::Audiobookshelf => "Audiobookshelf",
            ServiceEntry::Feeds => "Feeds",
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
        if self.snapcast_runtime.state == ServiceState::NotConfigured {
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
            ServiceEntry::Feeds => "Always present",
        }
    }

    /// The Service actions the GUI's Services section offers for `entry`
    /// (`add-gui-settings-screen` design D9): the intents
    /// [`Self::activate_service_entry`] resolves and the TUI's action hints
    /// name for the Service's current state. Each intent paints its own label
    /// ([`ServiceActionIntent::label`]), so the GUI offers one button per
    /// action where the TUI paints one key-hint sentence.
    pub fn service_action_intents(&self, entry: ServiceEntry) -> Vec<ServiceActionIntent> {
        use ServiceActionIntent as Intent;
        match entry {
            ServiceEntry::Emby => match self.emby_runtime.state {
                ServiceState::Connecting => Vec::new(),
                ServiceState::NotConfigured | ServiceState::NeedsAuthentication => {
                    vec![Intent::SetupEmby]
                }
                ServiceState::Ready => vec![Intent::RepairEmby, Intent::RemoveEmby],
                ServiceState::Unavailable => vec![Intent::RetryEmby],
            },
            ServiceEntry::Audiobookshelf => match self.audiobookshelf_runtime.state {
                ServiceState::Connecting => Vec::new(),
                ServiceState::NotConfigured => vec![Intent::SetupAudiobookshelf],
                ServiceState::NeedsAuthentication => vec![
                    Intent::SetupAudiobookshelf,
                    Intent::ReplaceAudiobookshelf,
                    Intent::RemoveAudiobookshelf,
                ],
                ServiceState::Ready | ServiceState::Unavailable => vec![
                    Intent::TestAudiobookshelf,
                    Intent::SetupAudiobookshelf,
                    Intent::ReplaceAudiobookshelf,
                    Intent::RemoveAudiobookshelf,
                ],
            },
            ServiceEntry::Feeds => vec![Intent::ManageFeeds],
        }
    }

    pub fn service_action_label(&self, entry: ServiceEntry) -> &'static str {
        match entry {
            ServiceEntry::Emby => match self.emby_runtime.state {
                ServiceState::NotConfigured | ServiceState::NeedsAuthentication => "Set up Emby",
                ServiceState::Connecting => "",
                ServiceState::Ready => "Repair / replace (d removes)",
                ServiceState::Unavailable => "Retry connection",
            },
            ServiceEntry::Audiobookshelf => match self.audiobookshelf_runtime.state {
                ServiceState::NotConfigured => "Set up Audiobookshelf",
                ServiceState::Connecting => "",
                ServiceState::Ready | ServiceState::Unavailable => {
                    "Test (t) · Repair · Replace (r) · Remove (d)"
                }
                ServiceState::NeedsAuthentication => "Repair · Replace (r) · Remove (d)",
            },
            ServiceEntry::Feeds => "Manage feeds",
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
        let generation = self.emby_runtime.begin_retry();
        self.setup.emby_startup_rx = Some(crate::app::dispatch::session::service_startup::start(
            config, generation,
        ));
    }

    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn service_context(&self, entry: ServiceEntry) -> String {
        match entry {
            ServiceEntry::Feeds => match self.config.lock().unwrap().feeds.len() {
                0 => "No subscriptions".into(),
                n => format!("{n} subscription{}", if n == 1 { "" } else { "s" }),
            },
            // Emby and Audiobookshelf carry no subscription count of their own.
            ServiceEntry::Emby | ServiceEntry::Audiobookshelf => String::new(),
        }
    }
}

fn service_state_label(state: ServiceState) -> &'static str {
    match state {
        ServiceState::NotConfigured => "Not configured",
        ServiceState::Connecting => "Connecting",
        ServiceState::Ready => "Ready",
        ServiceState::NeedsAuthentication => "Needs authentication",
        ServiceState::Unavailable => "Unavailable",
    }
}

/// Whether a mounted Audiobookshelf form keeps its fields against a re-seed,
/// as [`emby_form_holds`] reads Emby's: a running validation, an armed
/// attempt, or a failure or success line it still reports.
fn audiobookshelf_form_holds(form: &AudiobookshelfSetupForm) -> bool {
    form.busy || form.generation.is_some() || !form.error.is_empty() || !form.success.is_empty()
}

/// Whether a mounted Emby form keeps its fields against a re-seed: a running
/// validation, an armed attempt, or a failure or success line it still
/// reports.
fn emby_form_holds(form: &EmbySetupForm) -> bool {
    form.busy || form.generation.is_some() || !form.error.is_empty() || !form.success.is_empty()
}

fn snapcast_form_holds(form: &SnapcastSetupForm) -> bool {
    form.busy || form.close_on_ready || !form.error.is_empty() || !form.success.is_empty()
}
