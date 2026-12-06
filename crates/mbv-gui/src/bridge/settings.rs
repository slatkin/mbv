//! The `settings` command's wire form (`add-gui-settings-screen` design D5):
//! the Settings screen's window content sends one semantic request, and the
//! neutral [`crate::gui_core::GuiSettingsCommand`] this module builds from it is what the
//! Client core applies. Identities are stable — a setting name, a playlist id,
//! a feed URL, a chord — never row positions, so a command built from a stale
//! window addresses what that window painted or nothing.

use mbv_ui_model::context_menu::MultiSelectKind;
use mbv_ui_model::settings::SettingKey;

use crate::bridge::frame::settings::GuiSettingsSection;
use crate::bridge::frame::settings::services::{GuiServiceActionIntent, GuiSetupService};
use crate::bridge::keys::{DomKey, neutral_key};
use crate::gui_core::GuiSettingsCommand as Core;
use crate::gui_core::SetupSecret;
use crate::gui_core::SnapcastSettingsCommand as CoreSnapcast;

/// One request from the Settings screen's window content (design D5). The
/// variants and their field names are the wire vocabulary the window sends;
/// the translation into [`crate::gui_core::GuiSettingsCommand`] is the only place the two
/// shapes meet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiSettingsCommand {
    /// Open the screen at Services, as the `settings_open` action does, and
    /// change nothing while it is open (design D5's `open`, D11
    /// *Mouse-centric*). The Library top bar's Settings control sends it while
    /// the screen is closed, and [`Self::Close`] while it shows.
    Open,
    /// Close the screen.
    Close,
    /// Show a section, and start its load.
    SelectSection { section: GuiSettingsSection },
    /// Activate an F2 row: `setting` is the row's stable setting name.
    Activate { setting: String },
    /// Pick one value for a value setting: `setting` is the row's stable
    /// setting name and `value` one entry of the row's projected list.
    SetValue { setting: String, value: String },
    /// Apply a choice list's marked ids.
    ApplyChoices {
        kind: GuiChoicesKind,
        selected: Vec<String>,
    },
    /// Assign a library route, or clear it when `endpoint` is absent.
    AssignRoute {
        library: String,
        endpoint: Option<String>,
    },
    /// Load the candidate devices of `library` for the Library section's
    /// routes list.
    RouteDevices { library: String },
    /// Fill the Emby setup form and submit it.
    EmbySetup {
        server_url: String,
        username: String,
        password: String,
    },
    /// Fill the Audiobookshelf setup form and submit it.
    AudiobookshelfSetup { server_url: String, api_key: String },
    /// Fill the Subsonic setup form and submit it (change
    /// `add-subsonic-service`, design D9).
    SubsonicSetup {
        server_url: String,
        username: String,
        password: String,
    },
    /// Test the typed Emby setup against the Service without saving it: the
    /// committed record, the worker, and the Owner signal are untouched.
    EmbySetupTest {
        server_url: String,
        username: String,
        password: String,
    },
    /// Test the typed Audiobookshelf setup against the Service without
    /// saving it.
    AudiobookshelfSetupTest { server_url: String, api_key: String },
    /// Test the typed Subsonic setup against its server without saving it.
    SubsonicSetupTest {
        server_url: String,
        username: String,
        password: String,
    },
    /// Run one Service action.
    ServiceAction { action: GuiServiceActionIntent },
    /// Turn a Service on or off (change `per-source-settings-pages`, design
    /// D4): the Service page's Enable toggle sends the flag the user asked
    /// for.
    SetServiceEnabled {
        service: mbv_config::Service,
        enabled: bool,
    },
    /// Cancel the named setup form.
    CancelSetup { service: GuiSetupService },
    /// Drop the named setup form's refusal when it names `field` (change
    /// `per-source-settings-pages`, design D11 *Timing*): the refused field's
    /// own keystroke clears it.
    ClearSetupRefusal {
        service: GuiSetupService,
        field: String,
    },
    /// Run one Snapcast Service command: the setup form, the remove
    /// confirmation, and the play-here preference with the Snapclient
    /// overrides, as [`SnapcastSettingsCommand`] names them.
    Snapcast(SnapcastSettingsCommand),
    /// Start a feed add.
    FeedAdd {
        name: String,
        url: String,
        kind: mbv_queue::FeedKind,
    },
    /// Edit a subscription, addressed by its URL.
    FeedEdit {
        url: String,
        name: String,
        kind: mbv_queue::FeedKind,
    },
    /// Raise the remove confirmation for a subscription.
    FeedRemove { url: String },
    /// Capture a key press for a binding target: the target's stable name and
    /// the raw DOM key the window read.
    KeysCapture { target: String, key: DomKey },
    /// Reset one action's binding to its declared default.
    KeysReset { action: String },
    /// Clear one prefix-namespace target.
    KeysClear { target: String },
    /// Reset the GUI's UI state.
    ResetUiState,
    /// Step one Panel row by `delta` (`add-gui-pin-window` design D9): `setting`
    /// is the row's stable setting name.
    PanelStep { setting: String, delta: i32 },
    /// Save a Panel row's full candidate layout the pinned window accepted
    /// (design D9 step 4): `setting` is the row's stable setting name.
    PanelSet {
        setting: String,
        config: mbv_config::PanelConfig,
    },
}

