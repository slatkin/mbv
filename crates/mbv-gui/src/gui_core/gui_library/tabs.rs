//! The GUI Library's destination tabs (add-gui-library-panel design D2): the
//! destinations the GUI presents and the active one among them, as the top
//! bar paints them. Phase 1 presents the Grouped Music libraries, and row
//! 7.1 adds the Shows destinations; the launch restore resolves against the
//! same presented list, so the top bar, the restore, and the content
//! projection agree on one set of destinations.

use mbv_client_core::App;
use mbv_config::TabIdentity;
use mbv_music_model::MusicLibraryRef;
use mbv_queue::ServiceKind;
use mbv_ui_model::tab_selection::TabSelection;

use super::GuiLibraryIcon;
use crate::gui_core::GuiCore;

/// The library one Music destination names (add-subsonic-service design D3):
/// the Service that owns it and that Service's own library index. The Music
/// collection stores key by it, so equal library indexes of two Services never
/// share a selection, an album list, or a pick, and every Music command
/// resolves its ids inside one Service's library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MusicDestination {
    /// The Service that owns the library.
    pub service: ServiceKind,
    /// The library's index in that Service's catalog: Emby's `libs` index, or
    /// the Subsonic music folder's index.
    pub lib_idx: usize,
}

impl MusicDestination {
    /// The Emby library tab at `lib_idx`.
    #[must_use]
    pub fn emby(lib_idx: usize) -> Self {
        Self {
            service: ServiceKind::Emby,
            lib_idx,
        }
    }

    /// The Subsonic Music folder at `lib_idx` of the server's folder list: the
    /// same index space the folder's listing fetches and the Subsonic library
    /// tab addresses (change `add-subsonic-service`, design D13).
    #[must_use]
    pub fn subsonic(lib_idx: usize) -> Self {
        Self {
            service: ServiceKind::Subsonic,
            lib_idx,
        }
    }

    /// The Filesystem folder at `lib_idx` of the added folders that can be read,
    /// in the order they were added: the same index space its tab takes and its
    /// folder reads key by (change `add-filesystem-service`, design D4).
    #[must_use]
    pub fn filesystem(lib_idx: usize) -> Self {
        Self {
            service: ServiceKind::Filesystem,
            lib_idx,
        }
    }

    /// The same destination's other library of the same Service: an aggregate
    /// destination's member, whose index counts its own Service's catalog.
    #[must_use]
    pub fn with_library_index(self, lib_idx: usize) -> Self {
        Self {
            service: self.service,
            lib_idx,
        }
    }

    /// The neutral identity of the library this destination names, or `None`
    /// when its Service's catalog holds no tab at the index. The Service
    /// decides which read answers, and a Service that holds no Music answers
    /// none, so a destination can never resolve another Service's library.
    #[must_use]
    pub fn library_ref(self, app: &App) -> Option<MusicLibraryRef> {
        match self.service {
            ServiceKind::Emby => app.emby_music_library_ref(self.lib_idx),
            // The Audiobookshelf Service holds books and podcasts, never
            // Music, so no destination of its kind names a Music library. A
            // Filesystem folder's library is the folder itself (change
            // `add-filesystem-service`, design D4).
            ServiceKind::Audiobookshelf => None,
            ServiceKind::Filesystem => app.filesystem_music_library_ref(self.lib_idx),
            ServiceKind::Subsonic => app.subsonic_music_library_ref(self.lib_idx),
        }
    }

    /// The Emby library index this destination names, or `None` when its
    /// Service's libraries are not Emby's.
    #[must_use]
    pub fn emby_library_index(self) -> Option<usize> {
        match self.service {
            ServiceKind::Emby => Some(self.lib_idx),
            // Subsonic's library index names its own music folders, never an
            // Emby library, and a Filesystem folder is no Emby library either.
            ServiceKind::Audiobookshelf | ServiceKind::Subsonic | ServiceKind::Filesystem => None,
        }
    }

    /// The identity of the list this destination paints (add-subsonic-service
    /// design D3): the Service's own name and the library's index in that
    /// Service's catalog, so two Services whose libraries share an index never
    /// share a `ListStates` entry and the list's own interaction state.
    #[must_use]
    pub fn list_id(self) -> String {
        format!("music:{}:{}", self.service.secret_name(), self.lib_idx)
    }
}

