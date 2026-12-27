use mbv_emby::EmbyClient;
use std::sync::{Arc, Mutex, mpsc};

use crate::app::App;
use crate::app::state::playback::HomeContent;

impl App {
    pub fn emby_client(&self) -> Option<Arc<Mutex<EmbyClient>>> {
        self.emby_runtime.committed.clone()
    }

    /// Whether a Ready Emby client is installed. A Client reads this before
    /// the shared startup step to tell a client the attach brought (a cached
    /// client, which starts no Emby startup worker) from a launch that will
    /// start one (add-gui-library-panel design D11).
    #[must_use]
    pub fn has_emby_client(&self) -> bool {
        self.emby_runtime.committed.is_some()
    }

    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub fn emby_snapshot(&self) -> Option<EmbyClient> {
        self.emby_client()
            .map(|client| client.lock().unwrap().clone())
    }

    pub(in crate::app) fn apply_emby_completion(
        &mut self,
        completion: crate::app::dispatch::session::service_startup::Completion,
    ) -> Option<HomeContent> {
        self.transition_emby_failure(Some(completion.generation), completion.result, |kind| {
            mbv_config::clear_service_secret_result(kind)
        })
    }

    fn transition_emby_failure(
        &mut self,
        generation: Option<mbv_core::service_runtime::SetupGeneration>,
        result: Result<
            crate::app::dispatch::session::service_startup::Startup,
            mbv_emby::EmbyFailure,
        >,
        delete_secret: impl FnOnce(mbv_queue::ServiceKind) -> Result<(), mbv_config::ConfigError>,
    ) -> Option<HomeContent> {
        if generation.is_some_and(|generation| !self.emby_runtime.accepts(generation)) {
            tracing::debug!(name: "startup.emby.stale_startup_completion_ignored", target: "startup", "ignored stale Emby startup completion");
            return None;
        }
        match result {
            Ok(startup) => Some(self.apply_emby_startup(startup)),
            Err(error) => {
                self.reject_emby_startup(&error, delete_secret);
                None
            }
        }
    }

    /// The failure half of an Emby startup attempt's completion: classify
    /// the failure into the runtime state, clear the saved credential when
    /// Emby rejected it, and flash the result.
    fn reject_emby_startup(
        &mut self,
        error: &mbv_emby::EmbyFailure,
        delete_secret: impl FnOnce(mbv_queue::ServiceKind) -> Result<(), mbv_config::ConfigError>,
    ) {
        use crate::app::dispatch::notify::ToastSeverity;
        let state = crate::app::dispatch::session::service_startup::classify_failure(error);
        self.fail_emby_service(state);
        if state == mbv_core::service_runtime::ServiceState::NeedsAuthentication {
            self.emby_runtime.committed = None;
            self.ws_send_tx = None;
            let deletion = delete_secret(mbv_queue::ServiceKind::Emby);
            let message = match deletion {
                Ok(()) => {
                    format!("Emby rejected its saved credential: {error}; set up Emby again")
                }
                Err(delete_error) => format!(
                    "Emby rejected its saved credential: {error}; could not remove the saved secret ({delete_error}); set up Emby again"
                ),
            };
            self.flash(message, ToastSeverity::Warning);
        } else {
            self.flash(format!("Emby unavailable: {error}"), ToastSeverity::Warning);
        }
        tracing::warn!(name: "startup.emby.failed", target: "startup", state = ?state, error = %error, "Emby startup failed");
    }

