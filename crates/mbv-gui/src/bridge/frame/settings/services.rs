//! The Services section's content (`add-gui-settings-screen` design D9):
//! each Service's state and the actions it offers, and the open setup form's
//! progress and error. No field carries a password, an API key, or any other
//! Service credential — the setup form carries the server URL only.
//!
//! One row per Service rides the Sources overview (change
//! `per-source-settings-pages`, design D5): the three `SERVICE_ENTRIES` rows and
//! the Snapcast row, each with its state and its `[services]` enabled flag, and
//! none with a setup form. The setup forms belong to the Service pages.

use crate::gui_core::{GuiSettingsServiceProjection, GuiSettingsSnapcastProjection};

/// The Snapcast row's name, as the Sources overview lists it (change
/// `per-source-settings-pages`, design D5). Snapcast is outside the closed
/// `SERVICE_ENTRIES` row set, so no projection supplies the name.
pub const SNAPCAST_NAME: &str = "Snapcast";

/// One Service's row in the Sources overview (design D9).
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSettingsService {
    pub entry: GuiServiceEntry,
    pub name: String,
    /// The Service's state label, as the TUI paints it.
    pub state: String,
    /// The Service's context line (the feed subscription count, or empty).
    pub context: String,
    /// Whether the Service is enabled in `[services]` (change
    /// `per-source-settings-pages`, design D5): the overview's Enable toggle
    /// paints this flag.
    pub enabled: bool,
    /// The actions the TUI offers for the Service's current state, each with
    /// the intent the `serviceAction` command sends.
    pub actions: Vec<GuiServiceAction>,
}

impl GuiSettingsService {
    /// The one action the Sources overview paints for this row, `None` where it
    /// paints none (change `per-source-settings-pages`, design D6): the action
    /// that leads to the Service's page — Feeds' Manage feeds. A disabled
    /// Service paints its Enable toggle alone, as Emby and Audiobookshelf offer
    /// no action while Disabled (design D8), so a disabled Feeds offers no
    /// Manage feeds either. A Service's other state actions belong to its page,
    /// never to the overview, which carries no form.
    #[must_use]
    pub fn overview_action(&self) -> Option<&GuiServiceAction> {
        if !self.enabled {
            return None;
        }
        self.actions
            .iter()
            .find(|action| action.intent == GuiServiceActionIntent::ManageFeeds)
    }

    /// The Snapcast row the Sources overview lists after the three
    /// `SERVICE_ENTRIES` rows (change `per-source-settings-pages`, design D5,
    /// D6): Snapcast's state and enabled flag come from its own projection, and
    /// the row offers no action — its settings live on its page.
    #[must_use]
    pub fn snapcast(snapcast: &GuiSettingsSnapcastProjection) -> Self {
        Self {
            entry: GuiServiceEntry::Snapcast,
            name: SNAPCAST_NAME.to_owned(),
            state: snapcast.state.to_string(),
            context: String::new(),
            enabled: snapcast.enabled,
            actions: Vec::new(),
        }
    }
}

impl From<&GuiSettingsServiceProjection> for GuiSettingsService {
    fn from(service: &GuiSettingsServiceProjection) -> Self {
        Self {
            entry: GuiServiceEntry::from(service.entry),
            name: service.name.to_string(),
            state: service.state.to_string(),
            context: service.context.clone(),
            enabled: service.enabled,
            actions: service
                .actions
                .iter()
                .map(|(intent, label)| GuiServiceAction {
                    intent: GuiServiceActionIntent::from(*intent),
                    label: (*label).to_string(),
                })
                .collect(),
        }
    }
}

/// One Service entry a row names (design D9): the three `SERVICE_ENTRIES`
/// rows and Snapcast, which has its own settings path but shares the overview
/// and the enabled toggle's grammar (change `per-source-settings-pages`,
/// design D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiServiceEntry {
    Emby,
    Audiobookshelf,
    Feeds,
    Snapcast,
}

impl GuiServiceEntry {
    /// The `mbv-config` Service this row names (change
    /// `per-source-settings-pages`, design D2): the enabled flag lives in the
    /// `[services]` table, keyed by the four Service kinds.
    #[must_use]
    pub const fn service(self) -> mbv_config::Service {
        match self {
            Self::Emby => mbv_config::Service::Emby,
            Self::Audiobookshelf => mbv_config::Service::Audiobookshelf,
            Self::Feeds => mbv_config::Service::Feeds,
            Self::Snapcast => mbv_config::Service::Snapcast,
        }
    }
}

impl From<mbv_ui_model::settings::ServiceEntry> for GuiServiceEntry {
    fn from(entry: mbv_ui_model::settings::ServiceEntry) -> Self {
        match entry {
            mbv_ui_model::settings::ServiceEntry::Emby => Self::Emby,
            mbv_ui_model::settings::ServiceEntry::Audiobookshelf => Self::Audiobookshelf,
            mbv_ui_model::settings::ServiceEntry::Feeds => Self::Feeds,
        }
    }
}

/// One action a Service row offers (design D9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiServiceAction {
    /// The intent the `serviceAction` command carries.
    pub intent: GuiServiceActionIntent,
    pub label: String,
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
        }
    }
}

/// One Service page's connection form's facts: whether the Service is enabled
/// (change `per-source-settings-pages`, design D8: a disabled Service's
/// connection settings paint inactive and accept no edit), the committed
/// server URL the fields revert to, whether a saved setup exists (which gates
/// the Test and Clear buttons), and the attempt's progress, error, and
/// success. The typed password and API key stay in the window and the core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSettingsSetup {
    pub enabled: bool,
    pub committed_server_url: String,
    pub configured: bool,
    pub busy: bool,
    pub error: String,
    pub success: String,
}

impl Default for GuiSettingsSetup {
    /// The empty form of an enabled Service: the state a section with no form
    /// of its own paints. A disabled page names `enabled: false` itself.
    fn default() -> Self {
        Self {
            enabled: true,
            committed_server_url: String::new(),
            configured: false,
            busy: false,
            error: String::new(),
            success: String::new(),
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
            configured: projection.configured,
            busy: projection.busy,
            error: projection.error.clone(),
            success: projection.success.clone(),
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
            setup: GuiSettingsSnapcastSetup::from(&snapcast.setup),
        }
    }
}

/// The Snapcast setup form's facts: the typed host and port, the typed
/// certificate paths, the committed setup as the same five fields (host,
/// port, CA file, certificate, key), and the attempt's progress, error, and
/// success.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuiSettingsSnapcastSetup {
    pub host: String,
    pub port: String,
    pub ca_file: String,
    pub cert_file: String,
    pub key_file: String,
    pub committed: [String; 5],
    pub busy: bool,
    pub error: String,
    pub success: String,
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
            busy: setup.busy,
            error: setup.error.clone(),
            success: setup.success.clone(),
        }
    }
}

/// The setup form the `cancelSetup` command names (design D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiSetupService {
    Emby,
    Audiobookshelf,
}

impl From<crate::gui_core::GuiSetupService> for GuiSetupService {
    fn from(service: crate::gui_core::GuiSetupService) -> Self {
        match service {
            crate::gui_core::GuiSetupService::Emby => Self::Emby,
            crate::gui_core::GuiSetupService::Audiobookshelf => Self::Audiobookshelf,
        }
    }
}

impl From<GuiSetupService> for crate::gui_core::GuiSetupService {
    fn from(service: GuiSetupService) -> Self {
        match service {
            GuiSetupService::Emby => Self::Emby,
            GuiSetupService::Audiobookshelf => Self::Audiobookshelf,
        }
    }
}
