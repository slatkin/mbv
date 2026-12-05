//! The GUI Settings screen's Client-core state (`add-gui-settings-screen`
//! design D2, D3): whether the screen is open, the section it shows, the
//! sections the sidebar lists, and the open actions' toggle rule. The window
//! content owns the screen's interaction state (design D1, ADR 0037); this is
//! the core half the drain (`App::pending_overlay`'s GUI half) drives and the
//! frame projects. The TUI Client never sets any of it — its Settings sidebar
//! keeps its own shell state.
//!
//! The bridge's half lives in the children: `command` holds the semantic
//! requests the window content sends (design D5), and `projection` the
//! section content the frame carries (design D9).

mod command;
mod feeds;
mod keys;
mod projection;
mod reset;
mod sections;
mod services;
mod sessions;
mod snapcast;

pub use self::command::{GuiSettingsCommand, GuiSetupService, SetupSecret};
pub(crate) use self::projection::snapcast_state_label;
pub use self::projection::{
    GuiSettingsChoiceProjection, GuiSettingsFeedProjection, GuiSettingsFeedsProjection,
    GuiSettingsKeyRefusalProjection, GuiSettingsKeyRowProjection, GuiSettingsKeysProjection,
    GuiSettingsLibraryProjection, GuiSettingsRouteDeviceProjection, GuiSettingsRouteProjection,
    GuiSettingsRowKind, GuiSettingsRowProjection, GuiSettingsServiceProjection,
    GuiSettingsSetupProjection, GuiSettingsSnapcastProjection, GuiSettingsSnapcastSetupProjection,
};
pub(crate) use self::sections::is_gui_panel_row;
pub use self::snapcast::SnapcastSettingsCommand;

use mbv_ui_model::context_menu::MultiSelectKind;
use mbv_ui_model::settings::{
    PANEL_SETTING_KEYS, SETTING_SECTIONS, SettingKey, SettingScope, SettingsDestination,
};

use crate::gui_core::GuiCore;

/// The one Settings screen's sections (design D1, D3): the Services group
/// header, the four Service pages nested under it, and the closed list in the
/// spec's sidebar order. `Sessions` is the GUI's own sidebar section; the rest map
/// one-to-one onto the F2 sections of `SETTING_SECTIONS` by name, with the
/// TUI's `Panel` page absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiSettingsSection {
    /// The Services group header (design D1): the sidebar paints it as a
    /// non-selectable heading over the four Service pages, and it is never
    /// the open section.
    Services,
    /// The Emby Service's own page, nested under the Services header.
    ServiceEmby,
    /// The Audiobookshelf Service's own page, as `ServiceEmby` is for Emby.
    ServiceAudiobookshelf,
    /// The Feeds Service's own page: the subscription management the Feeds
    /// section used to paint top-level.
    ServiceFeeds,
    /// The Snapcast Service's own page: the snapcast section the top bar's
    /// route used to take, nested under the Services header.
    ServiceSnapcast,
    Playback,
    Display,
    Panel,
    Session,
    Library,
    Queue,
    Mpv,
    Actions,
    Keys,
    Sessions,
}

impl GuiSettingsSection {
    /// The closed sidebar order (the spec's sidebar-list requirement), with
    /// the four Service pages absent: they nest under the Services header
    /// (design D3) and [`Self::shown_sections`] places them there.
    pub const ALL: [GuiSettingsSection; 11] = [
        Self::Services,
        Self::Playback,
        Self::Display,
        Self::Panel,
        Self::Session,
        Self::Library,
        Self::Queue,
        Self::Mpv,
        Self::Actions,
        Self::Keys,
        Self::Sessions,
    ];

    /// The four Service pages in sidebar order (design D3, the spec's *The
    /// sidebar groups the Service pages under Services*): the children the
    /// Services header groups.
    pub const SERVICE_PAGES: [GuiSettingsSection; 4] = [
        Self::ServiceEmby,
        Self::ServiceAudiobookshelf,
        Self::ServiceFeeds,
        Self::ServiceSnapcast,
    ];