    /// Drain the account-name worker of an attached launch: the name lands in
    /// the committed setup when the setup generation still accepts it and the
    /// setup holds no name yet. Returns whether the worker reported.
    pub(in crate::app) fn drain_emby_account_name(&mut self) -> bool {
        let Some(worker) = self.setup.emby_account_name_rx.take() else {
            return false;
        };
        let name = match worker.rx.try_recv() {
            Ok(name) => name,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.setup.emby_account_name_rx = Some(worker);
                return false;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        if let Some(name) = name.filter(|_| self.emby_runtime.accepts(worker.generation))
            && let Some(setup) = self.config.lock().unwrap().emby_setup.as_mut()
            && setup.username.is_empty()
        {
            setup.username = name;
        }
        true
    }

    /// The one Emby step after the credential is known good (design D1 of
    /// `unify-service-setup-lifecycle`): register the Service capability, open
    /// the websocket, mount the committed client, apply the bootstrap content,
    /// report Ready, warm the music groups, and load the saved subtitle
    /// preferences. The launch completion calls it with the client its
    /// credential check validated, and the first-setup, repair, and replacement
    /// paths call it with theirs, so the union runs once on each path and no
    /// part of it runs twice. The replacement used to open the websocket and
    /// mount the client with no capability registration and no reconnect.
    ///
    /// `start_network` is the no-network test seam: a commit test injects a
    /// completion without a websocket, and the capability POST and the subtitle
    /// preference load that need that connection follow the flag. The client
    /// mount, the bootstrap content, Ready, and the warm-up need nothing but
    /// the committed client.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn start_emby_after_ready(
        &mut self,
        client: EmbyClient,
        bootstrap: mbv_emby::EmbyBootstrap,
        start_network: bool,
    ) -> HomeContent {
        if start_network {
            let ws_url = client.ws_url();
            // Capability registration is an HTTP POST. Keep it behind
            // successful authentication, but never make Ready
            // application wait on the Emby agent timeout.
            let capability_client = client.clone();
            std::thread::spawn(move || capability_client.register_capabilities());
            let (ws_tx, ws_rx) = mpsc::channel();
            self.ws_send_tx = Some(mbv_ws::start(ws_url, ws_tx));
            self.ws_rx = ws_rx;
        }
        self.emby_runtime.committed = Some(Arc::new(Mutex::new(client)));
        let content = self.apply_emby_bootstrap(bootstrap);
        self.emby_runtime.state = mbv_core::service_runtime::ServiceState::Ready;
        // Warm the music group levels in the background (design D5 of
        // `fix-music-artist-resolution-batching`); never gates startup.
        self.spawn_music_group_warmup();
        if start_network {
            self.sync_subtitle_prefs_from_emby();
        }
        // An app launch without an Emby client at construction
        // can't resolve a saved `DirectSession` synchronously the way a
        // cached-client launch does -- it defers to async startup here.
        // Run once on the first-ever completion while still local, never on a
        // later reconfigure or after the user connected manually.
        let deferred = std::mem::take(&mut self.pending_emby_auto_reconnect);
        if (self.player_endpoint.is_none() || deferred)
            && !self.direct_remote_connected
            && self.active_route.is_none()
        {
            self.try_auto_reconnect();
        }
        content
    }

    /// Applies a successful Emby startup: the account name the validating call
    /// read, the one post-Ready step, and the launch's success message.
    fn apply_emby_startup(
        &mut self,
        startup: crate::app::dispatch::session::service_startup::Startup,
    ) -> HomeContent {
        use crate::app::dispatch::notify::ToastSeverity;
        // A setup saved without the account's name takes the name the
        // validating call read. The name stays in memory for this session:
        // nothing writes it back, so a later launch reads no name again.
        if let Some(setup) = self.config.lock().unwrap().emby_setup.as_mut()
            && setup.username.is_empty()
        {
            setup.username.clone_from(&startup.client.config.username);
        }
        let content = self.start_emby_after_ready(startup.client, startup.bootstrap, true);
        self.flash("Emby is ready".into(), ToastSeverity::Success);
        tracing::info!(name: "startup.emby.completed", target: "startup", "Emby startup completed");
        content
    }

    /// Central boundary for an authenticated Emby request made after startup.
    /// Only classified failures reach this path; ordinary empty results do not.
    pub(in crate::app) fn handle_emby_runtime_failure(&mut self, error: mbv_emby::EmbyFailure) {
        self.transition_emby_failure(None, Err(error), |kind| {
            mbv_config::clear_service_secret_result(kind)
        });
    }

    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn handle_emby_startup_worker_disconnect(
        &mut self,
        generation: mbv_core::service_runtime::SetupGeneration,
    ) {
        if !self.emby_runtime.accepts(generation) {
            return;
        }
        let config = self.config.lock().unwrap().clone();
        let state = crate::app::state::service_runtime::startup_disconnect_state(
            config.emby_setup.is_some(),
            mbv_config::load_service_secret(mbv_queue::ServiceKind::Emby).is_some(),
        );
        self.fail_emby_service(state);
        self.flash(
            crate::app::dispatch::session::service_startup::startup_status(self.emby_runtime.state)
                .into(),
            crate::app::dispatch::notify::ToastSeverity::Warning,
        );
    }

    pub(in crate::app) fn apply_emby_setup_completion(
        &mut self,
        completion: crate::app::dispatch::session::service_startup::SetupCompletion,
    ) -> Option<HomeContent> {
        self.apply_emby_setup_completion_inner(completion, true)
    }

    #[cfg(any(test, feature = "test"))]
    pub(in crate::app) fn apply_emby_setup_completion_without_network(
        &mut self,
        completion: crate::app::dispatch::session::service_startup::SetupCompletion,
    ) -> Option<HomeContent> {
        self.apply_emby_setup_completion_inner(completion, false)
    }

