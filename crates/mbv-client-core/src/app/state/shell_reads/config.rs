//! The configuration and Settings facts a Client reads.
//!
//! Every read here takes the configuration lock for the one answer it builds,
//! so a Client never holds it while it paints.

use crate::app::App;
use mbv_config::ReaderSettings;
use mbv_ui_model::settings::SettingsDestination;

/// The Snapcast facts the GUI Settings Services section reads
/// (`add-snapcast-service`): the Service state and the saved setup's host,
/// port, play-here flag, and Snapclient endpoint overrides. The upstream
/// `ServiceEntry` in `mbv-ui-model` is closed, so the section reads this
/// Snapcast-specific struct instead of a `ServiceEntry` row. `host` and
/// `port` are `None` while no setup is saved; the Snapclient fields are the
/// saved preferences, `None` when they default (the host, the streaming
/// port 1704, the Snapclient's built-in mixer, its default output device,
/// and its default latency). The player is always known: an unset record is
/// the Pulse player, the default the launched command line names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapcastServiceRead {
    pub state: mbv_core::service_runtime::ServiceState,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub play_here: bool,
    pub snapclient_host: Option<String>,
    pub snapclient_port: Option<u16>,
    pub snapclient_player: mbv_config::Player,
    pub snapclient_mixer: Option<mbv_config::Mixer>,
    pub snapclient_soundcard: Option<String>,
    pub snapclient_latency_ms: Option<u32>,
    /// Whether the saved setup connects over TLS (change `add-snapcast-wss`):
    /// the Snapclient's default stream port is then the setup port.
    pub tls: bool,
}

/// The committed facts a Service's always-visible setup form reads (the
/// Service page's visible fields, add-snapcast-service): the server URL its
/// fields revert to and whether a saved setup exists, which gates the Test
/// and Clear buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceSetupCommitted {
    pub server_url: String,
    pub configured: bool,
    /// The saved account's display name, as the settings page's username
    /// field shows it. Audiobookshelf has none: its credential is an API key.
    pub username: String,
    /// Whether a saved Service credential (the password's token or the API
    /// key) exists in the secret store: the page's secret field paints its mask
    /// over it, and an empty field keeps it (change
    /// `per-source-settings-pages`).
    pub credential_present: bool,
}

impl App {
    /// The committed Emby setup facts: the saved setup's server URL, else the
    /// legacy server URL the form seeds from, and whether a saved setup
    /// exists (the same guard the removal request applies).
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn emby_setup_committed(&self) -> ServiceSetupCommitted {
        let (server_url, username) = Self::emby_committed_fields(&self.config.lock().unwrap());
        ServiceSetupCommitted {
            server_url,
            configured: self.emby_runtime.state
                != mbv_core::service_runtime::ServiceState::NotConfigured,
            username,
            credential_present: mbv_config::service_secret_saved(mbv_queue::ServiceKind::Emby),
        }
    }

    /// The committed Emby server URL and username, else the legacy server URL
    /// and an empty username. The page's dirty rule compares against them.
    fn emby_committed_fields(config: &crate::app::config::Config) -> (String, String) {
        config.emby_setup.as_ref().map_or_else(
            || {
                (
                    config.server_url.trim_end_matches('/').to_string(),
                    String::new(),
                )
            },
            |setup| (setup.server_url.clone(), setup.username.clone()),
        )
    }

