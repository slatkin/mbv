//! The Service startup step every Client runs once after its attach
//! (add-gui-library-panel design D11): the two Remote Service startup workers,
//! the startup feed fetch, and capability registration. The GUI Client calls
//! it in place of the deleted minimal Emby client fill; the TUI Client calls
//! it from `Model::spawn_startup_services` at the same point it always did.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup;
use crate::app::state::playback::HomeContent;
use crate::app::state::service_setup::{CompletionGuard, ServiceSetupEvent};
use mbv_config::Service;
use mbv_ui_model::feed::IdleFeed;
use std::time::Instant;

impl App {
    /// Start the configured Remote Service workers, kick off the startup feed
    /// fetch, and register client capabilities (design D11). Both Clients run
    /// this once after the attach. The selected Player owner and UI never wait
    /// for Emby setup, authentication, or connectivity.
    ///
    /// # Panics
    ///
    /// Panics if the installed Emby client's mutex is poisoned.
    pub fn start_client_services(&mut self) {
        self.start_enabled_service_workers();

        if let Some(client) = self.emby_client() {
            client.lock().unwrap().register_capabilities();
        }

        // Create the idle-feed channel pair and start its first fetch when the
        // Feeds Service is enabled and an RSS URL is configured (row 6.1): the
        // feed is Client-neutral data the drains read, so the shared step
        // initializes it for both Clients.
        self.init_idle_feed();
    }

    /// Start the workers of the enabled Services only (change
    /// `per-source-settings-pages`, design D3): each one starts when its
    /// `[services]` flag is on and its saved setup is present. A disabled
    /// Service is seeded `Disabled` and starts nothing — no Emby,
    /// Audiobookshelf, or Subsonic connection attempt, no Snapcast worker, and
    /// no feed fetch — whatever its stored setup says.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn start_enabled_service_workers(&mut self) {
        let config = self.config.lock().unwrap().clone();
        if config.service_enabled(Service::Emby) {
            if let Some(request) = self.setup.emby_startup_request.take() {
                let (in_flight, guard) = CompletionGuard::issue(
                    self.inbox.sender(),
                    request.generation,
                    ServiceSetupEvent::EmbyStartup,
                );
                self.setup.emby_startup_rx = Some(in_flight);
                service_startup::start(request.config, request.generation, guard);
            } else if self.emby_runtime.committed.is_some()
                && config
                    .emby_setup
                    .as_ref()
                    .is_some_and(|setup| setup.username.is_empty())
            {
                // An attached launch built its Emby client from the saved
                // credential and ran no startup worker, so the account name
                // the settings page shows is read here.
                let (in_flight, guard) = CompletionGuard::issue(
                    self.inbox.sender(),
                    self.emby_runtime.generation(),
                    ServiceSetupEvent::EmbyAccountName,
                );
                self.setup.emby_account_name_rx = Some(in_flight);
                service_startup::start_account_name(config.clone(), guard);
            }
        } else {
            self.setup.emby_startup_request = None;
            self.stop_service_worker(Service::Emby);
        }
        if config.service_enabled(Service::Audiobookshelf) {
            if let Some(request) = self.setup.audiobookshelf_startup_request.take() {
                let (in_flight, guard) = CompletionGuard::issue(
                    self.inbox.sender(),
                    request.generation,
                    ServiceSetupEvent::AudiobookshelfStartup,
                );
                self.setup.audiobookshelf_startup_rx = Some(in_flight);
                service_startup::start_audiobookshelf(request.config, request.generation, guard);
            }
        } else {
            self.setup.audiobookshelf_startup_request = None;
            self.stop_service_worker(Service::Audiobookshelf);
        }
        // Subsonic starts after the first frame too, with `ping` and then the
        // Music folder list (change `add-subsonic-service`, task 8.2). A
        // disabled Service starts nothing and reports Disabled with its setup
        // and credential kept (task 8.4).
        if config.service_enabled(Service::Subsonic) {
            if let Some(request) = self.setup.subsonic_startup_request.take() {
                let (in_flight, guard) = CompletionGuard::issue(
                    self.inbox.sender(),
                    request.generation,
                    ServiceSetupEvent::SubsonicStartup,
                );
                self.setup.subsonic_startup_rx = Some(in_flight);
                service_startup::start_subsonic_startup(request.config, request.generation, guard);
            }
        } else {
            self.setup.subsonic_startup_request = None;
            self.stop_service_worker(Service::Subsonic);
        }
        // OPDS starts after the first frame too, with one root-feed fetch
        // (change `add-opds-ebook-reader`, task 5.1). Its state never gates
        // another Service's startup: the window opens whatever it answers. A
        // disabled Service starts nothing and reports Disabled with its setup
        // and credential kept.
        if config.service_enabled(Service::Opds) {
            if let Some(request) = self.setup.opds_startup_request.take() {
                let (in_flight, guard) = CompletionGuard::issue(
                    self.inbox.sender(),
                    request.generation,
                    ServiceSetupEvent::OpdsStartup,
                );
                self.setup.opds_startup_rx = Some(in_flight);
                service_startup::start_opds_startup(request.config, request.generation, guard);
            }
        } else {
            self.setup.opds_startup_request = None;
            self.stop_service_worker(Service::Opds);
        }