    /// The `SETTING_SECTIONS` entry the section draws its F2 rows from.
    /// `Sessions` carries no F2 rows: its content is the playback-target
    /// chooser (design D3). `Panel` carries none either: its `SETTING_SECTIONS`
    /// entry is the TUI navigation key, so its rows come from
    /// `PANEL_SETTING_KEYS` in `shown_rows`. The four Service pages carry none
    /// either: each one's content is its Service's own, never a row list.
    fn setting_section(self) -> Option<&'static str> {
        match self {
            Self::Playback => Some("Playback"),
            Self::Display => Some("Display"),
            Self::Session => Some("Session"),
            Self::Library => Some("Library"),
            Self::Queue => Some("Queue"),
            Self::Mpv => Some("Mpv"),
            Self::Actions => Some("Actions"),
            Self::Keys => Some("Keys"),
            Self::Panel
            | Self::Sessions
            | Self::Services
            | Self::ServiceEmby
            | Self::ServiceAudiobookshelf
            | Self::ServiceFeeds
            | Self::ServiceSnapcast => None,
        }
    }

    /// The F2 rows the section shows (design D4): the `SETTING_SECTIONS` rows
    /// of the section's name, filtered to the keys whose scope is
    /// `AllClients`. `Panel` shows the `PANEL_SETTING_KEYS` rows under the same
    /// scope filter. Empty for `Sessions`.
    #[must_use]
    pub fn shown_rows(self) -> Vec<SettingKey> {
        if self == Self::Panel {
            return PANEL_SETTING_KEYS
                .into_iter()
                .filter(|key| key.scope() == SettingScope::AllClients)
                .collect();
        }
        let Some(name) = self.setting_section() else {
            return Vec::new();
        };
        SETTING_SECTIONS
            .iter()
            .find(|(section, _)| *section == name)
            .map(|(_, keys)| {
                keys.iter()
                    .copied()
                    .filter(|key| key.scope() == SettingScope::AllClients)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The sections the sidebar lists (design D3): the closed top-level order
    /// without the Services header — the sidebar paints it itself, over the
    /// four Service pages — without a section whose every F2 row the GUI
    /// hides, and with the four Service pages placed directly after the
    /// header they nest under.
    #[must_use]
    pub fn shown_sections() -> Vec<Self> {
        let mut shown = Vec::new();
        for section in Self::ALL {
            if section == Self::Services {
                shown.extend(Self::SERVICE_PAGES);
                continue;
            }
            if !matches!(section, Self::Sessions) && section.shown_rows().is_empty() {
                continue;
            }
            shown.push(section);
        }
        shown
    }

    /// The section this one nests under in the sidebar (design D3), or `None`
    /// for a top-level section: the four Service pages sit under the Services
    /// header. [`Self::SERVICE_PAGES`] is the one list of them.
    #[must_use]
    pub fn parent_section(self) -> Option<Self> {
        Self::SERVICE_PAGES
            .contains(&self)
            .then_some(Self::Services)
    }

    /// Whether the section is selectable (design D8): every Service page is,
    /// and the Services header is not a section — the sidebar paints it as a
    /// heading that takes no press and carries no cursor. The
    /// Snapcast page no longer waits for a saved setup — its connection
    /// fields paint inactive instead — so no page greys itself in the
    /// sidebar. The match is exhaustive so a new section states its answer.
    #[must_use]
    pub fn enabled(self) -> bool {
        match self {
            Self::ServiceEmby
            | Self::ServiceAudiobookshelf
            | Self::ServiceFeeds
            | Self::ServiceSnapcast
            | Self::Playback
            | Self::Display
            | Self::Panel
            | Self::Session
            | Self::Library
            | Self::Queue
            | Self::Mpv
            | Self::Actions
            | Self::Keys
            | Self::Sessions => true,
            Self::Services => false,
        }
    }
}

/// The open actions' groups (`add-gui-settings-screen` design D2): the
/// sections one open action's toggle rule compares. `F2` is the group the
/// `settings_open` action toggles — every section except `Sessions` (the
/// spec's open-action rule).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiSettingsGroup {
    F2,
    Sessions,
}

impl GuiSettingsGroup {
    /// The section the group's open action opens at when the screen is
    /// closed: `settings_open` at the Services group's first page (Emby),
    /// the other at its own section (the spec's open-action requirement).
    #[must_use]
    pub fn section(self) -> GuiSettingsSection {
        match self {
            Self::F2 => GuiSettingsSection::ServiceEmby,
            Self::Sessions => GuiSettingsSection::Sessions,
        }
    }

    /// Whether the shown section belongs to the group — the "same group
    /// closes" half of the toggle rule (design D2).
    #[must_use]
    pub fn contains(self, section: GuiSettingsSection) -> bool {
        match self {
            Self::F2 => section != GuiSettingsSection::Sessions,
            Self::Sessions => section == GuiSettingsSection::Sessions,
        }
    }
}

/// The open Settings screen's core state (design D2, D9): the section it
/// shows and the section data the frame reads. The window content owns the
/// screen's interaction state (design D1, ADR 0037); everything here is the
/// core's half, and the caches clear when the screen closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsState {
    /// The section the screen shows.
    pub section: GuiSettingsSection,
    /// The loaded choice lists, one entry per kind the sections opened so far
    /// asked for (design D9). A row whose kind is absent paints no choices
    /// yet.
    pub choices: Vec<(MultiSelectKind, Vec<GuiSettingsChoiceProjection>)>,
    /// The Library section's loaded route rows (design D9), `None` until its
    /// fetch lands and after it fails.
    pub routes: Option<Vec<GuiSettingsRouteProjection>>,
    /// The library the Library section selected, as the lowercased name
    /// `routeDevices` carried (design D9), `None` before the first selection.
    pub route_selection: Option<String>,
    /// The selected library's candidate devices (design D9), `None` until a
    /// `routeDevices` fetch for the selection lands and after one fails.
    pub route_devices: Option<Vec<GuiSettingsRouteDeviceProjection>>,
    /// The last refused Keys edit (design D9): the action's id and the refusal
    /// text, kept until an accepted edit replaces it or the screen closes.
    pub refusal: Option<GuiSettingsKeyRefusalProjection>,
}

