//! The Services section's content (`add-gui-settings-screen` design D9):
//! each Service's state and the actions it offers, and the open setup form's
//! progress and error. No field carries a password, an API key, or any other
//! Service credential — the setup form carries the server URL only.

use crate::gui_core::GuiSettingsServiceProjection;

/// The Services section's content (design D9).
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

/// The three Services (design D9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiServiceEntry {
    Emby,
    Audiobookshelf,
    Feeds,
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

/// One Service's always-visible setup form's facts (the Sources pane's
/// visible fields): the committed server URL the fields revert to, whether a
/// saved setup exists (which gates the Test and Clear buttons), and the
/// attempt's progress, error, and success. The typed password and API key
/// stay in the window and the core.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuiSettingsSetup {
    pub committed_server_url: String,
    pub configured: bool,
    pub busy: bool,
    pub error: String,
    pub success: String,
}

impl From<&crate::gui_core::GuiSettingsSetupProjection> for GuiSettingsSetup {
    fn from(setup: &crate::gui_core::GuiSettingsSetupProjection) -> Self {
        Self {
            committed_server_url: setup.committed_server_url.clone(),
            configured: setup.configured,
            busy: setup.busy,
            error: setup.error.clone(),
            success: setup.success.clone(),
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
