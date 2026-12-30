//! The Settings screen's frame section (`add-gui-settings-screen` design D9):
//! the open section's identity, the sidebar's shown sections, and the content
//! of the section the user has open. The settings section's value is `None`
//! while the screen is closed, so the window mounts it only for a `Some` value.
//!
//! The content is a tagged union with one variant per section kind: the F2
//! rows, the Playback section with its Output priority card, Library, the five
//! Service pages, and Keys. No variant
//! carries a password, an API key, or any other Service credential.

pub mod feeds;
pub mod filesystem;
pub mod keys;
pub mod library;
pub mod rows;
pub mod services;

use crate::gui_core::{GuiCore, GuiSettingsSection as CoreSettingsSection};
use mbv_ui_model::output_priority::OutputPriorityCard;
use mbv_ui_model::settings::ServiceEntry;

use self::feeds::GuiSettingsFeed;
use self::filesystem::GuiSettingsFolder;
use self::keys::{GuiSettingsKeyRefusal, GuiSettingsKeyRow};
use self::library::{GuiSettingsLibraryIcon, GuiSettingsRoute, GuiSettingsRouteDevice};
use self::rows::GuiSettingRow;
use self::services::{GuiSettingsKosync, GuiSettingsSetup, GuiSettingsSnapcast, SavedSetup};

/// The Settings screen's section value (design D9). `None` while the screen is
/// closed.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSettingsFrame {
    /// The section the window shows.
    pub section: GuiSettingsSection,
    /// The sections the sidebar lists, in order (design D3): a section whose
    /// every row the GUI hides is absent, and the five Service pages follow
    /// the Services header they nest under — the header itself is not a slot;
    /// the sidebar paints it over the pages.
    pub sections: Vec<GuiSettingsSectionSlot>,
    /// The shown section's content.
    pub content: GuiSettingsContent,
}

impl GuiSettingsFrame {
    /// The section value the App's open Settings screen projects, `None` while
    /// the screen is closed (design D9).
    #[must_use]
    pub fn build(core: &GuiCore) -> Option<GuiSettingsFrame> {
        let state = core.gui_settings()?;
        Some(Self {
            section: state.section.into(),
            sections: CoreSettingsSection::shown_sections()
                .into_iter()
                .map(|section| GuiSettingsSectionSlot {
                    section: section.into(),
                    parent: section.parent_section().map(GuiSettingsSection::from),
                })
                .collect(),
            content: GuiSettingsContent::for_section(core, state.section),
        })
    }
}

/// One Settings section slot the sidebar paints (design D3): the section and
/// the section it nests under. The Services
/// group header is not a slot: the sidebar paints it itself, as a heading
/// the cursor and the press never reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiSettingsSectionSlot {
    /// The section.
    pub section: GuiSettingsSection,
    /// The section this row nests under in the sidebar, `None` for a
    /// top-level row: the five Service pages paint indented under the
    /// Services header (design D3).
    pub parent: Option<GuiSettingsSection>,
}

/// One Settings section (design D1, D3), in sidebar order. The wire names are
/// the section names the window content sends back in `selectSection`. The
/// `Services` variant is the group header's identity — the parent fact and
/// the wire name the sidebar paints — never an open section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiSettingsSection {
    /// The Services group header, never the open section.
    Services,
    ServiceEmby,
    ServiceAudiobookshelf,
    /// The Subsonic Service's own page (change `add-subsonic-service`, design
    /// D9).
    ServiceSubsonic,
    /// The Filesystem Service's own page (change `add-filesystem-service`,
    /// task 7.5).
    ServiceFilesystem,
    /// The OPDS catalog's own page (change `add-opds-ebook-reader`, design D3).
    ServiceOpds,
    ServiceFeeds,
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
}