impl GuiSettingsState {
    /// The state an open at `section` starts from: no section load has landed
    /// yet.
    fn at(section: GuiSettingsSection) -> Self {
        Self {
            section,
            choices: Vec::new(),
            routes: None,
            route_selection: None,
            route_devices: None,
            refusal: None,
        }
    }

    /// The loaded choices of `kind`, `None` while the list has not loaded
    /// (design D9).
    #[must_use]
    pub fn choices(&self, kind: MultiSelectKind) -> Option<&[GuiSettingsChoiceProjection]> {
        self.choices
            .iter()
            .find(|(loaded, _)| *loaded == kind)
            .map(|(_, choices)| choices.as_slice())
    }

    /// Store one loaded choice list, replacing an earlier load of the same
    /// kind.
    fn set_choices(&mut self, kind: MultiSelectKind, choices: Vec<GuiSettingsChoiceProjection>) {
        match self.choices.iter_mut().find(|(loaded, _)| *loaded == kind) {
            Some((_, stored)) => *stored = choices,
            None => self.choices.push((kind, choices)),
        }
    }
}

impl GuiCore {
    /// Mount the two setup pages' form facts: the form facts load from the
    /// committed setup when the section is shown, so the fields show the
    /// saved values and a Service's draft starts from them. Every other
    /// section leaves the forms alone.
    fn ensure_services_setup_forms(&mut self, section: GuiSettingsSection) {
        if matches!(
            section,
            GuiSettingsSection::ServiceEmby | GuiSettingsSection::ServiceAudiobookshelf
        ) {
            self.app.ensure_services_setup_forms();
        }
    }

