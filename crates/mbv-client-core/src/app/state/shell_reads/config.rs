//! The configuration and Settings facts a Client reads.
//!
//! Every read here takes the configuration lock for the one answer it builds,
//! so a Client never holds it while it paints.

use crate::app::App;
use crate::app::dispatch::session::snapcast_service::{
    SnapclientHostDraft, SnapclientLatencyDraft, SnapclientMixerDraft, SnapclientPortDraft,
    SnapclientSoundcardDraft,
};
use crate::forms::FormRefusal;
use mbv_ui_model::settings::SettingsDestination;

/// The fields a mounted setup form carries, as the Settings screen and its
/// tests read them: the form's own values, its busy bit, the progress text of
/// the attempt that runs, and the required check's refusal. The field count is
/// the form's own (three for Emby, two for Audiobookshelf, three for
/// Subsonic), so the type keeps each Service's shape rather than a length any
/// caller could index past. No result crosses it: a Save's or Test's outcome
/// is a toast (change `unify-service-setup-lifecycle`, design D5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupFormDraft {
    Emby {
        fields: [String; 3],
        busy: bool,
        /// The progress text of the attempt that runs, `None` for none.
        running: Option<String>,
        /// The required check's refusal, naming the field it paints under
        /// (design D11).
        refusal: Option<FormRefusal>,
    },
    Audiobookshelf {
        fields: [String; 2],
        busy: bool,
        /// The progress text of the attempt that runs, `None` for none.
        running: Option<String>,
        /// The required check's refusal, naming the field it paints under
        /// (design D11).
        refusal: Option<FormRefusal>,
    },
    Subsonic {
        fields: [String; 3],
        busy: bool,
        /// The progress text of the attempt that runs, `None` for none.
        running: Option<String>,
        /// The required check's refusal, naming the field it paints under
        /// (design D11).
        refusal: Option<FormRefusal>,
    },
}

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

