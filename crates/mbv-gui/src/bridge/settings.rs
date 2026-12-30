//! The `settings` command's wire form (`add-gui-settings-screen` design D5):
//! the Settings screen's window content sends one semantic request, and the
//! neutral [`crate::gui_core::GuiSettingsCommand`] this module builds from it is what the
//! Client core applies. Identities are stable — a setting name, a playlist id,
//! a feed URL, a chord — never row positions, so a command built from a stale
//! window addresses what that window painted or nothing.

use std::path::PathBuf;

use mbv_ui_model::context_menu::MultiSelectKind;
use mbv_ui_model::output_priority::OutputDeviceId;
use mbv_ui_model::settings::SettingKey;

use crate::bridge::frame::settings::GuiSettingsSection;
use crate::bridge::frame::settings::services::{GuiServiceActionIntent, GuiSetupService};
use crate::bridge::keys::{DomKey, neutral_key};
use crate::gui_core::GuiLibraryIcon;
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
    SelectSection {
        section: GuiSettingsSection,
    },
    /// Activate an F2 row: `setting` is the row's stable setting name.
    Activate {
        setting: String,
    },
    /// Pick one value for a value setting: `setting` is the row's stable
    /// setting name and `value` one entry of the row's projected list.
    SetValue {
        setting: String,
        value: String,
    },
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
    RouteDevices {
        library: String,
    },
    /// Save a library's icon choice (`add-miniview-navigation-rail` design D6):
    /// `library` is the `<service>:<library id>` key the Library section's list
    /// carries, and `icon` the chosen icon's key, absent for Automatic.
    SetLibraryIcon {
        library: String,
        icon: Option<String>,
    },
    /// Fill `service`'s setup form with every field the form holds, in the
    /// order its field rules declare, and submit it (change
    /// `unify-service-setup-lifecycle` design D2).
    SetupSave {
        service: GuiSetupService,
        fields: Vec<String>,
    },
    /// Test the typed setup of `service` against the Service without saving
    /// it: the committed record, the worker, and the Owner signal are
    /// untouched.
    SetupTest {
        service: GuiSetupService,
        fields: Vec<String>,
    },
    /// Run one Service action.
    ServiceAction {
        action: GuiServiceActionIntent,
    },
    /// Turn a Service on or off (change `per-source-settings-pages`, design
    /// D4): the Service page's Enable toggle sends the flag the user asked
    /// for.
    SetServiceEnabled {
        service: mbv_config::Service,
        enabled: bool,
    },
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
    /// Add the Filesystem folder the shell's pick answered (change
    /// `add-filesystem-service`, task 7.5, design D9): the picked path, or no
    /// folder for the cancelled pick.
    FilesystemFolderAdd {
        picked: Option<PathBuf>,
    },
    /// Remove `path` from the Filesystem folder list (change
    /// `add-filesystem-service`, task 7.5): the folder row's Remove control.
    FilesystemFolderRemove {
        path: PathBuf,
    },
    /// Write the Library layout the Filesystem page's pick chose to
    /// `[filesystem.music]` at once (change `add-filesystem-service`, task
    /// 7.5): the page carries no Save.
    FilesystemLayout {
        layout: String,
    },
    FilesystemName {
        name: String,
    },
    /// Report the desktop portal's refusal of the Filesystem page's Add pick
    /// (change `add-filesystem-service`, task 7.5, design D9), as the failure
    /// toast's text.
    FilesystemPickFailed {
        reason: String,
    },
    /// Raise the OPDS removal confirmation (change `add-opds-ebook-reader`,
    /// design D3): the catalog page's Remove button.
    RemoveOpds,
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
    FeedRemove {
        url: String,
    },
    /// Capture a key press for a binding target: the target's stable name and
    /// the raw DOM key the window read.
    KeysCapture {
        target: String,
        key: DomKey,
    },
    /// Reset one action's binding to its declared default.
    KeysReset {
        action: String,
    },
    /// Clear one prefix-namespace target.
    KeysClear {
        target: String,
    },
    /// Reset the GUI's UI state.
    ResetUiState,
    /// Rank a device at `position` in the Output priority (design D8 of
    /// `output-priority`): `device` is the row's identity, never a row index,
    /// and `position` indexes the ranked group with the device's own row
    /// already removed — `0` places it first, past the end places it last.
    RankOutputDevice {
        device: OutputDeviceId,
        position: usize,
    },
    /// Move a ranked device to `position` in the Output priority (design D8):
    /// a device no saved entry ranks moves nothing.
    MoveOutputDevice {
        device: OutputDeviceId,
        position: usize,
    },
    /// Remove a device from the Output priority (design D8).
    RemoveOutputDevice {
        device: OutputDeviceId,
    },
    /// Step one Panel row by `delta` (`add-gui-pin-window` design D9): `setting`
    /// is the row's stable setting name.
    PanelStep {
        setting: String,
        delta: i32,
    },
    /// Save a Panel row's full candidate layout the pinned window accepted
    /// (design D9 step 4): `setting` is the row's stable setting name.
    PanelSet {
        setting: String,
        config: mbv_config::PanelConfig,
    },
}