/// The destination kind one tab position names (design D2, D12): the one
/// abstraction the top bar, the content gate, and the launch restore read,
/// so a destination joins the presented set through this enum instead of a
/// second hard-coded Music-shaped path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiDestinationKind {
    /// The Home destination: position 0, always openable, never in the
    /// presented libraries' list.
    Home,
    /// A Grouped Music library's Music destination (design D5; the
    /// Service-qualified address of design D3).
    Music { dest: MusicDestination },
    /// An Emby TV (Shows) library's Shows destination (design D12, row
    /// 7.1).
    Shows { lib_idx: usize },
    /// A plain Emby library's destination (design D12, row 8.1): every Emby
    /// library that is neither a Grouped Music library nor a TV library —
    /// Movies, boxsets, music videos, home videos outside the feed view,
    /// mixed, and the open collection types.
    Library { lib_idx: usize },
    /// An Audiobookshelf book library's Audiobooks destination (design D12,
    /// row 9.1). `lib_idx` indexes the Audiobookshelf libraries, not the Emby
    /// ones.
    Audiobooks { lib_idx: usize },
    /// An Audiobookshelf podcast library's Podcasts destination (design D12,
    /// row 10.1). `lib_idx` indexes the Audiobookshelf libraries, as the
    /// Audiobooks kind does; a podcast library never presents the Audiobooks
    /// destination and a book library never presents this one.
    Podcasts { lib_idx: usize },
    /// The OPDS Service's Books destination (change `add-opds-ebook-reader`,
    /// design D4): the one synthetic tab after every Service library and
    /// before Feeds, present while the OPDS Service is Ready. It names no
    /// library, and it browses no queue.
    Books,
    /// The Feeds destination (design D12, row 11.1): the one synthetic tab
    /// after every Service library, present while feed subscriptions are
    /// configured, as the TUI's own tab-strip rule has it. It names no
    /// library.
    Feeds,
}

impl GuiDestinationKind {
    /// The destination's library index; `None` for Home, Books, and Feeds,
    /// which name no library.
    #[must_use]
    pub fn library_index(self) -> Option<usize> {
        match self {
            Self::Home | Self::Books | Self::Feeds => None,
            Self::Music { dest } => Some(dest.lib_idx),
            Self::Shows { lib_idx }
            | Self::Library { lib_idx }
            | Self::Audiobooks { lib_idx }
            | Self::Podcasts { lib_idx } => Some(lib_idx),
        }
    }

    /// The destination's Emby library index (emby-favourites design D5, D6):
    /// the three Emby destinations name one, and Home, Feeds, and the two
    /// Audiobookshelf destinations name none. An Audiobookshelf index counts
    /// its own libraries, so `library_index` alone never answers this.
    #[must_use]
    pub fn emby_library_index(self) -> Option<usize> {
        match self {
            Self::Music { dest } => dest.emby_library_index(),
            Self::Shows { lib_idx } | Self::Library { lib_idx } => Some(lib_idx),
            Self::Home
            | Self::Audiobooks { .. }
            | Self::Podcasts { .. }
            | Self::Books
            | Self::Feeds => None,
        }
    }
}

/// One destination tab the Library panel's top bar paints (design D2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiLibraryTab {
    /// The tab position the open-destination command takes, where 0 is Home.
    pub position: usize,
    /// The tab's label: the library's display name.
    pub label: String,
    /// The icon the tab paints (design D1 of `add-miniview-navigation-rail`):
    /// the icon of the destination the tab names, resolved here so no window
    /// file names a destination or a collection type.
    pub icon: GuiLibraryIcon,
    /// The destination's stable identity (design D5 of
    /// `add-miniview-navigation-rail`): the value `destination_identity` mints
    /// for it, which the launch file saves and a rail pin names, so a right
    /// press on an unpinned tab pins the destination the next launch restores.
    pub identity: TabIdentity,
}

/// The destination tabs the Library panel's frame carries (design D2): the
/// presented destinations in catalog order, and the active tab among them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiLibraryTabs {
    /// One tab per presented destination, in catalog order.
    pub tabs: Vec<GuiLibraryTab>,
    /// The active tab's position while the active destination is one of the
    /// presented ones; `None` for Home, Feeds, and every destination the GUI
    /// does not present yet.
    pub current: Option<usize>,
}