/// The mounted Snapcast setup form's draft, as the Settings screen reads it:
/// field 0 is the host (a `wss://` prefix selects TLS), field 1 the port
/// (empty means 1780, or 1788 with TLS), and fields 2–4 the CA file, the
/// client certificate, and the client key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapcastSetupDraft {
    pub fields: [String; 5],
    pub busy: bool,
    /// The progress text of the attempt that runs, `None` for none.
    pub running: Option<String>,
    /// The required or format check's refusal, naming the field it paints
    /// under (design D11).
    pub refusal: Option<FormRefusal>,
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
    /// key) exists in the secret store: the page's secret field shows that a
    /// credential is saved, and an empty field keeps it (change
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
        let (server_url, username) =
            crate::app::dispatch::session::services_forms::emby_committed_fields(
                &self.config.lock().unwrap(),
            );
        ServiceSetupCommitted {
            server_url,
            configured: self.emby_runtime.state
                != mbv_core::service_runtime::ServiceState::NotConfigured,
            username,
            credential_present: mbv_config::service_secret_saved(mbv_queue::ServiceKind::Emby),
        }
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
    /// How many times this run saved Emby's setup or confirmed its removal
    /// (change `unify-service-setup-lifecycle`, design D4). The window has no
    /// page load, so it refills the setup fields when this rises; a Test, a
    /// failed Save, and a cancelled confirmation leave it where it was.
    #[must_use]
    pub fn emby_setup_saved_count(&self) -> u64 {
        self.setup.emby_saved_count
    }

    /// Audiobookshelf's count, as [`Self::emby_setup_saved_count`] is Emby's.
    #[must_use]
    pub fn audiobookshelf_setup_saved_count(&self) -> u64 {
        self.setup.audiobookshelf_saved_count
    }

    /// Subsonic's count, as [`Self::emby_setup_saved_count`] is Emby's.
    #[must_use]
    pub fn subsonic_setup_saved_count(&self) -> u64 {
        self.setup.subsonic_saved_count
    }

    /// Snapcast's count, as [`Self::emby_setup_saved_count`] is Emby's. A
    /// Play here or other Snapclient preference save leaves it where it was.
    #[must_use]
    pub fn snapcast_setup_saved_count(&self) -> u64 {
        self.setup.snapcast_saved_count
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
        let mut read = SnapcastServiceRead {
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
        };
        // A typed-but-not-yet-durable preference paints at once
        // (add-snapcast-service): the toggle and the fields answer the
        // keystroke, the save and the Owner signal wait for the typing to
        // settle. Once the save lands the record carries the same values, so
        // the overlay dropping is invisible.
        if let Some(pending) = &self.pending_snapcast_preference {
            if let Some(play_here) = pending.play_here {
                read.play_here = play_here;
            }
            match &pending.snapclient_host {
                Some(SnapclientHostDraft::Clear) => read.snapclient_host = None,
                Some(SnapclientHostDraft::Host(host)) => read.snapclient_host = Some(host.clone()),
                None => {}
            }
            match pending.snapclient_port {
                Some(SnapclientPortDraft::Clear) => read.snapclient_port = None,
                Some(SnapclientPortDraft::Port(port)) => read.snapclient_port = Some(port),
                None => {}
            }
            if let Some(player) = pending.snapclient_player {
                read.snapclient_player = player;
            }
            match pending.snapclient_mixer {
                Some(SnapclientMixerDraft::Clear) => read.snapclient_mixer = None,
                Some(SnapclientMixerDraft::Mixer(mixer)) => read.snapclient_mixer = Some(mixer),
                None => {}
            }
            match &pending.snapclient_soundcard {
                Some(SnapclientSoundcardDraft::Clear) => read.snapclient_soundcard = None,
                Some(SnapclientSoundcardDraft::Soundcard(soundcard)) => {
                    read.snapclient_soundcard = Some(soundcard.clone());
                }
                None => {}
            }
            match pending.snapclient_latency_ms {
                Some(SnapclientLatencyDraft::Clear) => read.snapclient_latency_ms = None,
                Some(SnapclientLatencyDraft::Millis(latency_ms)) => {
                    read.snapclient_latency_ms = Some(latency_ms);
                }
                None => {}
            }
        }
        read
    }

    /// Whether the audio-output worker includes `snapclient` streams in its
    /// placement writes (design D3 of `local-audio-output`): the Snapcast
    /// Service is enabled and its play-here setting is on.
    ///
    /// This reads the committed facts only. [`Self::snapcast_service_read`]
    /// paints the pending Settings value, so a half-typed toggle would move a
    /// live stream; the worker follows the saved facts instead. The enabled
    /// flag is one of those facts: a disabled Service keeps its saved setup,
    /// and a `snapclient` this machine runs for another purpose stays its own.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn snapcast_client_match(&self) -> bool {
        let config = self.config.lock().unwrap();
        config.service_enabled(mbv_config::Service::Snapcast)
            && config
                .snapcast_setup
                .as_ref()
                .is_some_and(|setup| setup.play_here)
    }

    /// The Snapcast setup form's draft, while Settings shows one.
    #[must_use]
    pub fn snapcast_setup_draft(&self) -> Option<SnapcastSetupDraft> {
        self.setup
            .snapcast_setup_form
            .as_ref()
            .map(|form| SnapcastSetupDraft {
                fields: form.fields.clone(),
                busy: form.busy,
                running: form.running.clone(),
                refusal: form.refusal.clone(),
            })
    }

    /// The committed Snapcast setup as the setup form's five fields (change
    /// `add-snapcast-wss`): the host with its `wss://` prefix for a TLS setup,
    /// the port, and the certificate paths; all empty while no setup is saved.
    /// A form that differs from these holds an unsaved edit.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    #[must_use]
    pub fn snapcast_committed_setup_fields(&self) -> [String; 5] {
        crate::app::dispatch::session::snapcast_setup_input::setup_form_fields(
            self.config.lock().unwrap().snapcast_setup.as_ref(),
        )
    }

    /// The mounted Snapcast setup form, while Settings shows it.
    #[must_use]
    pub fn snapcast_setup_form_present(&self) -> bool {
        self.setup.snapcast_setup_form.is_some()
    }

    /// The Emby setup form's draft, while Settings shows one.
    #[must_use]
    pub fn emby_setup_draft(&self) -> Option<SetupFormDraft> {
        self.setup
            .emby_setup_form
            .as_ref()
            .map(|form| SetupFormDraft::Emby {
                fields: form.fields.clone(),
                busy: form.busy,
                running: form.running.clone(),
                refusal: form.refusal.clone(),
            })
    }

    /// The Audiobookshelf setup form's draft, while Settings shows one.
    #[must_use]
    pub fn audiobookshelf_setup_draft(&self) -> Option<SetupFormDraft> {
        self.setup
            .audiobookshelf_setup_form
            .as_ref()
            .map(|form| SetupFormDraft::Audiobookshelf {
                fields: form.fields.clone(),
                busy: form.busy,
                running: form.running.clone(),
                refusal: form.refusal.clone(),
            })
    }

    /// The Subsonic setup form's draft, while Settings shows one.
    #[must_use]
    pub fn subsonic_setup_draft(&self) -> Option<SetupFormDraft> {
        self.setup
            .subsonic_setup_form
            .as_ref()
            .map(|form| SetupFormDraft::Subsonic {
                fields: form.fields.clone(),
                busy: form.busy,
                running: form.running.clone(),
                refusal: form.refusal.clone(),
            })
    }

    /// The Settings screen's destination: which pane it shows.
    #[must_use]
    pub fn settings_destination(&self) -> SettingsDestination {
        self.settings_destination
    }

    /// The mounted Emby setup form, while Settings shows it.
    #[must_use]
    pub fn emby_setup_form_present(&self) -> bool {
        self.setup.emby_setup_form.is_some()
    }

    /// The mounted Audiobookshelf setup form, while Settings shows it.
    #[must_use]
    pub fn audiobookshelf_setup_form_present(&self) -> bool {
        self.setup.audiobookshelf_setup_form.is_some()
    }

    /// The mounted Subsonic setup form, while Settings shows it.
    #[must_use]
    pub fn subsonic_setup_form_present(&self) -> bool {
        self.setup.subsonic_setup_form.is_some()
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