    fn apply_emby_setup_completion_inner(
        &mut self,
        completion: crate::app::dispatch::session::service_startup::SetupCompletion,
        start_network: bool,
    ) -> Option<HomeContent> {
        use crate::app::dispatch::notify::ToastSeverity;
        if !self.emby_runtime.accepts(completion.generation) {
            tracing::debug!(name: "startup.emby.stale_setup_completion_ignored", target: "startup", "ignored stale Emby setup completion");
            return None;
        }
        match completion.result {
            Ok(startup) => {
                // The form's Library layout pick is the one value the Save
                // writes beside the setup (change
                // `unify-service-setup-lifecycle`, design D9): a Save over the
                // committed server commits it here, and a Save over another
                // server hands it to the replacement, so the layout lands only
                // with a setup that landed.
                let levels = self
                    .setup
                    .emby_setup_form
                    .as_ref()
                    .map(|form| crate::forms::levels_for_layout(&form.fields[3]));
                let existing = self.config.lock().unwrap().emby_setup.clone();
                if existing.as_ref().is_some_and(|old| {
                    !crate::app::dispatch::session::service_startup::setup_identity_allows_commit(
                        Some(old),
                        &startup.setup,
                    )
                }) {
                    let generation = completion.generation;
                    let mut startup = startup;
                    startup.client.config.username.clear();
                    startup.client.config.password.clear();
                    startup.client.config.api_key.clear();
                    // A different server is a Service replacement, and the
                    // save the user pressed is the whole answer: the previous
                    // server's setup and everything it owned go, with no
                    // confirmation in between (spec `service-management`).
                    self.emby_runtime.state = completion.previous_state;
                    self.setup.emby_setup_form = None;
                    self.replace_emby_setup(generation, startup, start_network, levels);
                    return None;
                }
                let token = startup.client.token.clone();
                if let Err(error) =
                    mbv_config::persist_emby_setup_and_secret(&startup.setup, &token)
                {
                    self.emby_runtime.state = completion.previous_state;
                    let message = error.to_string();
                    if let Some(form) = self.setup.emby_setup_form.as_mut() {
                        form.end_attempt();
                        form.fields[2].clear();
                    }
                    self.flash(message, ToastSeverity::Warning);
                    return None;
                }
                let setup = startup.setup.clone();
                // The form's layout lands after the setup it belongs to and
                // before the post-Ready step rebuilds the library tabs, so a
                // Save that names another shape lists into it with no restart
                // (change `unify-service-setup-lifecycle`, design D9).
                if let Some(levels) = levels {
                    self.commit_emby_layout(levels);
                }
                // The commit reaches Ready through the same one post-Ready step
                // a launch does (design D1): it carries a validated client and
                // no library of its own, so nothing here repeats what the step
                // does.
                let content =
                    self.start_emby_after_ready(startup.client, startup.bootstrap, start_network);
                {
                    let mut config = self.config.lock().unwrap();
                    config.emby_setup = Some(setup);
                    config.server_url = config
                        .emby_setup
                        .as_ref()
                        .map(|setup| setup.server_url.clone())
                        .unwrap_or_default();
                    config.username.clear();
                    config.password.clear();
                    config.api_key.clear();
                };
                self.setup.emby_setup_form = None;
                // The Save landed (first setup or repair), so the window refills
                // the fields it typed into (design D4).
                self.setup.emby_saved_count += 1;
                self.flash("Emby is ready".into(), ToastSeverity::Success);
                Some(content)
            }
            Err(error) => {
                self.fail_emby_service(completion.previous_state);
                let message = error.to_string();
                if let Some(form) = self.setup.emby_setup_form.as_mut() {
                    form.end_attempt();
                    form.fields[2].clear();
                }
                self.flash(message, ToastSeverity::Warning);
                None
            }
        }
    }

    /// Compute Continue Watching content from an Emby bootstrap. Every path
    /// that brings Emby to Ready (launch startup, setup completion, replace)
    /// passes through here with the library tabs already rebuilt, so this is
    /// also where Home re-arms its Recently added fetch (spec
    /// `home-latest-sections`, "Recently added loads at launch independent of
    /// destinations": "when that Service becomes ready").
    pub(in crate::app) fn apply_emby_bootstrap(
        &mut self,
        bootstrap: mbv_emby::EmbyBootstrap,
    ) -> HomeContent {
        let continue_items = bootstrap.continue_items;
        self.rebuild_library_tabs_from_views(&bootstrap.views);
        for lib_idx in 0..self.libs.len() {
            self.start_album_index(lib_idx, false);
        }
        // The eligible libraries are now known, so Home re-arms its
        // Recently added fetch for the just-ready Service (spec
        // `home-latest-sections`, "Recently added loads at launch independent
        // of destinations": "when that Service becomes ready").
        let epoch = self.begin_home_recent_refresh(mbv_queue::ServiceKind::Emby);
        self.spawn_home_recently_added(mbv_queue::ServiceKind::Emby, epoch);

        HomeContent {
            continue_items,
            loading: false,
        }
    }
}