    /// The open Settings screen's state, `None` while the screen is closed
    /// (design D2). A caller borrows the state; it is not cloned (design D10).
    #[must_use]
    pub fn gui_settings(&self) -> Option<&GuiSettingsState> {
        self.gui.settings_screen.as_ref()
    }

    /// Whether the Settings screen is open (design D2): the fact the router
    /// snapshot's queue-scoped gates read and the core's focus sync mirrors.
    #[must_use]
    pub fn gui_settings_is_open(&self) -> bool {
        self.gui.settings_screen.is_some()
    }

    /// The Settings destination the core's openers recorded (design D2):
    /// the `OpenSidebar(Settings)` drain arm reads it to pick the section.
    /// The TUI shell reads the same field for its own sidebar.
    #[must_use]
    pub fn gui_settings_destination(&self) -> SettingsDestination {
        self.app.settings_destination()
    }

    /// The `open` command's rule (design D5, design D11 *Mouse-centric*):
    /// open the screen exactly as `settings_open` opens a closed one — at
    /// the Services group's first page — and change nothing while it shows.
    /// The top bar's Settings
    /// control sends `close` while the screen shows, so this arm never has to
    /// move a screen the pointer can already see.
    pub fn open_gui_settings(&mut self) {
        if self.gui_settings_is_open() {
            Self::log_ignored_gui_settings_command("open", "the Settings screen is open");
        } else {
            self.open_gui_settings_at(GuiSettingsGroup::F2.section());
        }
    }

    /// The toggle rule of design D2: with the screen closed, open it at the
    /// group's section; with the screen showing a section of the same group,
    /// close it; otherwise show the group's section and stay open.
    pub(crate) fn toggle_gui_settings(&mut self, group: GuiSettingsGroup) {
        match self.gui.settings_screen.as_ref() {
            Some(state) if group.contains(state.section) => self.close_gui_settings(),
            Some(_) => self.show_gui_settings_section(group.section()),
            None => self.open_gui_settings_at(group.section()),
        }
    }

    /// Open the screen at `section` (design D2): the `OpenSidebar(Settings)`
    /// drain arm's open, and the open half of the toggle rule. The Services
    /// header is never a section the screen shows, so a stale frame's open at
    /// it changes nothing. The section's load starts here (design D9).
    pub fn open_gui_settings_at(&mut self, section: GuiSettingsSection) {
        if section == GuiSettingsSection::Services {
            Self::log_ignored_gui_settings_command(
                "open",
                "the Services group header is not a section",
            );
            return;
        }
        // The Settings and Playlists screens never show together, so opening
        // Settings closes the Playlists screen.
        self.close_gui_playlists();
        self.gui.settings_screen = Some(GuiSettingsState::at(section));
        self.ensure_services_setup_forms(section);
        self.load_gui_settings_section(section);
    }

    /// Close the screen (design D2): the state clears — the section caches
    /// with it (design D9) — and the core's focus sync pops
    /// `ComponentId::Overlay(OverlayId::Settings)` so the Panel focus returns.
    pub fn close_gui_settings(&mut self) {
        self.gui.settings_screen = None;
    }

