//! The GUI Settings screen's semantic requests (`add-gui-settings-screen`
//! design D5): the `settings` command's neutral form, and the `App` entry that
//! applies one. Identities are stable — a `SettingKey` name, a playlist id, a
//! feed URL, a chord — never row positions, so a command built from a stale
//! frame addresses what that frame painted or nothing.

use mbv_config::PanelConfig;
use mbv_queue::FeedKind;
use mbv_ui_model::context_menu::MultiSelectKind;
use mbv_ui_model::settings::ServiceActionIntent;
use mbv_ui_msg::KeyEvent;

use super::GuiSettingsSection;
use super::snapcast::SnapcastSettingsCommand;
use crate::gui_core::GuiCore;

/// One setup form a Services section can show (design D5's `cancelSetup`
/// carries it): the Emby form, the Audiobookshelf form, or the Subsonic form
/// (change `add-subsonic-service`, design D9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiSetupService {
    Emby,
    Audiobookshelf,
    Subsonic,
}

/// The text a setup form's secret field shows in the command's `Debug` output
/// and so in every log line that formats the command. The GUI Client's log
/// sink is a file, so a `?command` line at debug level must never carry a
/// typed password or API key (design D9, the spec's *A failed setup does not
/// echo the password*).
const REDACTED: &str = "<redacted>";

/// A setup secret as a command carries it (design D9). `Debug` prints the
/// masking text, so the command's derived `Debug` never shows a password or an
/// API key, and a future secret-carrying field cannot forget the mask the way
/// a hand-written `Debug` arm could.
#[derive(Clone, PartialEq, Eq)]
pub struct SetupSecret(String);

impl SetupSecret {
    /// Wrap the secret the window content typed.
    #[must_use]
    pub fn new(secret: String) -> Self {
        Self(secret)
    }

    /// The typed secret, for the setup submit that carries it.
    #[must_use]
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for SetupSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!("{REDACTED:?}"))
    }
}