impl From<CoreSettingsSection> for GuiSettingsSection {
    fn from(section: CoreSettingsSection) -> Self {
        match section {
            CoreSettingsSection::Services => Self::Services,
            CoreSettingsSection::ServiceEmby => Self::ServiceEmby,
            CoreSettingsSection::ServiceAudiobookshelf => Self::ServiceAudiobookshelf,
            CoreSettingsSection::ServiceSubsonic => Self::ServiceSubsonic,
            CoreSettingsSection::ServiceFilesystem => Self::ServiceFilesystem,
            CoreSettingsSection::ServiceOpds => Self::ServiceOpds,
            CoreSettingsSection::ServiceFeeds => Self::ServiceFeeds,
            CoreSettingsSection::ServiceSnapcast => Self::ServiceSnapcast,
            CoreSettingsSection::Playback => Self::Playback,
            CoreSettingsSection::Display => Self::Display,
            CoreSettingsSection::Panel => Self::Panel,
            CoreSettingsSection::Session => Self::Session,
            CoreSettingsSection::Library => Self::Library,
            CoreSettingsSection::Queue => Self::Queue,
            CoreSettingsSection::Mpv => Self::Mpv,
            CoreSettingsSection::Actions => Self::Actions,
            CoreSettingsSection::Keys => Self::Keys,
        }
    }
}

impl From<GuiSettingsSection> for CoreSettingsSection {
    fn from(section: GuiSettingsSection) -> Self {
        match section {
            GuiSettingsSection::Services => Self::Services,
            GuiSettingsSection::ServiceEmby => Self::ServiceEmby,
            GuiSettingsSection::ServiceAudiobookshelf => Self::ServiceAudiobookshelf,
            GuiSettingsSection::ServiceSubsonic => Self::ServiceSubsonic,
            GuiSettingsSection::ServiceFilesystem => Self::ServiceFilesystem,
            GuiSettingsSection::ServiceOpds => Self::ServiceOpds,
            GuiSettingsSection::ServiceFeeds => Self::ServiceFeeds,
            GuiSettingsSection::ServiceSnapcast => Self::ServiceSnapcast,
            GuiSettingsSection::Playback => Self::Playback,
            GuiSettingsSection::Display => Self::Display,
            GuiSettingsSection::Panel => Self::Panel,
            GuiSettingsSection::Session => Self::Session,
            GuiSettingsSection::Library => Self::Library,
            GuiSettingsSection::Queue => Self::Queue,
            GuiSettingsSection::Mpv => Self::Mpv,
            GuiSettingsSection::Actions => Self::Actions,
            GuiSettingsSection::Keys => Self::Keys,
        }
    }
}