/// One Snapcast Service command (spec `gui-settings-screen`,
/// `add-snapcast-service`): its setup form, its remove confirmation, and its
/// play-here preference with the Snapclient overrides. The set is closed, so a
/// new command is one variant here and its neutral translation beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapcastSettingsCommand {
    /// Fill the Snapcast setup form with the host and port, opening it while it
    /// is closed.
    SetupForm { host: String, port: String },
    /// Change the Snapcast setup form's host field (the field's own
    /// keystroke): only the edited field rides the command, so a keystroke in
    /// one field never carries the other field's value captured at a stale
    /// render.
    SetupHost { host: String },
    /// Change the Snapcast setup form's port field, as
    /// [`SnapcastSettingsCommand::SetupHost`] does for the host.
    SetupPort { port: String },
    /// Change the Snapcast setup form's CA file field (change
    /// `add-snapcast-wss`), as [`SnapcastSettingsCommand::SetupHost`] does
    /// for the host.
    SetupCaFile { path: String },
    /// Change the Snapcast setup form's client certificate field.
    SetupCertFile { path: String },
    /// Change the Snapcast setup form's client key field.
    SetupKeyFile { path: String },
    /// Submit the Snapcast setup form.
    Submit,
    /// Test the typed Snapcast setup against its Snapserver without saving
    /// it.
    Test { host: String, port: String },
    /// Cancel the Snapcast setup form.
    CancelSetup,
    /// Raise the Snapcast remove confirmation.
    Remove,
    /// Set the Snapclient host override; an empty host clears it.
    SnapclientHost { host: String },
    /// Set the Snapclient port override; `None` clears it.
    SnapclientPort { port: Option<u16> },
    /// Set the Snapclient player, the audio backend the local Snapclient
    /// drives.
    SnapclientPlayer { player: mbv_config::Player },
    /// Set the Snapclient mixer; `None` clears it.
    SnapclientMixer { mixer: Option<mbv_config::Mixer> },
    /// Set the Snapclient soundcard; an empty field clears it.
    SnapclientSoundcard { soundcard: String },
    /// Set the Snapclient latency in milliseconds; `None` clears it.
    SnapclientLatency { latency_ms: Option<u32> },
}

/// One choice-list kind the `applyChoices` command names (design D5): the
/// three lists the Settings screen marks. Each projected choice-list row
/// carries its kind (design D11 *Choice kind*), and the command sends it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiChoicesKind {
    HiddenLibraries,
    FeedViewLibraries,
    MyLanguages,
}

