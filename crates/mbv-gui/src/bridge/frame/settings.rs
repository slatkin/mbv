//! The Settings screen's frame section (`add-gui-settings-screen` design D9):
//! the open section's identity, the sidebar's shown sections, and the content
//! of the section the user has open. The settings section's value is `None`
//! while the screen is closed, so the window mounts it only for a `Some` value.
//!
//! The content is a tagged union with one variant per section kind: the F2
//! rows, Library, the Sources overview, the four Service pages, Keys, and
//! Sessions. No variant carries a password, an API key, or any other Service
//! credential.

pub mod feeds;
pub mod keys;
pub mod library;
pub mod rows;
pub mod services;
pub mod sessions;

use crate::gui_core::{GuiCore, GuiSettingsSection as CoreSettingsSection};
use mbv_client_core::QueuePlaybackProjection;
use mbv_ui_model::settings::ServiceEntry;

use self::feeds::GuiSettingsFeed;
use self::keys::{GuiSettingsKeyRefusal, GuiSettingsKeyRow};
use self::library::{GuiSettingsRoute, GuiSettingsRouteDevice};
use self::rows::GuiSettingRow;
use self::services::{GuiSettingsService, GuiSettingsSetup, GuiSettingsSnapcast};
use crate::bridge::frame::playback::GuiTargetChoice;

/// The Settings screen's section value (design D9). `None` while the screen is
/// closed.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSettingsFrame {
    /// The section the window shows.
    pub section: GuiSettingsSection,
    /// The sections the sidebar lists, in order (design D3): a section whose
    /// every row the GUI hides is absent, and the four Service pages follow
    /// the Sources overview they nest under.
    pub sections: Vec<GuiSettingsSectionSlot>,
    /// The shown section's content.
    pub content: GuiSettingsContent,
}

impl GuiSettingsFrame {
    /// The section value the App's open Settings screen projects, `None` while
    /// the screen is closed (design D9). The Sessions section reads the
    /// playback projection the same tick already read, so the Settings
    /// chooser's targets and the header's chooser targets are one read.
    #[must_use]
    pub fn build(core: &GuiCore, playback: &QueuePlaybackProjection) -> Option<GuiSettingsFrame> {
        let state = core.gui_settings()?;
        Some(Self {
            section: state.section.into(),
            sections: CoreSettingsSection::shown_sections()
                .into_iter()
                .map(|section| GuiSettingsSectionSlot {
                    section: section.into(),
                    enabled: section.enabled(),
                    parent: section.parent_section().map(GuiSettingsSection::from),
                })
                .collect(),
            content: GuiSettingsContent::for_section(core, playback, state.section),
        })
    }
}

/// One Settings section slot the sidebar paints (design D3): the section,
/// whether it is selectable, and the section it nests under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiSettingsSectionSlot {
    /// The section.
    pub section: GuiSettingsSection,
    /// Whether the section is selectable: every section is (design D8), so a
    /// row paints greyed only if a future section says otherwise.
    pub enabled: bool,
    /// The section this row nests under in the sidebar, `None` for a
    /// top-level row: the four Service pages paint indented under the Sources
    /// overview (design D3).
    pub parent: Option<GuiSettingsSection>,
}

/// One Settings section (design D1, D3), in sidebar order. The wire names are
/// the section names the window content sends back in `selectSection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiSettingsSection {
    Services,
    ServiceEmby,
    ServiceAudiobookshelf,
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
    Sessions,
}

impl From<CoreSettingsSection> for GuiSettingsSection {
    fn from(section: CoreSettingsSection) -> Self {
        match section {
            CoreSettingsSection::Services => Self::Services,
            CoreSettingsSection::ServiceEmby => Self::ServiceEmby,
            CoreSettingsSection::ServiceAudiobookshelf => Self::ServiceAudiobookshelf,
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
            CoreSettingsSection::Sessions => Self::Sessions,
        }
    }
}

impl From<GuiSettingsSection> for CoreSettingsSection {
    fn from(section: GuiSettingsSection) -> Self {
        match section {
            GuiSettingsSection::Services => Self::Services,
            GuiSettingsSection::ServiceEmby => Self::ServiceEmby,
            GuiSettingsSection::ServiceAudiobookshelf => Self::ServiceAudiobookshelf,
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
            GuiSettingsSection::Sessions => Self::Sessions,
        }
    }
}

/// The shown section's content (design D9): one variant per kind of section.
/// The Sources overview carries one row per Service and no setup form; each
/// Service has a page of its own, which carries that Service's setup facts
/// (change `per-source-settings-pages`, design D5).
#[derive(Debug, Clone, PartialEq)]
pub enum GuiSettingsContent {
    /// The F2 rows of a settings page (Playback, Display, Session, Queue,
    /// Mpv, Actions).
    Rows { rows: Vec<GuiSettingRow> },
    /// The Library section: its choice rows, the routable libraries, the
    /// selected library, and that library's candidate devices (design D9).
    Library {
        rows: Vec<GuiSettingRow>,
        routes: Option<Vec<GuiSettingsRoute>>,
        selected: Option<String>,
        devices: Option<Vec<GuiSettingsRouteDevice>>,
    },
    /// The Sources overview: one row per Service with its state and enabled
    /// flag, and no setup form (design D5). The rows are the three
    /// `SERVICE_ENTRIES` rows and then Snapcast, whose own projection supplies
    /// its state and flag.
    Services { services: Vec<GuiSettingsService> },
    /// The Emby page (design D5): the Service's connection form's facts. The
    /// form carries the server URL only — never a password.
    ServiceEmby { setup: GuiSettingsSetup },
    /// The Audiobookshelf page, as [`Self::ServiceEmby`] is for Emby.
    ServiceAudiobookshelf { setup: GuiSettingsSetup },
    /// The Feeds page (design D5): the feed subscriptions, whether an add is in
    /// flight, and the Service's enabled flag, which the page's paint and
    /// refusal read (design D8).
    ServiceFeeds {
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
    /// The playback targets the chooser lists, and whether a refresh of them
    /// is in flight.
    Sessions {
        targets: Vec<GuiTargetChoice>,
        refreshing: bool,
    },
}

impl GuiSettingsContent {
    /// The Emby page's connection form's facts, or an empty stand-in for a
    /// section that carries none: it is not enabled, its committed values are
    /// empty, and its form is not busy.
    #[must_use]
    pub fn emby_setup(&self) -> &GuiSettingsSetup {
        static EMPTY: GuiSettingsSetup = GuiSettingsSetup {
            enabled: false,
            committed_server_url: String::new(),
            configured: false,
            busy: false,
            error: String::new(),
            success: String::new(),
        };
        match self {
            Self::ServiceEmby { setup, .. } => setup,
            _ => &EMPTY,
        }
    }