    /// The Settings steps an overlay request names (design D2, D5): the TUI
    /// Client and the GUI Client both apply their pending shell request here,
    /// so one entry owns the F2 and F3 toggles and the open. The open maps the
    /// `settings_destination` the App recorded to a section, because the
    /// request names a sidebar and the screen names a section.
    pub fn apply_gui_settings_overlay(&mut self, request: &mbv_ui_model::overlay::OverlayRequest) {
        use mbv_ui_model::overlay::{OverlayRequest, SidebarId};

        match request {
            OverlayRequest::OpenSidebar(SidebarId::Settings) => {
                // The captured destination is right for a TUI key and its
                // section rows; this entry is the GUI's, and the Panel page is
                // TUI state (design D4), so every destination opens Services
                // except Keys.
                let section = match self.gui_settings_destination() {
                    mbv_ui_model::settings::SettingsDestination::Keys => GuiSettingsSection::Keys,
                    mbv_ui_model::settings::SettingsDestination::Services
                    | mbv_ui_model::settings::SettingsDestination::Main
                    | mbv_ui_model::settings::SettingsDestination::Panel => {
                        GuiSettingsSection::ServiceEmby
                    }
                };
                self.open_gui_settings_at(section);
            }
            OverlayRequest::ToggleSidebar(SidebarId::Settings) => {
                self.toggle_gui_settings(GuiSettingsGroup::F2);
            }
            OverlayRequest::ToggleSidebar(SidebarId::Sessions) => {
                self.toggle_gui_settings(GuiSettingsGroup::Sessions);
            }
            // Every other request is a shell or TUI overlay the GUI Client does
            // not paint, so this entry has no step for it: the GUI's Settings
            // surface owns only the F2 and F3 toggles and the open. Each is
            // named, so a new variant is a compile error here, and it never
            // falls into a silent no-op by accident.
            OverlayRequest::OpenSidebar(_)
            | OverlayRequest::DismissSidebar(_)
            | OverlayRequest::ToggleSidebar(_)
            | OverlayRequest::Confirm(_)
            | OverlayRequest::DaemonLost(_)
            | OverlayRequest::SavePlaylist(_)
            | OverlayRequest::ContextMenu(_)
            | OverlayRequest::DismissContextMenu
            | OverlayRequest::OpenMultiselect(_)
            | OverlayRequest::OpenLibraryRoutes
            | OverlayRequest::OpenFeedsManage
            | OverlayRequest::DismissConfirm
            | OverlayRequest::DismissDaemonLost
            | OverlayRequest::DismissSavePlaylist => {}
        }
    }

    /// Show a section of the open screen and start its load (design D5's
    /// `selectSection`, design D9). A command whose screen is closed changes
    /// nothing: the frame it rode is stale.
    fn select_gui_settings_section(&mut self, section: GuiSettingsSection) {
        if self.gui_settings_is_open() {
            self.show_gui_settings_section(section);
        } else {
            Self::log_ignored_gui_settings_command(
                "selectSection",
                "the Settings screen is closed",
            );
        }
    }

    /// Switch the open screen to `section`, keeping the caches the screen owns
    /// and starting the new section's load (design D9). The Services header
    /// is never a section the screen shows, so a stale frame's command for it
    /// changes nothing.
    fn show_gui_settings_section(&mut self, section: GuiSettingsSection) {
        if section == GuiSettingsSection::Services {
            Self::log_ignored_gui_settings_command(
                "selectSection",
                "the Services group header is not a section",
            );
            return;
        }
        if let Some(state) = self.gui.settings_screen.as_mut() {
            state.section = section;
        }
        self.ensure_services_setup_forms(section);
        self.load_gui_settings_section(section);
    }

    /// The UI-reset counter the frame carries (design D10): the front end
    /// resets its interaction stores when the value changes. Row 5.6 raises
    /// it.
    #[must_use]
    pub fn gui_ui_reset_epoch(&self) -> u64 {
        self.gui.ui_reset_epoch
    }

    /// Log the Settings command whose frame is stale: the screen it addresses
    /// is closed, so the command changes nothing.
    fn log_ignored_gui_settings_command(command: &str, reason: impl std::fmt::Display) {
        tracing::debug!(
            name: "settings.command.ignored",
            target: "settings",
            command,
            reason = %reason,
            "the Settings command changed nothing"
        );
    }
}