/// The shown section's content (design D9): one variant per kind of section.
/// Each Service has a page of its own, which carries that Service's state,
/// enabled flag, and setup facts (change `per-source-settings-pages`, design
/// D5).
#[derive(Debug, Clone, PartialEq)]
pub enum GuiSettingsContent {
    /// The F2 rows of a settings page (Display, Session, Queue, Mpv, Actions).
    Rows { rows: Vec<GuiSettingRow> },
    /// The Playback section (design D8 of `output-priority`): its F2 rows,
    /// then the Output priority card the section paints after them. The card
    /// merges the saved ranking with the local Owner's newest state, so a row
    /// carries the present or off fact when that state names its device.
    Playback {
        rows: Vec<GuiSettingRow>,
        output_priority: OutputPriorityCard,
    },
    /// The Library section: its choice rows, the routable libraries, the
    /// selected library, that library's candidate devices (design D9), and the
    /// presented libraries with their icons (`add-miniview-navigation-rail`
    /// design D6).
    Library {
        rows: Vec<GuiSettingRow>,
        routes: Option<Vec<GuiSettingsRoute>>,
        selected: Option<String>,
        devices: Option<Vec<GuiSettingsRouteDevice>>,
        icons: Vec<GuiSettingsLibraryIcon>,
    },
    /// The Emby page (design D5): the Service's state, its connection form's
    /// facts, and its enabled flag. The form never carries a
    /// password.
    ServiceEmby {
        state: String,
        setup: GuiSettingsSetup,
    },
    /// The Audiobookshelf page, as [`Self::ServiceEmby`] is for Emby.
    ServiceAudiobookshelf {
        state: String,
        setup: GuiSettingsSetup,
    },
    /// The Subsonic page, as [`Self::ServiceEmby`] is for Emby (change
    /// `add-subsonic-service`, design D9). The form never carries a password.
    ServiceSubsonic {
        state: String,
        setup: GuiSettingsSetup,
    },
    /// The Filesystem page (change `add-filesystem-service`, task 7.5, design
    /// D2, D3): the Service's state, its enabled flag, the folder list with
    /// each folder's readable fact, and the Library layout in force. The page
    /// carries no connection form and no credential.
    ServiceFilesystem {
        state: String,
        folders: Vec<GuiSettingsFolder>,
        enabled: bool,
        layout: String,
        name: Option<String>,
    },
    /// The OPDS page (change `add-opds-ebook-reader`, design D3): the
    /// catalog's state, its connection form's facts, and whether its server
    /// answers `KOSync`. The form never carries a password, and the typed one
    /// stays in the window and the core.
    ServiceOpds {
        state: String,
        setup: GuiSettingsSetup,
        kosync: GuiSettingsKosync,
    },
    /// The Feeds page (design D5): the Service's state, the feed
    /// subscriptions, whether an add is in flight, and the Service's enabled
    /// flag, which the page's paint and refusal read (design D8).
    ServiceFeeds {
        state: String,
        subscriptions: Vec<GuiSettingsFeed>,
        adding: bool,
        enabled: bool,
    },
    /// The Snapcast page (design D5): the Snapcast Service's card's facts.
    /// Boxed: the card's facts are the section's largest payload, and the
    /// enum rides every Settings frame.
    ServiceSnapcast { snapcast: Box<GuiSettingsSnapcast> },
    /// The prefix chord, the `AllClients` actions, and the last refusal.
    Keys {
        prefix: Option<String>,
        rows: Vec<GuiSettingsKeyRow>,
        refusal: Option<GuiSettingsKeyRefusal>,
    },
}

/// The connection form's facts of a section that carries no such form.
static EMPTY_SETUP: GuiSettingsSetup = GuiSettingsSetup {
    enabled: false,
    committed_server_url: String::new(),
    committed_username: String::new(),
    saved_setup: SavedSetup::None,
    saved: 0,
    attempt: crate::gui_core::GuiSetupAttempt::Idle,
    refusal: None,
    layout: String::new(),
};

impl GuiSettingsContent {
    /// The Emby page's connection form's facts, or an empty stand-in for a
    /// section that carries none: it is not enabled, its committed values are
    /// empty, and its form is not busy.
    #[must_use]
    pub fn emby_setup(&self) -> &GuiSettingsSetup {
        match self {
            Self::ServiceEmby { setup, .. } => setup,
            _ => &EMPTY_SETUP,
        }
    }

    /// The Audiobookshelf page's connection form's facts, as
    /// [`Self::emby_setup`] is for Emby.
    #[must_use]
    pub fn audiobookshelf_setup(&self) -> &GuiSettingsSetup {
        match self {
            Self::ServiceAudiobookshelf { setup, .. } => setup,
            _ => &EMPTY_SETUP,
        }
    }

    /// The Subsonic page's connection form's facts, as
    /// [`Self::emby_setup`] is for Emby.
    #[must_use]
    pub fn subsonic_setup(&self) -> &GuiSettingsSetup {
        match self {
            Self::ServiceSubsonic { setup, .. } => setup,
            _ => &EMPTY_SETUP,
        }
    }

    /// The OPDS page's connection form's facts (change
    /// `add-opds-ebook-reader`, design D3), as [`Self::emby_setup`] is for
    /// Emby.
    #[must_use]
    pub fn opds_setup(&self) -> &GuiSettingsSetup {
        match self {
            Self::ServiceOpds { setup, .. } => setup,
            _ => &EMPTY_SETUP,
        }
    }

    /// The OPDS page's `KOSync` indicator, or the unavailable fact for a
    /// section that paints none.
    #[must_use]
    pub fn opds_kosync(&self) -> GuiSettingsKosync {
        match self {
            Self::ServiceOpds { kosync, .. } => *kosync,
            _ => GuiSettingsKosync::Unavailable,
        }
    }