    /// The Audiobookshelf page's connection form's facts, as
    /// [`Self::emby_setup`] is for Emby.
    #[must_use]
    pub fn audiobookshelf_setup(&self) -> &GuiSettingsSetup {
        static EMPTY: GuiSettingsSetup = GuiSettingsSetup {
            enabled: false,
            committed_server_url: String::new(),
            configured: false,
            busy: false,
            error: String::new(),
            success: String::new(),
        };
        match self {
            Self::ServiceAudiobookshelf { setup, .. } => setup,
            _ => &EMPTY,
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
            setup: self::services::GuiSettingsSnapcastSetup {
                host: String::new(),
                port: String::new(),
                ca_file: String::new(),
                cert_file: String::new(),
                key_file: String::new(),
                committed: [const { String::new() }; 5],
                busy: false,
                error: String::new(),
                success: String::new(),
            },
        };
        match self {
            Self::ServiceSnapcast { snapcast } => snapcast,
            _ => &EMPTY,
        }
    }

    /// The Service rows the Sources overview paints: one row per Service, with
    /// no setup form (change `per-source-settings-pages`, design D5). `None`
    /// for a section that is not the overview.
    #[must_use]
    pub fn service_rows(&self) -> Option<&[GuiSettingsService]> {
        match self {
            Self::Services { services } => Some(services),
            _ => None,
        }
    }

    /// The content the section shows (design D9). The F2 pages carry their
    /// rows; the sections with their own data carry theirs, and Sessions
    /// reads the tick's one playback projection. Each Service page carries
    /// its own Service's facts (design D5).
    fn for_section(
        core: &GuiCore,
        playback: &QueuePlaybackProjection,
        section: CoreSettingsSection,
    ) -> Self {
        match section {
            CoreSettingsSection::Services => Self::services(core),
            CoreSettingsSection::ServiceEmby => Self::service_emby(core),
            CoreSettingsSection::ServiceAudiobookshelf => Self::service_audiobookshelf(core),
            CoreSettingsSection::ServiceFeeds => Self::service_feeds(core),
            CoreSettingsSection::ServiceSnapcast => Self::service_snapcast(core),
            CoreSettingsSection::Library => Self::library(core),
            CoreSettingsSection::Keys => Self::keys(core),
            CoreSettingsSection::Sessions => Self::Sessions {
                targets: sessions::targets(&playback.target_choices),
                refreshing: core.gui_playback_target_refresh_busy(),
            },
            CoreSettingsSection::Playback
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

    /// The Library section's content (design D9): the choice rows, the
    /// routable libraries, the selected library, and its candidate devices.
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
        }
    }

    /// The Sources overview's content (design D9): one row per Service, the
    /// three `SERVICE_ENTRIES` rows and then Snapcast (change
    /// `per-source-settings-pages`, design D5).
    fn services(core: &GuiCore) -> Self {
        let projection = core.gui_settings_services();
        let snapcast = core.gui_settings_snapcast();
        let mut services: Vec<GuiSettingsService> = projection
            .services
            .iter()
            .map(GuiSettingsService::from)
            .collect();
        services.push(GuiSettingsService::snapcast(&snapcast));
        Self::Services { services }
    }

    /// The Emby page's content (design D5): its connection form's facts, with
    /// the Service's enabled flag the form's paint and refusal read.
    fn service_emby(core: &GuiCore) -> Self {
        let row = core.gui_settings_service(ServiceEntry::Emby);
        Self::ServiceEmby {
            setup: GuiSettingsSetup::page(&core.gui_settings_emby_setup(), row.enabled),
        }
    }

    /// The Audiobookshelf page's content, as [`Self::service_emby`] is for
    /// Emby.
    fn service_audiobookshelf(core: &GuiCore) -> Self {
        let row = core.gui_settings_service(ServiceEntry::Audiobookshelf);
        Self::ServiceAudiobookshelf {
            setup: GuiSettingsSetup::page(&core.gui_settings_audiobookshelf_setup(), row.enabled),
        }
    }

    /// The Feeds page's content (design D5): the subscriptions, the add in
    /// flight, and the Service's enabled flag, as [`Self::service_emby`] reads
    /// its own flag.
    fn service_feeds(core: &GuiCore) -> Self {
        let projection = core.gui_settings_feeds();
        let row = core.gui_settings_service(ServiceEntry::Feeds);
        Self::ServiceFeeds {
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
