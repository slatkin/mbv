//! The Service pages' content (`add-gui-settings-screen` design D9): the
//! setup form's facts each connection page paints, the Service action intents
//! the Clear and Test buttons run, and the Snapcast page's card facts. No
//! field carries a password, an API key, or any other Service credential.

use mbv_client_core::forms::FormRefusal;

use crate::gui_core::GuiSetupAttempt;

/// One Service entry a page names (design D9): the `SERVICE_ENTRIES` rows the
/// Service pages and the Sources overview paint, and Snapcast, which has its
/// own settings path but shares the enabled toggle's grammar (change
/// `per-source-settings-pages`, design D6; change `add-subsonic-service`,
/// design D9 adds Subsonic; change `add-filesystem-service`, design D2 adds
/// Filesystem).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiServiceEntry {
    Emby,
    Audiobookshelf,
    Subsonic,
    /// The Filesystem Service's own page (change `add-filesystem-service`,
    /// task 7.5).
    Filesystem,
    /// The OPDS catalog's own page (change `add-opds-ebook-reader`, design D3).
    Opds,
    Feeds,
    Snapcast,
}

impl GuiServiceEntry {
    /// The `mbv-config` Service this row names (change
    /// `per-source-settings-pages`, design D2): the enabled flag lives in the
    /// `[services]` table, keyed by the Service kinds.
    #[must_use]
    pub const fn service(self) -> mbv_config::Service {
        match self {
            Self::Emby => mbv_config::Service::Emby,
            Self::Audiobookshelf => mbv_config::Service::Audiobookshelf,
            Self::Subsonic => mbv_config::Service::Subsonic,
            Self::Filesystem => mbv_config::Service::Filesystem,
            Self::Opds => mbv_config::Service::Opds,
            Self::Feeds => mbv_config::Service::Feeds,
            Self::Snapcast => mbv_config::Service::Snapcast,
        }
    }
}

/// One Service action the window content can run (design D5): the wire names
/// of `mbv_ui_model::settings::ServiceActionIntent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiServiceActionIntent {
    SetupEmby,
    RetryEmby,
    RepairEmby,
    RemoveEmby,
    SetupAudiobookshelf,
    TestAudiobookshelf,
    RemoveAudiobookshelf,
    ReplaceAudiobookshelf,
    RemoveSubsonic,
    ManageFeeds,
}

impl From<mbv_ui_model::settings::ServiceActionIntent> for GuiServiceActionIntent {
    fn from(intent: mbv_ui_model::settings::ServiceActionIntent) -> Self {
        match intent {
            mbv_ui_model::settings::ServiceActionIntent::SetupEmby => Self::SetupEmby,
            mbv_ui_model::settings::ServiceActionIntent::RetryEmby => Self::RetryEmby,
            mbv_ui_model::settings::ServiceActionIntent::RepairEmby => Self::RepairEmby,
            mbv_ui_model::settings::ServiceActionIntent::RemoveEmby => Self::RemoveEmby,
            mbv_ui_model::settings::ServiceActionIntent::SetupAudiobookshelf => {
                Self::SetupAudiobookshelf
            }
            mbv_ui_model::settings::ServiceActionIntent::TestAudiobookshelf => {
                Self::TestAudiobookshelf
            }
            mbv_ui_model::settings::ServiceActionIntent::RemoveAudiobookshelf => {
                Self::RemoveAudiobookshelf
            }
            mbv_ui_model::settings::ServiceActionIntent::ReplaceAudiobookshelf => {
                Self::ReplaceAudiobookshelf
            }
            mbv_ui_model::settings::ServiceActionIntent::ManageFeeds => Self::ManageFeeds,
            mbv_ui_model::settings::ServiceActionIntent::RemoveSubsonic => Self::RemoveSubsonic,
        }
    }
}