/// One request from the GUI Settings screen's window content (design D5). The
/// window content sends intent; every arm that runs calls the existing `App`
/// action for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiSettingsCommand {
    /// Open the screen at Services, as the `settings_open` action does when it
    /// opens a closed screen, and change nothing while the screen is open
    /// (design D5's `open`, design D11 *Mouse-centric*). The Library top bar's
    /// Settings control sends it while the screen is closed, and
    /// [`Self::Close`] while it shows.
    Open,
    /// Close the screen (design D2).
    Close,
    /// Show a section, and start its load (design D9).
    SelectSection { section: GuiSettingsSection },
    /// Activate an F2 row through `App::handle_settings_activate` (row 5.1).
    Activate {
        setting: mbv_ui_model::settings::SettingKey,
    },
    /// Pick one value for a value setting through `App::set_settings_value`
    /// (row 9.2, design D13): a key whose scope is not `AllClients`, and a
    /// value outside the row's projected list, change nothing.
    SetValue {
        setting: mbv_ui_model::settings::SettingKey,
        value: String,
    },
    /// Apply a choice list's marked ids through `App::commit_settings_choices`
    /// (row 5.1).
    ApplyChoices {
        kind: MultiSelectKind,
        selected: Vec<String>,
    },
    /// Assign a library route, or clear it when `endpoint` is `None`
    /// (row 5.1).
    AssignRoute {
        library: String,
        endpoint: Option<String>,
    },
    /// Load the candidate devices of `library` for the Library section's
    /// routes list (row 5.1, design D9).
    RouteDevices { library: String },
    /// Fill the Emby setup form and submit it (row 5.2).
    EmbySetup {
        server_url: String,
        username: String,
        password: SetupSecret,
    },
    /// Fill the Audiobookshelf setup form and submit it (row 5.2).
    AudiobookshelfSetup {
        server_url: String,
        api_key: SetupSecret,
    },
    /// Fill the Subsonic setup form and submit it (change
    /// `add-subsonic-service`, row 8.3).
    SubsonicSetup {
        server_url: String,
        username: String,
        password: SetupSecret,
    },
    /// Test the typed Emby setup against the Service without saving it (the
    /// page's Test button): the committed record, the worker, and the
    /// Owner signal are untouched.
    EmbySetupTest {
        server_url: String,
        username: String,
        password: SetupSecret,
    },
    /// Test the typed Audiobookshelf setup against the Service without
    /// saving it, as [`GuiSettingsCommand::EmbySetupTest`] does for Emby.
    AudiobookshelfSetupTest {
        server_url: String,
        api_key: SetupSecret,
    },
    /// Test the typed Subsonic setup against its server without saving it, as
    /// [`GuiSettingsCommand::EmbySetupTest`] does for Emby.
    SubsonicSetupTest {
        server_url: String,
        username: String,
        password: SetupSecret,
    },
    /// Run one Service action (row 5.2).
    ServiceAction { action: ServiceActionIntent },
    /// Turn a Service on or off from its Settings page (change
    /// `per-source-settings-pages`, design D4; row 5.1's toggle). The core
    /// persists the `[services]` flag and then starts or stops the Service's
    /// worker.
    SetServiceEnabled {
        service: mbv_config::Service,
        enabled: bool,
    },
    /// Cancel the named setup form (row 5.2).
    CancelSetup { service: GuiSetupService },
    /// Drop the named setup form's refusal when it names `field` (change
    /// `per-source-settings-pages`, design D11 *Timing*): the refused field's
    /// own keystroke clears it, and the core leaves a refusal that names
    /// another field standing.
    ClearSetupRefusal {
        service: GuiSetupService,
        field: String,
    },
    /// Run one Snapcast Service command (spec `gui-settings-screen`,
    /// `add-snapcast-service`): its setup form, its remove confirmation, and
    /// its play-here preference with the Snapclient overrides, as
    /// [`SnapcastSettingsCommand`] names them.
    Snapcast(SnapcastSettingsCommand),
    /// Start a feed add (row 5.3).
    FeedAdd {
        name: String,
        url: String,
        kind: FeedKind,
    },
    /// Edit a subscription, addressed by its URL (row 5.3).
    FeedEdit {
        url: String,
        name: String,
        kind: FeedKind,
    },
    /// Raise the remove confirmation for a subscription (row 5.3).
    FeedRemove { url: String },
    /// Capture a key press for a binding target (rows 5.4, design D6).
    KeysCapture { target: String, key: KeyEvent },
    /// Reset one action's binding to its declared default (row 5.4).
    KeysReset { action: String },
    /// Clear one prefix-namespace target (row 5.4).
    KeysClear { target: String },
    /// Reset the GUI's UI state (row 5.6, design D10).
    ResetUiState,
    /// Step one Panel row by `delta` through `App::apply_panel_setting` (`add-gui-pin-window`
    /// design D9). The window sends it while the window is not pinned.
    PanelStep {
        setting: mbv_ui_model::settings::SettingKey,
        delta: i32,
    },
    /// Save a Panel row's full candidate layout that the pinned window's host
    /// accepted, through `App::set_panel_config` (design D9 step 4).
    PanelSet {
        setting: mbv_ui_model::settings::SettingKey,
        config: PanelConfig,
    },
}

impl GuiCore {
    /// Apply one GUI Settings command (design D5): each variant runs through
    /// the shared `App` method for its intent, and a command built from a
    /// stale frame logs its receipt at debug level and changes nothing.
    pub fn apply_gui_settings_command(&mut self, command: GuiSettingsCommand) {
        tracing::debug!(
            name: "settings.command",
            target: "settings",
            command = ?command,
            "the GUI Settings screen sent a command"
        );
        // A `PanelSet` is a value the pinned host already accepted, so it saves
        // even when the Settings screen closed while the request was pending.
        if !matches!(
            command,
            GuiSettingsCommand::Open
                | GuiSettingsCommand::ResetUiState
                | GuiSettingsCommand::PanelSet { .. }
        ) && !self.gui_settings_is_open()
        {
            Self::log_ignored_gui_settings_command("stale", "the Settings screen is closed");
            return;
        }
        self.apply_gui_settings_request(command);
    }