impl GuiCore {
    /// The active destination's kind (design D2, D12): the one fact the
    /// content gate, the tabs' current mark, and the Shows open step read.
    /// `None` for every destination the GUI does not present yet.
    #[must_use]
    pub fn gui_active_destination(&self) -> Option<GuiDestinationKind> {
        active_destination(&self.app)
    }

    /// The destination tabs the Library panel's frame carries (design D2):
    /// the presented destinations in catalog order — one tab per Grouped
    /// Music and Shows library, per plain Emby library, per Audiobookshelf
    /// library of either kind, and the Feeds tab — and the active tab's
    /// position when the active destination is one of them. The presented
    /// list is the launch restore's (`presented_destinations`), so the top bar
    /// and the restore cannot disagree.
    #[must_use]
    pub fn gui_library_tabs(&self) -> GuiLibraryTabs {
        library_tabs(&self.app)
    }

    /// Step the active destination by `step` presented tabs, wrapping (design
    /// D2): the GUI Client's `Tab` and `Shift+Tab`, which the window content
    /// does not take. The step opens the destination it lands on through the
    /// core's one open step, so a router step opens as a press on the tab
    /// does, and it visits only the presented set — a destination the top bar
    /// does not paint is never opened. A tab state outside that set (no
    /// catalog yet) starts the step at Home.
    ///
    /// The step runs on this core's own state: the open step it calls keeps
    /// the state it leaves (a destination's `Loading` mark among it), exactly
    /// as the window's open-destination command does.
    pub(crate) fn step_gui_library_tab(&mut self, step: isize) {
        let positions = presented_tab_positions(&self.app);
        let current = active_destination(&self.app)
            .and_then(|kind| destination_position(&self.app, kind))
            .unwrap_or(0);
        let index = positions
            .iter()
            .position(|position| *position == current)
            .unwrap_or(0);
        let len = isize::try_from(positions.len()).unwrap_or(1);
        let index = isize::try_from(index).unwrap_or(0);
        let next = usize::try_from((index + step).rem_euclid(len)).unwrap_or(0);
        self.open_gui_library_position(positions[next]);
    }

    /// Land the active tab on a presented destination when the library it
    /// names left the mapping (change `aggregate-libraries` design D2): a
    /// hidden library presents no destination, so its tab names no destination
    /// and the Library section would present nothing at all. The tab moves
    /// through the one open step to the first presented tab position at or
    /// after the hidden library's own position — the last presented one when
    /// none sits after it, and Home when nothing is presented — so the tab
    /// keeps its position wherever a destination still takes it. A tab that
    /// names no Emby library, or an Emby library the mapping still presents,
    /// is left alone.
    pub(crate) fn land_unpresented_active_library(&mut self) {
        let Some(lib_idx) = self.app.active_emby_library_index() else {
            return;
        };
        if self.app.emby_library(lib_idx).is_none()
            || super::aggregate::destination_of(&self.app, lib_idx).is_some()
        {
            return;
        }
        let position = TabSelection::library(ServiceKind::Emby, lib_idx)
            .to_position_with_counts(&self.app.tab_sections(), self.app.tab_tail());
        let presented = presented_tab_positions(&self.app);
        let landing = presented
            .iter()
            .copied()
            .find(|presented| *presented >= position)
            .or_else(|| presented.last().copied())
            .unwrap_or_default();
        self.open_gui_library_position(landing);
    }
}