impl From<MultiSelectKind> for GuiChoicesKind {
    fn from(kind: MultiSelectKind) -> Self {
        match kind {
            MultiSelectKind::HiddenLibraries => Self::HiddenLibraries,
            MultiSelectKind::FeedViewLibraries => Self::FeedViewLibraries,
            MultiSelectKind::MyLanguages => Self::MyLanguages,
        }
    }
}

impl From<GuiChoicesKind> for MultiSelectKind {
    fn from(kind: GuiChoicesKind) -> Self {
        match kind {
            GuiChoicesKind::HiddenLibraries => Self::HiddenLibraries,
            GuiChoicesKind::FeedViewLibraries => Self::FeedViewLibraries,
            GuiChoicesKind::MyLanguages => Self::MyLanguages,
        }
    }
}

/// Translate the wire form into the neutral command (design D5). `None` for a
/// request this build cannot address — a setting name no `SettingKey`
/// declares — so a stale window's edit reaches nothing.
#[must_use]
pub fn neutral(command: GuiSettingsCommand) -> Option<crate::gui_core::GuiSettingsCommand> {
    Some(match command {
        GuiSettingsCommand::Open => Core::Open,
        GuiSettingsCommand::Close => Core::Close,
        GuiSettingsCommand::SelectSection { section } => Core::SelectSection {
            section: section.into(),
        },
        GuiSettingsCommand::Activate { setting } => Core::Activate {
            setting: SettingKey::from_name(&setting)?,
        },
        GuiSettingsCommand::SetValue { setting, value } => Core::SetValue {
            setting: SettingKey::from_name(&setting)?,
            value,
        },
        GuiSettingsCommand::ApplyChoices { kind, selected } => Core::ApplyChoices {
            kind: kind.into(),
            selected,
        },
        GuiSettingsCommand::AssignRoute { library, endpoint } => {
            Core::AssignRoute { library, endpoint }
        }
        GuiSettingsCommand::RouteDevices { library } => Core::RouteDevices { library },
        GuiSettingsCommand::EmbySetup {
            server_url,
            username,
            password,
        } => neutral_setup(SetupForm::Emby, server_url, username, password),
        GuiSettingsCommand::AudiobookshelfSetup {
            server_url,
            api_key,
        } => neutral_setup(
            SetupForm::Audiobookshelf,
            server_url,
            String::new(),
            api_key,
        ),
        GuiSettingsCommand::SubsonicSetup {
            server_url,
            username,
            password,
        } => neutral_setup(SetupForm::Subsonic, server_url, username, password),
        GuiSettingsCommand::EmbySetupTest {
            server_url,
            username,
            password,
        } => neutral_setup(SetupForm::EmbyTest, server_url, username, password),
        GuiSettingsCommand::AudiobookshelfSetupTest {
            server_url,
            api_key,
        } => neutral_setup(
            SetupForm::AudiobookshelfTest,
            server_url,
            String::new(),
            api_key,
        ),
        GuiSettingsCommand::SubsonicSetupTest {
            server_url,
            username,
            password,
        } => neutral_setup(SetupForm::SubsonicTest, server_url, username, password),
        GuiSettingsCommand::ServiceAction { action } => Core::ServiceAction {
            action: action.into(),
        },
        GuiSettingsCommand::SetServiceEnabled { service, enabled } => {
            Core::SetServiceEnabled { service, enabled }
        }
        GuiSettingsCommand::CancelSetup { service } => Core::CancelSetup {
            service: service.into(),
        },
        GuiSettingsCommand::ClearSetupRefusal { service, field } => Core::ClearSetupRefusal {
            service: service.into(),
            field,
        },
        GuiSettingsCommand::Snapcast(command) => Core::Snapcast(neutral_snapcast(command)),
        GuiSettingsCommand::FeedAdd { name, url, kind } => Core::FeedAdd { name, url, kind },
        GuiSettingsCommand::FeedEdit { url, name, kind } => Core::FeedEdit { url, name, kind },
        GuiSettingsCommand::FeedRemove { url } => Core::FeedRemove { url },
        GuiSettingsCommand::KeysCapture { target, key } => Core::KeysCapture {
            target,
            key: neutral_key(key),
        },
        GuiSettingsCommand::KeysReset { action } => Core::KeysReset { action },
        GuiSettingsCommand::KeysClear { target } => Core::KeysClear { target },
        GuiSettingsCommand::ResetUiState => Core::ResetUiState,
        GuiSettingsCommand::PanelStep { setting, delta } => Core::PanelStep {
            setting: SettingKey::from_name(&setting)?,
            delta,
        },
        GuiSettingsCommand::PanelSet { setting, config } => Core::PanelSet {
            setting: SettingKey::from_name(&setting)?,
            config,
        },
    })
}