    /// Run the one `App` action a received request names (design D5): every
    /// boundary-crossing variant has its own arm.
    fn apply_gui_settings_request(&mut self, command: GuiSettingsCommand) {
        match command {
            GuiSettingsCommand::Open => self.open_gui_settings(),
            GuiSettingsCommand::Close => self.close_gui_settings(),
            GuiSettingsCommand::SelectSection { section } => {
                self.select_gui_settings_section(section);
            }
            GuiSettingsCommand::Activate { setting } => self.apply_gui_settings_activate(setting),
            GuiSettingsCommand::SetValue { setting, value } => {
                self.apply_gui_settings_set_value(setting, &value);
            }
            GuiSettingsCommand::ApplyChoices { kind, selected } => {
                self.apply_gui_settings_choices(kind, &selected);
            }
            GuiSettingsCommand::AssignRoute { library, endpoint } => {
                self.apply_gui_settings_route(&library, endpoint);
            }
            GuiSettingsCommand::RouteDevices { library } => {
                self.apply_gui_settings_route_devices(&library);
            }
            GuiSettingsCommand::EmbySetup {
                server_url,
                username,
                password,
            } => self.apply_gui_settings_emby_setup(
                server_url,
                username,
                password.expose().to_string(),
            ),
            GuiSettingsCommand::AudiobookshelfSetup {
                server_url,
                api_key,
            } => self
                .apply_gui_settings_audiobookshelf_setup(server_url, api_key.expose().to_string()),
            GuiSettingsCommand::SubsonicSetup {
                server_url,
                username,
                password,
            } => self.apply_gui_settings_subsonic_setup(
                server_url,
                username,
                password.expose().to_string(),
            ),
            GuiSettingsCommand::EmbySetupTest {
                server_url,
                username,
                password,
            } => self.apply_gui_settings_emby_setup_test(&server_url, &username, password.expose()),
            GuiSettingsCommand::AudiobookshelfSetupTest {
                server_url,
                api_key,
            } => self.apply_gui_settings_audiobookshelf_setup_test(&server_url, api_key.expose()),
            GuiSettingsCommand::SubsonicSetupTest {
                server_url,
                username,
                password,
            } => self.apply_gui_settings_subsonic_setup_test(
                &server_url,
                &username,
                password.expose(),
            ),
            GuiSettingsCommand::ServiceAction { action } => {
                self.apply_gui_settings_service_action(action);
            }
            GuiSettingsCommand::SetServiceEnabled { service, enabled } => {
                self.app.set_service_enabled(service, enabled);
            }
            GuiSettingsCommand::CancelSetup { service } => {
                self.apply_gui_settings_cancel_setup(service);
            }
            GuiSettingsCommand::ClearSetupRefusal { service, field } => {
                self.apply_gui_settings_clear_setup_refusal(service, &field);
            }
            GuiSettingsCommand::Snapcast(command) => {
                self.apply_gui_settings_snapcast_command(command);
            }
            GuiSettingsCommand::FeedAdd { name, url, kind } => {
                self.apply_gui_settings_feed_add(&name, &url, kind);
            }
            GuiSettingsCommand::FeedEdit { url, name, kind } => {
                self.apply_gui_settings_feed_edit(&url, &name, kind);
            }
            GuiSettingsCommand::FeedRemove { url } => self.apply_gui_settings_feed_remove(&url),
            GuiSettingsCommand::KeysCapture { target, key } => {
                self.apply_gui_settings_keys_capture(&target, key);
            }
            GuiSettingsCommand::KeysReset { action } => self.apply_gui_settings_keys_reset(&action),
            GuiSettingsCommand::KeysClear { target } => self.apply_gui_settings_keys_clear(&target),
            GuiSettingsCommand::PanelStep { setting, delta } => {
                self.apply_gui_settings_panel_step(setting, delta);
            }
            GuiSettingsCommand::PanelSet { setting, config } => {
                self.apply_gui_settings_panel_set(setting, config);
            }
            // The reset's steps span the App and the core thread (design D10):
            // the GUI's tick host applies the whole reset through
            // `CoreThread::reset_gui_ui_state`, so the Client core's arm starts
            // it by running the App-owned steps in their order.
            GuiSettingsCommand::ResetUiState => self.reset_gui_ui_state(),
        }
    }
}