/// One Snapcast Service command (spec `gui-settings-screen`,
/// `add-snapcast-service`): its remove confirmation. Its setup form — the
/// connection and the local Snapclient's fields alike — submits through
/// [`GuiSettingsCommand::SetupSave`] and [`GuiSettingsCommand::SetupTest`]
/// (change `unify-service-setup-lifecycle`, design D2, D10), because the window
/// holds its fields. The set is closed, so a new command is one variant here
/// and its neutral translation beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapcastSettingsCommand {
    /// Raise the Snapcast remove confirmation.
    Remove,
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
        GuiSettingsCommand::SetLibraryIcon { library, icon } => Core::SetLibraryIcon {
            library,
            // Absent is Automatic; a key this build knows no icon for is a
            // request it cannot address, so a stale window's edit reaches
            // nothing (design D6 of `add-miniview-navigation-rail`).
            icon: match icon {
                Some(key) => Some(GuiLibraryIcon::from_key(&key)?),
                None => None,
            },
        },
        GuiSettingsCommand::SetupSave { service, fields } => Core::SetupSave {
            service: service.into(),
            fields: neutral_setup_fields(fields),
        },
        GuiSettingsCommand::SetupTest { service, fields } => Core::SetupTest {
            service: service.into(),
            fields: neutral_setup_fields(fields),
        },
        GuiSettingsCommand::ServiceAction { action } => Core::ServiceAction {
            action: action.into(),
        },
        GuiSettingsCommand::SetServiceEnabled { service, enabled } => {
            Core::SetServiceEnabled { service, enabled }
        }
        GuiSettingsCommand::ClearSetupRefusal { service, field } => Core::ClearSetupRefusal {
            service: service.into(),
            field,
        },
        GuiSettingsCommand::Snapcast(command) => Core::Snapcast(neutral_snapcast(command)),
        GuiSettingsCommand::FilesystemFolderAdd { picked } => Core::FilesystemFolderAdd { picked },
        GuiSettingsCommand::FilesystemFolderRemove { path } => {
            Core::FilesystemFolderRemove { path }
        }
        GuiSettingsCommand::FilesystemLayout { layout } => Core::FilesystemLayout { layout },
        GuiSettingsCommand::FilesystemName { name } => Core::FilesystemName { name },
        GuiSettingsCommand::FilesystemPickFailed { reason } => {
            Core::FilesystemPickFailed { reason }
        }
        GuiSettingsCommand::RemoveOpds => Core::RemoveOpds,
        GuiSettingsCommand::FeedAdd { name, url, kind } => Core::FeedAdd { name, url, kind },
        GuiSettingsCommand::FeedEdit { url, name, kind } => Core::FeedEdit { url, name, kind },
        GuiSettingsCommand::FeedRemove { url } => Core::FeedRemove { url },
        GuiSettingsCommand::KeysCapture { target, key } => Core::KeysCapture {
            target,
            key: neutral_key(key),
        },
        GuiSettingsCommand::KeysReset { action } => Core::KeysReset { action },
        GuiSettingsCommand::KeysClear { target } => Core::KeysClear { target },
        GuiSettingsCommand::RankOutputDevice { device, position } => {
            Core::RankOutputDevice { device, position }
        }
        GuiSettingsCommand::MoveOutputDevice { device, position } => {
            Core::MoveOutputDevice { device, position }
        }
        GuiSettingsCommand::RemoveOutputDevice { device } => Core::RemoveOutputDevice { device },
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

/// Every field value a setup command carries becomes a [`SetupSecret`], whose
/// `Debug` masks it, so no log line carries a typed password or API key
/// (design D9).
#[must_use]
fn neutral_setup_fields(fields: Vec<String>) -> Vec<SetupSecret> {
    fields.into_iter().map(SetupSecret::new).collect()
}

/// Translate one Snapcast Service command into its neutral form (design D5).
/// Every field is already neutral, so nothing here can fail.
#[must_use]
fn neutral_snapcast(command: SnapcastSettingsCommand) -> CoreSnapcast {
    match command {
        SnapcastSettingsCommand::Remove => CoreSnapcast::Remove,
    }
}