impl From<GuiServiceActionIntent> for mbv_ui_model::settings::ServiceActionIntent {
    fn from(intent: GuiServiceActionIntent) -> Self {
        match intent {
            GuiServiceActionIntent::SetupEmby => Self::SetupEmby,
            GuiServiceActionIntent::RetryEmby => Self::RetryEmby,
            GuiServiceActionIntent::RepairEmby => Self::RepairEmby,
            GuiServiceActionIntent::RemoveEmby => Self::RemoveEmby,
            GuiServiceActionIntent::SetupAudiobookshelf => Self::SetupAudiobookshelf,
            GuiServiceActionIntent::TestAudiobookshelf => Self::TestAudiobookshelf,
            GuiServiceActionIntent::RemoveAudiobookshelf => Self::RemoveAudiobookshelf,
            GuiServiceActionIntent::ReplaceAudiobookshelf => Self::ReplaceAudiobookshelf,
            GuiServiceActionIntent::ManageFeeds => Self::ManageFeeds,
            GuiServiceActionIntent::RemoveSubsonic => Self::RemoveSubsonic,
        }
    }
}

/// One Service page's connection form's facts: whether the Service is enabled
/// (change `per-source-settings-pages`, design D8: a disabled Service's
/// connection settings paint inactive and accept no edit),
/// the committed server URL and username the fields revert to, the
/// saved-setup fact (which gates the Test and Clear buttons, and which the
/// password and API key fields show as saved; an empty field keeps it), how
/// many times this run saved the setup (which the window refills the fields
/// on, change `unify-service-setup-lifecycle`, design D4), the attempt's
/// progress text, and the required check's refusal (design D5: a Save's or
/// Test's outcome is a toast, so the form carries no result). The typed
/// password and API key stay in the window and the core, and the saved
/// credential's value never crosses the frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSettingsSetup {
    pub enabled: bool,
    pub committed_server_url: String,
    pub committed_username: String,
    pub saved_setup: SavedSetup,
    /// How many times this run saved the Service's setup or confirmed its
    /// removal (design D4): the window refills the fields it typed into when
    /// this count rises. It is not the setup revision.
    pub saved: u64,
    /// The attempt the form runs: the fact the footer's availability reads,
    /// because a Test arms no Save busy flag of its own. The attempt's progress
    /// and its result are toasts, so no frame carries either.
    pub attempt: GuiSetupAttempt,
    /// The required check's refusal, naming the field it paints under (design
    /// D11).
    pub refusal: Option<FormRefusal>,
    /// The Library layout in force, in the form's own value grammar: the
    /// Subsonic form's pick seeds from it and the disabled page shows it
    /// (change `unify-service-setup-lifecycle`, design D9). Emby's and
    /// Audiobookshelf's forms paint no pick, so theirs is empty.
    pub layout: String,
}

/// Whether the committed OPDS server answers the `KOSync` probe (change
/// `add-opds-ebook-reader`, design D3): the fact the OPDS page's indicator
/// paints, and nothing about the probe's payload — no progress, and no
/// document hash, crosses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiSettingsKosync {
    Available,
    Unavailable,
}

impl GuiSettingsKosync {
    /// The indicator's painted label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Available => "KOSync: Available",
            Self::Unavailable => "KOSync: Unavailable",
        }
    }

    /// The indicator's wire token, as its row marks itself.
    #[must_use]
    pub const fn wire(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Unavailable => "unavailable",
        }
    }
}

impl From<crate::gui_core::GuiSettingsKosyncProjection> for GuiSettingsKosync {
    fn from(kosync: crate::gui_core::GuiSettingsKosyncProjection) -> Self {
        match kosync {
            crate::gui_core::GuiSettingsKosyncProjection::Available => Self::Available,
            crate::gui_core::GuiSettingsKosyncProjection::Unavailable => Self::Unavailable,
        }
    }
}

/// The Service's saved-setup fact (design D9): whether a saved setup exists
/// and whether its credential is in the secret store. `None` gates the Test
/// and Clear buttons; `WithoutCredential` is the `NeedsAuthentication` state a
/// saved-but-empty credential store leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SavedSetup {
    /// No saved setup: every field is the only source.
    #[default]
    None,
    /// A saved setup whose credential is missing.
    WithoutCredential,
    /// A saved setup with its credential.
    WithCredential,
}