/// The active destination's kind over the `App` the GUI core owns (design D2,
/// D12): the one fact the content gate, the tabs' current mark, and the Shows
/// open step read. `None` for every destination the GUI does not present yet.
#[must_use]
pub(crate) fn active_destination(app: &App) -> Option<GuiDestinationKind> {
    match app.active_tab() {
        TabSelection::Home => Some(GuiDestinationKind::Home),
        // The feed tab presents while subscriptions are configured, so a
        // subscription set the session emptied presents no destination.
        TabSelection::Feeds if app.has_feeds_subscriptions() => Some(GuiDestinationKind::Feeds),
        // The Books catalog presents while the OPDS Service is Ready (change
        // `add-opds-ebook-reader`, design D4), and a Service that answered
        // Ready no longer presents nothing.
        TabSelection::OpdsBooks if app.has_opds_books_tab() => Some(GuiDestinationKind::Books),
        TabSelection::Library { service, index } => match service {
            ServiceKind::Emby if index < app.emby_library_count() => {
                // A member library resolves to its destination's lead (design
                // D1), so an aggregate's non-lead member is the aggregate
                // destination and never a destination of its own.
                let lead = super::aggregate::destination_of(app, index)?;
                Some(super::launch::destinations::emby_destination_kind(
                    app, lead,
                ))
            }
            ServiceKind::Audiobookshelf if index < app.audiobookshelf_libraries().len() => {
                match app.audiobookshelf_kind_at(index) {
                    Some(mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseKind::Book) => {
                        Some(GuiDestinationKind::Audiobooks { lib_idx: index })
                    }
                    Some(
                        mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseKind::Podcast,
                    ) => Some(GuiDestinationKind::Podcasts { lib_idx: index }),
                    None => None,
                }
            }
            // A member folder of a Subsonic aggregate resolves to its
            // destination's lead, so a member presents the aggregate
            // destination and never one of its own (design D13).
            ServiceKind::Subsonic if index < app.subsonic_music_folder_count() => {
                let lead =
                    super::aggregate::music_destination_of(app, MusicDestination::subsonic(index));
                Some(GuiDestinationKind::Music { dest: lead })
            }
            // A member folder of a Filesystem aggregate resolves to its
            // destination's lead, so a member presents the aggregate destination
            // and never one of its own (change `add-filesystem-service`, design
            // D4).
            ServiceKind::Filesystem if index < app.filesystem_music_folder_count() => {
                let lead = super::aggregate::music_destination_of(
                    app,
                    MusicDestination::filesystem(index),
                );
                Some(GuiDestinationKind::Music { dest: lead })
            }
            // A guarded destination whose guard fails names no destination: an
            // index the counted libraries no longer hold.
            ServiceKind::Emby
            | ServiceKind::Audiobookshelf
            | ServiceKind::Subsonic
            | ServiceKind::Filesystem => None,
        },
        // The Feeds tab's guard failed above: no subscription makes it. The
        // Books guard failed too: the OPDS Service is not Ready.
        TabSelection::OpdsBooks | TabSelection::Feeds => None,
    }
}

/// The tab position one presented destination's tab takes (design D2): the
/// position the open-destination command takes. `None` for Home, which names
/// no library tab, and for Feeds while no subscription makes its tab. Every
/// destination kind is named, so a new kind is a compile error here rather
/// than a tab that silently takes another kind's position.
#[must_use]
pub(crate) fn destination_position(app: &App, kind: GuiDestinationKind) -> Option<usize> {
    let position = |service: ServiceKind, index: usize| {
        TabSelection::library(service, index)
            .to_position_with_counts(&app.tab_sections(), app.tab_tail())
    };
    match kind {
        GuiDestinationKind::Home => None,
        // The Books catalog takes the first tail position and Feeds the one
        // after it (change `add-opds-ebook-reader`, design D4).
        GuiDestinationKind::Books => Some(
            TabSelection::OpdsBooks.to_position_with_counts(&app.tab_sections(), app.tab_tail()),
        ),
        GuiDestinationKind::Feeds => app.feeds_tab_pos(),
        // A Music destination takes its tab position from the library it
        // names, so an Emby destination reads the Emby count and a Subsonic
        // one the folder count (add-subsonic-service design D3, D13).
        GuiDestinationKind::Music { dest } => match dest.service {
            ServiceKind::Emby => dest
                .emby_library_index()
                .map(|lib_idx| position(ServiceKind::Emby, lib_idx)),
            ServiceKind::Subsonic => Some(position(ServiceKind::Subsonic, dest.lib_idx)),
            // A Filesystem destination takes its tab position from the readable
            // folder it names, so its section's own count places it (change
            // `add-filesystem-service`, design D4).
            ServiceKind::Filesystem => Some(position(ServiceKind::Filesystem, dest.lib_idx)),
            ServiceKind::Audiobookshelf => None,
        },
        GuiDestinationKind::Shows { lib_idx } | GuiDestinationKind::Library { lib_idx } => {
            Some(position(ServiceKind::Emby, lib_idx))
        }
        GuiDestinationKind::Audiobooks { lib_idx } | GuiDestinationKind::Podcasts { lib_idx } => {
            Some(position(ServiceKind::Audiobookshelf, lib_idx))
        }
    }
}