    /// Whether the OPDS page paints its `KOSync` indicator (change
    /// `add-opds-ebook-reader`, design D3): the page reports a detected answer
    /// while the catalog is Ready, because only a committed connection is
    /// probed.
    #[must_use]
    pub fn opds_ready(&self) -> bool {
        match self {
            Self::ServiceOpds { state, .. } => {
                state == mbv_core::service_runtime::ServiceState::Ready.label()
            }
            _ => false,
        }
    }

    /// The Snapcast page's card's facts, or an empty stand-in for a section
    /// that carries none: no saved setup, no typed values.
    #[must_use]
    pub fn snapcast(&self) -> &GuiSettingsSnapcast {
        static EMPTY: GuiSettingsSnapcast = GuiSettingsSnapcast {
            state: String::new(),
            enabled: false,
            host: None,
            port: None,
            play_here: false,
            snapclient_host: None,
            snapclient_port: None,
            snapclient_player: mbv_config::Player::Pulse,
            snapclient_mixer: None,
            snapclient_soundcard: None,
            snapclient_latency_ms: None,
            tls: false,
            saved: 0,
            setup: self::services::GuiSettingsSnapcastSetup {
                host: String::new(),
                port: String::new(),
                ca_file: String::new(),
                cert_file: String::new(),
                key_file: String::new(),
                committed: [const { String::new() }; 11],
                attempt: crate::gui_core::GuiSetupAttempt::Idle,
                refusal: None,
            },
        };
        match self {
            Self::ServiceSnapcast { snapcast } => snapcast,
            _ => &EMPTY,
        }
    }

    /// The content the section shows (design D9). The F2 pages carry their
    /// rows; the sections with their own data carry theirs. Each Service page carries
    /// its own Service's facts (design D5). The Services header never opens
    /// (the core refuses it), so its arm shares the rows arm.
    fn for_section(core: &GuiCore, section: CoreSettingsSection) -> Self {
        match section {
            CoreSettingsSection::ServiceEmby => Self::service_emby(core),
            CoreSettingsSection::ServiceAudiobookshelf => Self::service_audiobookshelf(core),
            CoreSettingsSection::ServiceSubsonic => Self::service_subsonic(core),
            CoreSettingsSection::ServiceFilesystem => Self::service_filesystem(core),
            CoreSettingsSection::ServiceOpds => Self::service_opds(core),
            CoreSettingsSection::ServiceFeeds => Self::service_feeds(core),
            CoreSettingsSection::ServiceSnapcast => Self::service_snapcast(core),
            CoreSettingsSection::Playback => Self::playback(core),
            CoreSettingsSection::Library => Self::library(core),
            CoreSettingsSection::Keys => Self::keys(core),
            CoreSettingsSection::Services
            | CoreSettingsSection::Display
            | CoreSettingsSection::Panel
            | CoreSettingsSection::Session
            | CoreSettingsSection::Queue
            | CoreSettingsSection::Mpv
            | CoreSettingsSection::Actions => Self::Rows {
                rows: core
                    .gui_settings_rows()
                    .iter()
                    .map(GuiSettingRow::from)
                    .collect(),
            },
        }
    }

    /// The Playback section's content (design D8 of `output-priority`): the F2
    /// rows the section lists before its cards, then the Output priority card.
    fn playback(core: &GuiCore) -> Self {
        Self::Playback {
            rows: core
                .gui_settings_rows()
                .iter()
                .map(GuiSettingRow::from)
                .collect(),
            output_priority: core.app().output_priority_card(),
        }
    }

    /// The Library section's content (design D9, design D6 of
    /// `add-miniview-navigation-rail`): the choice rows, the routable
    /// libraries, the selected library, its candidate devices, and the
    /// presented libraries with their icons.
    fn library(core: &GuiCore) -> Self {
        let projection = core.gui_settings_library();
        Self::Library {
            rows: projection.rows.iter().map(GuiSettingRow::from).collect(),
            routes: projection
                .routes
                .as_ref()
                .map(|routes| routes.iter().map(GuiSettingsRoute::from).collect()),
            selected: projection.selected.clone(),
            devices: projection
                .devices
                .as_ref()
                .map(|devices| devices.iter().map(GuiSettingsRouteDevice::from).collect()),
            icons: projection.icons.iter().map(Into::into).collect(),
        }
    }