impl SavedSetup {
    /// Whether a saved setup exists: the fact the Test and Clear buttons and
    /// the disabled page's read-only values gate on.
    #[must_use]
    pub fn configured(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Whether a saved credential exists: the fact the password and API key
    /// fields' saved hint and the keep-save gate on.
    #[must_use]
    pub fn credential_present(self) -> bool {
        matches!(self, Self::WithCredential)
    }

    /// The fact over the two reads: whether a saved setup exists and whether
    /// its credential is in the secret store.
    #[must_use]
    pub fn over(configured: bool, credential_present: bool) -> Self {
        match (configured, credential_present) {
            (false, _) => Self::None,
            (true, false) => Self::WithoutCredential,
            (true, true) => Self::WithCredential,
        }
    }
}

impl Default for GuiSettingsSetup {
    /// The empty form of an enabled Service: the state a section with no form
    /// of its own paints. A disabled page names `enabled: false` itself.
    fn default() -> Self {
        Self {
            enabled: true,
            committed_server_url: String::new(),
            committed_username: String::new(),
            saved_setup: SavedSetup::None,
            saved: 0,
            attempt: GuiSetupAttempt::Idle,
            refusal: None,
            layout: String::new(),
        }
    }
}

impl GuiSettingsSetup {
    /// The form's facts over `projection`, with `enabled` — the Service row's
    /// `[services]` flag, which the page's paint and its footer's refusal read.
    #[must_use]
    pub fn page(projection: &crate::gui_core::GuiSettingsSetupProjection, enabled: bool) -> Self {
        Self {
            enabled,
            committed_server_url: projection.committed_server_url.clone(),
            committed_username: projection.committed_username.clone(),
            saved_setup: SavedSetup::over(projection.configured, projection.credential_present),
            saved: projection.saved,
            attempt: projection.attempt,
            refusal: projection.refusal.clone(),
            layout: projection.layout.clone(),
        }
    }
}

/// The Snapcast Service's content (spec `gui-settings-screen`): its state, the
/// saved setup, the play-here preference with its Snapclient overrides, and the
/// open setup form. The form carries no secret.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuiSettingsSnapcast {
    /// The Service's state label.
    pub state: String,
    /// Whether the Service is enabled in `[services]` (change
    /// `per-source-settings-pages`, design D5).
    pub enabled: bool,
    /// The saved Snapserver host, `None` while Not configured.
    pub host: Option<String>,
    /// The saved control port, `None` while Not configured.
    pub port: Option<u16>,
    /// Whether the local Owner process runs a Snapclient.
    pub play_here: bool,
    /// The saved Snapclient host override.
    pub snapclient_host: Option<String>,
    /// The saved Snapclient port override.
    pub snapclient_port: Option<u16>,
    /// The saved Snapclient player, which decides whether the soundcard and
    /// latency fields paint: they apply only under the ALSA player.
    pub snapclient_player: mbv_config::Player,
    /// The saved Snapclient mixer, `None` while it uses its default.
    pub snapclient_mixer: Option<mbv_config::Mixer>,
    /// The saved Snapclient soundcard, `None` while it opens the default
    /// device.
    pub snapclient_soundcard: Option<String>,
    /// The saved Snapclient latency in milliseconds, `None` while it applies
    /// the default latency.
    pub snapclient_latency_ms: Option<u32>,
    /// Whether the saved setup connects over TLS: the setup port is then the
    /// Snapclient's default stream port.
    pub tls: bool,
    /// How many times this run saved Snapcast's setup or confirmed its removal
    /// (change `unify-service-setup-lifecycle`, design D4): the window refills
    /// the setup fields it typed into when this count rises. A Play here
    /// toggle leaves it where it was.
    pub saved: u64,
    /// The setup form's facts, which the always-visible fields paint.
    pub setup: GuiSettingsSnapcastSetup,
}