/// The tab positions the GUI presents, Home first (design D2): Home's position
/// 0, then every presented destination's position in tab order. The
/// destination steps read this one list, so a step never lands on a tab
/// position that names no presented destination.
fn presented_tab_positions(app: &App) -> Vec<usize> {
    let mut positions = vec![0];
    positions.extend(
        super::launch::destinations::presented_destinations(app)
            .into_iter()
            .filter_map(|kind| destination_position(app, kind)),
    );
    positions.sort_unstable();
    positions.dedup();
    positions
}

/// One presented destination's tab label (design D2): the library's display
/// name, or the Feeds tab's fixed label, as the TUI's tab strip paints it.
/// Every destination kind is named, so a new kind is a compile error here
/// rather than a tab that silently takes another kind's label.
fn destination_label(app: &App, kind: GuiDestinationKind) -> Option<String> {
    match kind {
        GuiDestinationKind::Home => None,
        GuiDestinationKind::Books => Some("Books".to_string()),
        GuiDestinationKind::Feeds => Some("Feeds".to_string()),
        GuiDestinationKind::Audiobooks { lib_idx } | GuiDestinationKind::Podcasts { lib_idx } => {
            Some(mbv_text::capitalize_first(
                &app.audiobookshelf_library(lib_idx)?.name,
            ))
        }
        GuiDestinationKind::Music { dest } => match dest.service {
            ServiceKind::Emby => {
                let lead = dest.emby_library_index()?;
                super::aggregate::emby_destinations(app)
                    .into_iter()
                    .find(|destination| destination.lead == lead)
                    .map(|destination| destination.label)
            }
            // A Subsonic destination's label is its folder's name, or the
            // aggregate's configured name (design D13).
            ServiceKind::Subsonic => super::aggregate::subsonic_destinations(app)
                .into_iter()
                .find(|destination| destination.lead == dest.lib_idx)
                .map(|destination| destination.label),
            // A Filesystem destination's label is the folder's own name, or the
            // aggregate's configured name (change `add-filesystem-service`,
            // design D4; spec `filesystem-music-library`, *Each readable
            // Filesystem folder is a Music destination*).
            ServiceKind::Filesystem => super::aggregate::filesystem_destinations(app)
                .into_iter()
                .find(|destination| destination.lead == dest.lib_idx)
                .map(|destination| destination.label),
            ServiceKind::Audiobookshelf => None,
        },
        GuiDestinationKind::Shows { lib_idx } | GuiDestinationKind::Library { lib_idx } => {
            super::aggregate::emby_destinations(app)
                .into_iter()
                .find(|destination| destination.lead == lib_idx)
                .map(|destination| destination.label)
        }
    }
}

/// The destination tabs the Library panel's frame carries over the `App` the
/// GUI core owns (design D2): the presented destinations in catalog order —
/// one tab per Grouped Music and Shows library, per plain Emby library, per
/// Audiobookshelf library of either kind, and the Feeds tab — and the active
/// tab's position when the active destination is one of them. The presented
/// list is the launch restore's (`presented_destinations`), and each tab's
/// identity is the launch restore's identity for its destination (design D3 of
/// `add-miniview-navigation-rail`), so the top bar, the rail's pins, and the
/// restore cannot disagree.
#[must_use]
pub(crate) fn library_tabs(app: &App) -> GuiLibraryTabs {
    let tabs = super::launch::destinations::presented_destinations(app)
        .into_iter()
        .filter_map(|kind| {
            let position = destination_position(app, kind)?;
            let label = destination_label(app, kind)?;
            let identity = super::launch::destinations::destination_identity(app, kind)?;
            let icon = super::library_icon::destination_icon(app, kind, &identity)?;
            Some(GuiLibraryTab {
                position,
                label,
                icon,
                identity,
            })
        })
        .collect();
    let current = active_destination(app).and_then(|kind| destination_position(app, kind));
    GuiLibraryTabs { tabs, current }
}