    /// The committed Audiobookshelf setup facts, as
    /// [`Self::emby_setup_committed`] is for Emby. An unconfigured
    /// Audiobookshelf carries an empty server URL.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn audiobookshelf_setup_committed(&self) -> ServiceSetupCommitted {
        let config = self.config.lock().unwrap();
        ServiceSetupCommitted {
            server_url: config
                .audiobookshelf_setup
                .as_ref()
                .map_or_else(String::new, |setup| setup.server_url.clone()),
            configured: self.audiobookshelf_runtime.state
                != mbv_core::service_runtime::ServiceState::NotConfigured,
            username: String::new(),
            credential_present: mbv_config::service_secret_saved(
                mbv_queue::ServiceKind::Audiobookshelf,
            ),
        }
    }
    /// The committed Subsonic setup facts, as
    /// [`Self::emby_setup_committed`] is for Emby. An unconfigured Subsonic
    /// carries empty fields.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn subsonic_setup_committed(&self) -> ServiceSetupCommitted {
        let config = self.config.lock().unwrap();
        let setup = config.subsonic_setup.as_ref();
        ServiceSetupCommitted {
            server_url: setup.map_or_else(String::new, |setup| setup.server_url.clone()),
            configured: self.subsonic_runtime.gate.state
                != mbv_core::service_runtime::ServiceState::NotConfigured,
            username: setup.map_or_else(String::new, |setup| setup.username.clone()),
            credential_present: mbv_config::service_secret_saved(mbv_queue::ServiceKind::Subsonic),
        }
    }

    /// The committed OPDS setup facts, as
    /// [`Self::subsonic_setup_committed`] is for Subsonic (change
    /// `add-opds-ebook-reader`, design D3). An unconfigured catalog carries
    /// empty fields, and its credential is the OPDS secret file rather than a
    /// Service secret, because the catalog names no playback Service kind.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn opds_setup_committed(&self) -> ServiceSetupCommitted {
        let config = self.config.lock().unwrap();
        let setup = config.opds_setup.as_ref();
        ServiceSetupCommitted {
            server_url: setup.map_or_else(String::new, |setup| setup.server_url.clone()),
            configured: self.opds_runtime.gate.state
                != mbv_core::service_runtime::ServiceState::NotConfigured,
            username: setup.map_or_else(String::new, |setup| setup.username.clone()),
            credential_present: mbv_config::opds_secret_path().is_file(),
        }
    }

    /// The Snapcast facts the GUI Settings Services section paints.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn snapcast_service_read(&self) -> SnapcastServiceRead {
        let setup = self.config.lock().unwrap().snapcast_setup.clone();
        SnapcastServiceRead {
            state: self.snapcast_runtime.gate.state,
            host: setup.as_ref().map(|setup| setup.host.clone()),
            port: setup.as_ref().map(|setup| setup.port),
            play_here: setup.as_ref().is_some_and(|setup| setup.play_here),
            snapclient_host: setup
                .as_ref()
                .and_then(|setup| setup.snapclient_host.clone()),
            snapclient_port: setup.as_ref().and_then(|setup| setup.snapclient_port),
            snapclient_player: setup
                .as_ref()
                .map_or(mbv_config::Player::Pulse, |setup| setup.snapclient_player),
            snapclient_mixer: setup.as_ref().and_then(|setup| setup.snapclient_mixer),
            snapclient_soundcard: setup
                .as_ref()
                .and_then(|setup| setup.snapclient_soundcard.clone()),
            snapclient_latency_ms: setup.as_ref().and_then(|setup| setup.snapclient_latency_ms),
            tls: setup.as_ref().is_some_and(|setup| setup.tls.is_some()),
        }
    }

    /// The committed Snapcast setup as the setup form's eleven fields (change
    /// `add-snapcast-wss`, change `unify-service-setup-lifecycle` design D10):
    /// the host with its `wss://` prefix for a TLS setup, the port, the
    /// certificate paths, and the local Snapclient's own values; all empty
    /// while no setup is saved. A form that differs from these holds an
    /// unsaved edit.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn snapcast_committed_setup_fields(&self) -> [String; 11] {
        crate::app::dispatch::session::snapcast_setup_input::setup_form_fields(
            self.config.lock().unwrap().snapcast_setup.as_ref(),
        )
    }

    /// The Settings screen's destination: which pane it shows.
    #[must_use]
    pub fn settings_destination(&self) -> SettingsDestination {
        self.settings_destination
    }

    /// The configured feed subscriptions.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn configured_feeds(&self) -> Vec<mbv_config::FeedSubscription> {
        self.config.lock().unwrap().feeds.clone()
    }

    /// How many feed subscriptions are configured.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn configured_feed_count(&self) -> usize {
        self.config.lock().unwrap().feeds.len()
    }

    /// The configured feed subscription at `index`.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn configured_feed_at(&self, index: usize) -> Option<mbv_config::FeedSubscription> {
        self.config.lock().unwrap().feeds.get(index).cloned()
    }

    /// The configured feed subscription's URL at `index`.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn configured_feed_url_at(&self, index: usize) -> Option<String> {
        self.config
            .lock()
            .unwrap()
            .feeds
            .get(index)
            .map(|subscription| subscription.url.clone())
    }

    /// Whether a feed-manage surface is open.
    #[must_use]
    pub fn feeds_manage_open(&self) -> bool {
        self.feeds_manage.is_some()
    }

    /// The in-flight add-feed marker the feed-manage surface paints.
    #[must_use]
    pub fn feeds_manage_pending_add(&self) -> Option<u64> {
        self.feeds_manage.as_ref().and_then(|p| p.pending_add)
    }

    /// The keybinding set the configuration names, as a Client captures it at
    /// construction: later config saves never rewrite a running session's
    /// bindings.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn configured_keybinds(&self) -> mbv_keybinds::Keybinds {
        self.config.lock().unwrap().keybinds.clone()
    }

    /// The configured Emby username, as the status row shows it, or an empty
    /// string when none is configured.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn configured_username(&self) -> String {
        self.config.lock().unwrap().username.clone()
    }

    /// Whether this launch is configured to stay alive after its last Client
    /// quits.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn stay_alive_configured(&self) -> bool {
        self.config.lock().unwrap().stay_alive
    }

    /// Whether the terminal mouse capture preference is on.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn mouse_support_configured(&self) -> bool {
        self.config.lock().unwrap().mouse_support
    }

    /// How long a quit waits for the Owner to answer before the process
    /// exits anyway.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn quit_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.config.lock().unwrap().quit_timeout_secs)
    }

    /// The `[reader]` display preferences, clamped to the range the reader
    /// paints within.
    ///
    /// The reader reads these on every tick, so this takes the lock for the one
    /// table instead of cloning the whole configuration ([`App::config_snapshot`]).
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn reader_settings(&self) -> ReaderSettings {
        self.config.lock().unwrap().reader.clamped()
    }

    /// A copy of the configuration this App was built with.
    ///
    /// The lock is held only for the clone, so a Client never holds it while
    /// it builds a surface. Every write goes through the core, which keeps the
    /// config consistent with the persisted sections it saves.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn config_snapshot(&self) -> crate::app::config::Config {
        self.config.lock().unwrap().clone()
    }
}