impl GuiSettingsSnapcast {
    /// Whether Snapcast has a saved setup, which gates the Test and Clear
    /// actions and the Snapclient fields' paint.
    #[must_use]
    pub fn configured(&self) -> bool {
        self.host.is_some()
    }
}

impl From<&crate::gui_core::GuiSettingsSnapcastProjection> for GuiSettingsSnapcast {
    fn from(snapcast: &crate::gui_core::GuiSettingsSnapcastProjection) -> Self {
        Self {
            state: snapcast.state.to_string(),
            enabled: snapcast.enabled,
            host: snapcast.host.clone(),
            port: snapcast.port,
            play_here: snapcast.play_here,
            snapclient_host: snapcast.snapclient_host.clone(),
            snapclient_port: snapcast.snapclient_port,
            snapclient_player: snapcast.snapclient_player,
            snapclient_mixer: snapcast.snapclient_mixer,
            snapclient_soundcard: snapcast.snapclient_soundcard.clone(),
            snapclient_latency_ms: snapcast.snapclient_latency_ms,
            tls: snapcast.tls,
            saved: snapcast.saved,
            setup: GuiSettingsSnapcastSetup::from(&snapcast.setup),
        }
    }
}

/// The Snapcast setup form's facts: the typed host and
/// port, the typed certificate paths, the committed setup as the form's eleven
/// values (the connection's five — host, port, CA file, certificate, key — and
/// the local Snapclient's six, change `unify-service-setup-lifecycle` design
/// D10), the attempt's progress text, and the required or format check's
/// refusal.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuiSettingsSnapcastSetup {
    pub host: String,
    pub port: String,
    pub ca_file: String,
    pub cert_file: String,
    pub key_file: String,
    pub committed: [String; 11],
    /// The attempt the form runs: the fact the footer's availability reads,
    /// because a Test arms no Save busy flag of its own. The attempt's progress
    /// and its result are toasts, so no frame carries either.
    pub attempt: GuiSetupAttempt,
    /// The required or format check's refusal, naming the field it paints
    /// under (design D11).
    pub refusal: Option<FormRefusal>,
}

impl From<&crate::gui_core::GuiSettingsSnapcastSetupProjection> for GuiSettingsSnapcastSetup {
    fn from(setup: &crate::gui_core::GuiSettingsSnapcastSetupProjection) -> Self {
        Self {
            host: setup.host.clone(),
            port: setup.port.clone(),
            ca_file: setup.ca_file.clone(),
            cert_file: setup.cert_file.clone(),
            key_file: setup.key_file.clone(),
            committed: setup.committed.clone(),
            attempt: setup.attempt,
            refusal: setup.refusal.clone(),
        }
    }
}

/// The setup form the `setupSave` and `setupTest` commands name (design D5,
/// change `unify-service-setup-lifecycle` design D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiSetupService {
    Emby,
    Audiobookshelf,
    Subsonic,
    /// The OPDS setup form (change `add-opds-ebook-reader`, design D3).
    Opds,
    Snapcast,
}

impl From<crate::gui_core::GuiSetupService> for GuiSetupService {
    fn from(service: crate::gui_core::GuiSetupService) -> Self {
        match service {
            crate::gui_core::GuiSetupService::Emby => Self::Emby,
            crate::gui_core::GuiSetupService::Audiobookshelf => Self::Audiobookshelf,
            crate::gui_core::GuiSetupService::Subsonic => Self::Subsonic,
            crate::gui_core::GuiSetupService::Opds => Self::Opds,
            crate::gui_core::GuiSetupService::Snapcast => Self::Snapcast,
        }
    }
}

impl From<GuiSetupService> for crate::gui_core::GuiSetupService {
    fn from(service: GuiSetupService) -> Self {
        match service {
            GuiSetupService::Emby => Self::Emby,
            GuiSetupService::Audiobookshelf => Self::Audiobookshelf,
            GuiSetupService::Subsonic => Self::Subsonic,
            GuiSetupService::Opds => Self::Opds,
            GuiSetupService::Snapcast => Self::Snapcast,
        }
    }
}