        // Auto-fetch configured feeds asynchronously so the Feeds tab and the
        // Home "Feeds" pill are populated shortly after startup instead of
        // staying empty until the user presses the manual refresh key.
        if config.service_enabled(Service::Feeds) {
            self.start_feed_fetch();
        } else {
            self.stop_service_worker(Service::Feeds);
        }

        // A saved Snapcast setup starts its worker here, as the other
        // Services start theirs: the runtime began Connecting at
        // construction, and the worker's own `Ready` or `Lost` moves it
        // from there (add-snapcast-service design D3).
        if config.service_enabled(Service::Snapcast) {
            self.start_configured_snapcast_worker();
        } else {
            self.stop_service_worker(Service::Snapcast);
        }

        // Filesystem starts after the first frame too, with one `metadata`
        // read for each added folder (change `add-filesystem-service`, task
        // 7.1). A disabled Service reads no folder, reports Disabled, and
        // keeps its folder list (task 7.2).
        if config.service_enabled(Service::Filesystem) {
            self.start_filesystem_folder_read();
        } else {
            self.stop_service_worker(Service::Filesystem);
        }
    }

    /// Create the idle-feed channel pair and start its first fetch, when the
    /// Feeds Service is enabled and an RSS URL is configured. It keeps an idle
    /// feed it already holds, so the startup step and a runtime enable can both
    /// call it without discarding loaded items.
    ///
    /// A disabled Feeds Service loads no content (spec `service-enablement`),
    /// so it gets no idle feed: the toggle drops the one it had
    /// (`stop_service_worker`) and calls this again when it is enabled.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn init_idle_feed(&mut self) {
        if self.idle_feed.is_some() || !self.service_enabled(Service::Feeds) {
            return;
        }
        if self.config.lock().unwrap().idle_feed_rss_url.is_empty() {
            return;
        }
        let (items_tx, items_rx) = std::sync::mpsc::channel();
        self.idle_feed = Some(IdleFeed {
            items: Vec::new(),
            current_index: 0,
            last_rotation: Instant::now(),
            last_fetch: Instant::now(),
            items_tx,
            items_rx,
        });
        self.spawn_idle_feed_fetch();
    }

    /// The `App` half of the launch Home load (design D11): fetch Home, and on
    /// success re-arm the Emby `Recently added` fetch, or on failure flash the
    /// "Couldn't load home" toast. The Client
    /// that presents Home keeps its own half — the loading flag and the
    /// content assignment. A launch with a cached Emby client brings the
    /// Service to Ready at construction, so the bootstrap completion's seam
    /// never runs on that path; this is that launch's one Home load, with the
    /// eligible libraries already known, so it arms the fetch here (spec
    /// `home-latest-sections`, "Recently added loads at launch independent of
    /// destinations": "when that Service becomes ready").
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn load_home_at_startup(&mut self) -> Option<HomeContent> {
        // A disabled Emby loads no content (spec `service-enablement`), so the
        // launch load answers nothing rather than reporting a failure it never
        // attempted.
        if !self.service_enabled(Service::Emby) {
            return None;
        }
        match self.fetch_home() {
            Ok(content) => {
                // The App stores the snapshot (row 6.1): the presenting
                // Client's shell assignment and a GUI Home projection read
                // the same facts.
                self.home_content = content.clone();
                let epoch = self.begin_home_recent_refresh(mbv_queue::ServiceKind::Emby);
                self.spawn_home_recently_added(mbv_queue::ServiceKind::Emby, epoch);
                Some(content)
            }
            Err(error) => {
                self.flash(
                    format!("Couldn't load home: {error}"),
                    ToastSeverity::Warning,
                );
                None
            }
        }
    }

    /// Start the playback-target discovery a ready Emby client feeds
    /// (design D11): the `/Sessions` fetch behind the session list and the
    /// cast receiver browse. The full Emby startup starts neither, so the GUI
    /// Client runs this for a client the attach brought and for a startup its
    /// drain reports.
    pub fn start_playback_target_discovery(&mut self) {
        self.pending_playback_target_refresh = false;
        self.spawn_sessions_load();
        self.spawn_cast_discovery();
    }

    /// Request the playback-target discovery for the next step, or start it
    /// now when an Emby client already exists. The GUI Client's own open
    /// gestures (the header chooser, the Settings Sessions section) use it
    /// rather than the start above: they run at attach time too, and a start
    /// with no Emby client yet would leave neither half running. The step
    /// retries the request until a client exists, so the charge always lands
    /// once, never stacked (the two spawns hold their in-flight guards).
    pub fn request_playback_target_refresh(&mut self) {
        self.pending_playback_target_refresh = true;
        self.start_pending_playback_target_refresh();
    }

    /// Whether a playback-target refresh waits for a step that has an Emby
    /// client.
    #[must_use]
    pub fn playback_target_refresh_pending(&self) -> bool {
        self.pending_playback_target_refresh
    }

    /// Start a requested discovery now that an Emby client exists, and clear
    /// the request. Called each step; a request with no client stays pending.
    pub(in crate::app) fn start_pending_playback_target_refresh(&mut self) {
        if !self.pending_playback_target_refresh || self.emby_snapshot().is_none() {
            return;
        }
        self.start_playback_target_discovery();
    }
}