/// One setup form a secret-carrying command names (design D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SetupForm {
    Emby,
    Audiobookshelf,
    Subsonic,
    EmbyTest,
    AudiobookshelfTest,
    SubsonicTest,
}

/// One setup form's request as a neutral command: its secret becomes a
/// [`SetupSecret`], whose `Debug` masks it, so no log line carries a typed
/// password or API key (design D9). `account` is empty for Audiobookshelf,
/// whose credential is its API key.
#[must_use]
fn neutral_setup(form: SetupForm, server_url: String, account: String, secret: String) -> Core {
    let password = SetupSecret::new(secret);
    match form {
        SetupForm::Emby => Core::EmbySetup {
            server_url,
            username: account,
            password,
        },
        SetupForm::EmbyTest => Core::EmbySetupTest {
            server_url,
            username: account,
            password,
        },
        SetupForm::Audiobookshelf => Core::AudiobookshelfSetup {
            server_url,
            api_key: password,
        },
        SetupForm::AudiobookshelfTest => Core::AudiobookshelfSetupTest {
            server_url,
            api_key: password,
        },
        SetupForm::Subsonic => Core::SubsonicSetup {
            server_url,
            username: account,
            password,
        },
        SetupForm::SubsonicTest => Core::SubsonicSetupTest {
            server_url,
            username: account,
            password,
        },
    }
}

/// Translate one Snapcast Service command into its neutral form (design D5).
/// Every field is already neutral, so nothing here can fail.
#[must_use]
fn neutral_snapcast(command: SnapcastSettingsCommand) -> CoreSnapcast {
    match command {
        SnapcastSettingsCommand::SetupForm { host, port } => CoreSnapcast::SetupForm { host, port },
        SnapcastSettingsCommand::SetupHost { host } => CoreSnapcast::SetupHost { host },
        SnapcastSettingsCommand::SetupPort { port } => CoreSnapcast::SetupPort { port },
        SnapcastSettingsCommand::SetupCaFile { path } => CoreSnapcast::SetupCaFile { path },
        SnapcastSettingsCommand::SetupCertFile { path } => CoreSnapcast::SetupCertFile { path },
        SnapcastSettingsCommand::SetupKeyFile { path } => CoreSnapcast::SetupKeyFile { path },
        SnapcastSettingsCommand::Submit => CoreSnapcast::Submit,
        SnapcastSettingsCommand::Test { host, port } => CoreSnapcast::Test { host, port },
        SnapcastSettingsCommand::CancelSetup => CoreSnapcast::CancelSetup,
        SnapcastSettingsCommand::Remove => CoreSnapcast::Remove,
        SnapcastSettingsCommand::SnapclientHost { host } => CoreSnapcast::SnapclientHost { host },
        SnapcastSettingsCommand::SnapclientPort { port } => CoreSnapcast::SnapclientPort { port },
        SnapcastSettingsCommand::SnapclientPlayer { player } => {
            CoreSnapcast::SnapclientPlayer { player }
        }
        SnapcastSettingsCommand::SnapclientMixer { mixer } => {
            CoreSnapcast::SnapclientMixer { mixer }
        }
        SnapcastSettingsCommand::SnapclientSoundcard { soundcard } => {
            CoreSnapcast::SnapclientSoundcard { soundcard }
        }
        SnapcastSettingsCommand::SnapclientLatency { latency_ms } => {
            CoreSnapcast::SnapclientLatency { latency_ms }
        }
    }
}