    /// The Emby page's content (design D5): the Service's state, its
    /// connection form's facts, and the enabled flag the form's paint and
    /// refusal read.
    fn service_emby(core: &GuiCore) -> Self {
        let row = core.gui_settings_service(ServiceEntry::Emby);
        Self::ServiceEmby {
            state: row.state.to_owned(),
            setup: GuiSettingsSetup::page(&core.gui_settings_emby_setup(), row.enabled),
        }
    }

    /// The Audiobookshelf page's content, as [`Self::service_emby`] is for
    /// Emby.
    fn service_audiobookshelf(core: &GuiCore) -> Self {
        let row = core.gui_settings_service(ServiceEntry::Audiobookshelf);
        Self::ServiceAudiobookshelf {
            state: row.state.to_owned(),
            setup: GuiSettingsSetup::page(&core.gui_settings_audiobookshelf_setup(), row.enabled),
        }
    }

    /// The Subsonic page's content, as [`Self::service_emby`] is for Emby
    /// (change `add-subsonic-service`, design D9).
    fn service_subsonic(core: &GuiCore) -> Self {
        let row = core.gui_settings_service(ServiceEntry::Subsonic);
        Self::ServiceSubsonic {
            state: row.state.to_owned(),
            setup: GuiSettingsSetup::page(&core.gui_settings_subsonic_setup(), row.enabled),
        }
    }

    /// The Filesystem page's content (change `add-filesystem-service`, task
    /// 7.5): the Service's state, its enabled flag, the folder list, and the
    /// Library layout in force.
    fn service_filesystem(core: &GuiCore) -> Self {
        let projection = core.gui_settings_filesystem();
        Self::ServiceFilesystem {
            state: projection.state.to_owned(),
            folders: projection
                .folders
                .iter()
                .map(GuiSettingsFolder::from)
                .collect(),
            enabled: projection.enabled,
            layout: projection.layout.to_owned(),
            name: projection.name,
        }
    }

    /// The OPDS page's content (change `add-opds-ebook-reader`, design D3), as
    /// [`Self::service_subsonic`] is for Subsonic, with the catalog's `KOSync`
    /// answer beside its state.
    fn service_opds(core: &GuiCore) -> Self {
        let projection = core.gui_settings_opds();
        Self::ServiceOpds {
            state: projection.state.to_owned(),
            setup: GuiSettingsSetup::page(&projection.setup, projection.enabled),
            kosync: projection.kosync.into(),
        }
    }

    /// The Feeds page's content (design D5): the Service's state, the
    /// subscriptions, the add in flight, and the Service's enabled flag, as
    /// [`Self::service_emby`] reads its own flag.
    fn service_feeds(core: &GuiCore) -> Self {
        let projection = core.gui_settings_feeds();
        let row = core.gui_settings_service(ServiceEntry::Feeds);
        Self::ServiceFeeds {
            state: row.state.to_owned(),
            subscriptions: projection
                .subscriptions
                .iter()
                .map(GuiSettingsFeed::from)
                .collect(),
            adding: projection.adding,
            enabled: row.enabled,
        }
    }

    /// The Snapcast page's content (design D5): the card's facts the page
    /// paints.
    fn service_snapcast(core: &GuiCore) -> Self {
        Self::ServiceSnapcast {
            snapcast: Box::new(GuiSettingsSnapcast::from(&core.gui_settings_snapcast())),
        }
    }

    /// The Keys section's content (design D9).
    fn keys(core: &GuiCore) -> Self {
        let projection = core.gui_settings_keys();
        Self::Keys {
            prefix: projection.prefix.clone(),
            rows: projection
                .rows
                .iter()
                .map(GuiSettingsKeyRow::from)
                .collect(),
            refusal: projection.refusal.as_ref().map(GuiSettingsKeyRefusal::from),
        }
    }
}
