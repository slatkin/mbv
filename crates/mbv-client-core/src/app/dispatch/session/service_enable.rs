//! The enabled flag's runtime half (change `per-source-settings-pages`, design
//! D3/D4): persist a Service's flag first, then start or stop its worker. The
//! startup step gates on the same flag (`client_startup`), so a disabled
//! Service holds no worker at either moment and keeps its saved setup,
//! credential, and subscriptions.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::state::service_setup::{CompletionGuard, ServiceSetupEvent};
use mbv_config::Service;
use mbv_core::service_runtime::ServiceState;
use mbv_queue::ServiceKind;

impl App {
    /// Whether `service` is enabled in the `[services]` flags.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    #[must_use]
    pub fn service_enabled(&self, service: Service) -> bool {
        self.config.lock().unwrap().service_enabled(service)
    }

    /// Turn `service` on or off (spec `service-enablement`, "A flag is
    /// written": the value SHALL be persisted before the runtime state
    /// changes). The durable write runs first, then the worker starts or
    /// stops. Writing the value the flag already holds saves and starts
    /// nothing. A failed save restores the flag's previous value and leaves
    /// the runtime untouched, so memory never contradicts the disk.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn set_service_enabled(&mut self, service: Service, enabled: bool) {
        // A write of the value the flag already holds changes nothing: the
        // runtime already matches the flag, so there is nothing to save, start,
        // or stop (PR 1095 review).
        let previous = self.service_enabled(service);
        if previous == enabled {
            return;
        }
        let snapshot = {
            let mut config = self.config.lock().unwrap();
            config.set_service_enabled(service, enabled);
            config.clone()
        };
        if let Err(error) = mbv_config::save_config_settings(&snapshot) {
            // Restore the value the flag held before the write, not its
            // negation: a same-value call would otherwise flip the flag it
            // never meant to change.
            self.config
                .lock()
                .unwrap()
                .set_service_enabled(service, previous);
            self.flash(
                format!(
                    "Could not save the {} enabled flag: {error}",
                    service_name(service)
                ),
                ToastSeverity::Error,
            );
            return;
        }
        if enabled {
            self.start_service_worker(service);
        } else {
            self.stop_service_worker(service);
        }
        // The local Snapclient is owner-side (design D9), so the flag reaches
        // it the way a setup save does: the Owner rereads its committed config
        // on the same signal, and no ctrl protocol change is needed.
        if service == Service::Snapcast {
            self.signal_snapclient_reread();
        }
        // The Owner holds the Filesystem share listeners and the tokens of the
        // shares they serve (change `add-filesystem-service`, design D3 and
        // D7), so the flag reaches it the same way: it rereads its committed
        // folders and flag and closes what the new list drops.
        if service == Service::Filesystem {
            self.signal_filesystem_owner(snapshot.filesystem.revision);
        }
    }

    /// Start `service`'s worker from its saved setup, as the startup step
    /// does. A Service with no saved setup starts nothing and reports the
    /// state the startup gate seeds.
    pub(in crate::app) fn start_service_worker(&mut self, service: Service) {
        let config = self.config.lock().unwrap().clone();
        match service {
            Service::Emby => {
                if let Some(generation) = self.emby_runtime.begin_startup(
                    config.emby_setup.is_some(),
                    mbv_config::load_service_secret(ServiceKind::Emby).is_some(),
                ) {
                    let (in_flight, guard) = CompletionGuard::issue(
                        self.inbox.sender(),
                        generation,
                        ServiceSetupEvent::EmbyStartup,
                    );
                    self.setup.emby_startup_rx = Some(in_flight);
                    crate::app::dispatch::session::service_startup::start(
                        config, generation, guard,
                    );
                }
            }
            Service::Audiobookshelf => {
                if let Some(generation) = self.audiobookshelf_runtime.begin_startup(
                    config.audiobookshelf_setup.is_some(),
                    mbv_config::load_service_secret(ServiceKind::Audiobookshelf).is_some(),
                ) {
                    let (in_flight, guard) = CompletionGuard::issue(
                        self.inbox.sender(),
                        generation,
                        ServiceSetupEvent::AudiobookshelfStartup,
                    );
                    self.setup.audiobookshelf_startup_rx = Some(in_flight);
                    crate::app::dispatch::session::service_startup::start_audiobookshelf(
                        config, generation, guard,
                    );
                }
            }
            Service::Snapcast => {
                if config.snapcast_setup.is_none() {
                    self.snapcast_runtime.gate.state = ServiceState::NotConfigured;
                    return;
                }
                // A worker that already runs decides the state through its own
                // events. Raising the generation here would discard them and
                // start nothing — `start_configured_snapcast_worker` returns at
                // a held sender — so the Service would stay Connecting for
                // good. The enable is a no-op then.
                if self.snapcast_runtime.sender.is_some() {
                    return;
                }
                // Raising the setup generation discards what a setup attempt
                // or an earlier worker left in flight, as a replacement does.
                self.snapcast_runtime.begin_setup();
                self.start_configured_snapcast_worker();
            }
            Service::Feeds => {
                self.start_feed_fetch();
                // The idle feed is Feeds content the startup step builds, so
                // enabling the Service at runtime builds the one a startup with
                // the flag on would have built. `init_idle_feed` keeps an idle
                // feed it already holds, so this never discards loaded items.
                self.init_idle_feed();
            }
            Service::Subsonic => {
                if let Some(generation) = self.subsonic_runtime.gate.begin_startup(
                    config.subsonic_setup.is_some(),
                    mbv_config::load_service_secret(ServiceKind::Subsonic).is_some(),
                ) {
                    let (in_flight, guard) = CompletionGuard::issue(
                        self.inbox.sender(),
                        generation,
                        ServiceSetupEvent::SubsonicStartup,
                    );
                    self.setup.subsonic_startup_rx = Some(in_flight);
                    crate::app::dispatch::session::service_startup::start_subsonic_startup(
                        config, generation, guard,
                    );
                }
            }
            Service::Opds => {
                if let Some(generation) = self.opds_runtime.gate.begin_startup(
                    config.opds_setup.is_some(),
                    mbv_config::load_opds_secret().is_some(),
                ) {
                    let (in_flight, guard) = CompletionGuard::issue(
                        self.inbox.sender(),
                        generation,
                        ServiceSetupEvent::OpdsStartup,
                    );
                    self.setup.opds_startup_rx = Some(in_flight);
                    crate::app::dispatch::session::service_startup::start_opds_startup(
                        config, generation, guard,
                    );
                }
            }
            // Filesystem has no server and no credential: enabling it reads its
            // folders again, under a generation that discards the read the
            // toggle turned off (change `add-filesystem-service`, design D3).
            Service::Filesystem => self.start_filesystem_folder_read(),
        }
    }

    /// Stop `service`'s worker, as removal does but keeping every saved setup,
    /// credential, and subscription (design D3). The generation bump discards
    /// a setup completion still in flight, so a validation that returns after
    /// the toggle changes nothing.
    pub(in crate::app) fn stop_service_worker(&mut self, service: Service) {
        match service {
            Service::Emby => {
                // The client and its websocket are the connection: dropping
                // both closes it.
                self.shutdown_emby_socket();
                self.emby_runtime.remove_setup();
                self.emby_runtime.state = ServiceState::Disabled;
            }
            Service::Audiobookshelf => {
                self.stop_audiobookshelf_socket();
                self.audiobookshelf_runtime.remove_setup();
                self.audiobookshelf_runtime.state = ServiceState::Disabled;
            }
            Service::Snapcast => {
                self.snapcast_runtime.begin_setup();
                self.snapcast_runtime.stop_worker();
                self.snapcast_runtime.gate.state = ServiceState::Disabled;
            }
            Service::Feeds => {
                self.stop_feed_fetches();
                // A disabled Service loads no content, so its idle feed goes
                // with the fetches. Enabling builds a fresh one.
                self.idle_feed = None;
            }
            Service::Subsonic => {
                self.subsonic_runtime.remove_setup();
                self.subsonic_runtime.gate.state = ServiceState::Disabled;
            }
            Service::Opds => {
                self.opds_runtime.remove_setup();
                self.opds_runtime.gate.state = ServiceState::Disabled;
            }
            // Filesystem holds no worker and no credential: stopping it refuses
            // the folder read in flight and reports Disabled, keeping the
            // folder list (change `add-filesystem-service`, design D3).
            // The stopped runtime keeps the folder list, so enabling reads the
            // same folders again. The listings and a selected Filesystem tab
            // go with the Service (PR 1174 review).
            Service::Filesystem => {
                self.filesystem_runtime.stop();
                self.clear_filesystem_listings();
                self.normalize_stale_browse_destination();
            }
        }
    }

    /// Drop the Feeds Service's fetches: a new generation strands the results
    /// of fetches already running (the drain ignores their tag), and the
    /// counters go back to idle so the tab stops reporting a refresh.
    fn stop_feed_fetches(&mut self) {
        self.feed_tab.fetch_generation += 1;
        self.feed_tab.loading = false;
        self.feed_tab.pending_results = 0;
    }

    /// Signal the local Owner to reread its committed Snapcast setup and flags,
    /// carrying the committed record's own revision so the reread is accepted.
    /// No record means the Owner has nothing to stop.
    fn signal_snapclient_reread(&mut self) {
        let revision = mbv_config::committed_snapcast_setup()
            .ok()
            .flatten()
            .map(|setup| setup.revision);
        if let Some(revision) = revision {
            self.signal_snapclient_setup(revision);
        }
    }
}

/// The Service's name in a message the user reads.
pub(in crate::app) const fn service_name(service: Service) -> &'static str {
    match service {
        Service::Emby => "Emby",
        Service::Audiobookshelf => "Audiobookshelf",
        Service::Subsonic => "Subsonic",
        Service::Filesystem => "Filesystem",
        Service::Opds => "OPDS",
        Service::Feeds => "Feeds",
        Service::Snapcast => "Snapcast",
    }
}
