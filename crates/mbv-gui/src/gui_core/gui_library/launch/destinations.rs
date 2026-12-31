//! The destinations the GUI presents (add-gui-library-panel design D2, D9):
//! each presented destination's launch identity, the catalog order the launch
//! restore and the destination tabs share, and whether an open-destination
//! command's position names one. These are catalog reads, not launch state: the
//! launch location's saving and restoring live one level up.

use mbv_config::TabIdentity;
use mbv_queue::ServiceKind;
use mbv_ui_model::browse::BrowseLevel;

use super::super::tabs::{GuiDestinationKind, MusicDestination};
use super::library_identity;
use mbv_client_core::App;

/// The active Grouped Music library's group level: the library's root in
/// `nav_stack`, whose items are the collection groups the pills paint. It
/// reads only the core's library state, so it is a core function the Music
/// destination's collection site and projections share.
pub(crate) fn music_group_level(app: &App, lib_idx: usize) -> Option<&BrowseLevel> {
    let lib = app.emby_library(lib_idx)?;
    lib.nav_stack
        .iter()
        .find(|level| level.parent_id == lib.library.id)
}

/// The launch identity a presented destination carries: a stable Service
/// library id, or Feeds for the one synthetic tab. It reads only the core's
/// library catalog, so it is a core function the launch surface and the list
/// sort's target identity share.
pub(crate) fn destination_identity(app: &App, kind: GuiDestinationKind) -> Option<TabIdentity> {
    match kind {
        GuiDestinationKind::Home => Some(TabIdentity::Home),
        GuiDestinationKind::Books => Some(TabIdentity::OpdsBooks),
        GuiDestinationKind::Feeds => Some(TabIdentity::Feeds),
        GuiDestinationKind::Music { dest } => dest
            .library_ref(app)
            .map(|library| library_identity(library.service.kind(), &library.library_id)),
        GuiDestinationKind::Shows { lib_idx } | GuiDestinationKind::Library { lib_idx } => app
            .emby_library(lib_idx)
            .map(|lib| library_identity(ServiceKind::Emby, &lib.library.id)),
        GuiDestinationKind::Audiobooks { lib_idx } | GuiDestinationKind::Podcasts { lib_idx } => {
            app.audiobookshelf_library(lib_idx)
                .map(|lib| library_identity(ServiceKind::Audiobookshelf, &lib.id))
        }
    }
}

/// The destinations the GUI presents, in catalog order (design D9, D2): the
/// Grouped Music libraries, the Emby TV (Shows) libraries, every other Emby
/// library (row 8.1's plain Emby-library destination), the Audiobookshelf
/// libraries — the book libraries' Audiobooks destination (row 9.1) and the
/// podcast libraries' Podcasts destination (row 10.1) — the Subsonic Music
/// folders (change `add-subsonic-service`, design D13), the Filesystem folders
/// that can be read (change `add-filesystem-service`, design D4), and the Feeds
/// tab when subscriptions are configured (row 11.1), as the destination-kind
/// enum names them. The launch restore's resolution, the frame's destination tabs, and the
/// tabs' destination positions read this one list, so they cannot disagree
/// about the presented set. It reads only the core's catalog, so it is a core
/// function.
pub(crate) fn presented_destinations(app: &App) -> Vec<GuiDestinationKind> {
    // The Emby destinations are the aggregate mapping's (design D1): one kind
    // per destination at its lead's index, so an aggregate's non-lead members
    // present no destination of their own.
    let mut presented: Vec<GuiDestinationKind> = super::super::aggregate::emby_destinations(app)
        .into_iter()
        .map(|destination| emby_destination_kind(app, destination.lead))
        .collect();
    // The Audiobookshelf libraries' tab positions follow the Emby ones, so
    // appending them keeps the catalog order. A library's browse kind picks its
    // destination: a book library presents Audiobooks and a podcast library
    // presents Podcasts.
    presented.extend(
        (0..app.audiobookshelf_libraries().len()).filter_map(|lib_idx| {
            match app.audiobookshelf_kind_at(lib_idx) {
                Some(mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseKind::Book) => {
                    Some(GuiDestinationKind::Audiobooks { lib_idx })
                }
                Some(mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseKind::Podcast) => {
                    Some(GuiDestinationKind::Podcasts { lib_idx })
                }
                None => None,
            }
        }),
    );
    // The Subsonic Music folders follow the Audiobookshelf libraries and hold
    // the positions before Feeds (change `add-subsonic-service`, design D13):
    // one destination per folder, or one per aggregate of them.
    presented.extend(
        super::super::aggregate::subsonic_destinations(app)
            .into_iter()
            .map(|destination| GuiDestinationKind::Music {
                dest: MusicDestination::subsonic(destination.lead),
            }),
    );
    // The readable Filesystem folders follow the Subsonic Music folders and hold
    // the positions before the Books catalog (change `add-filesystem-service`,
    // design D4): one destination per folder that can be read, or one per
    // aggregate of them, so a folder that cannot be read presents no tab.
    presented.extend(
        super::super::aggregate::filesystem_destinations(app)
            .into_iter()
            .map(|destination| GuiDestinationKind::Music {
                dest: MusicDestination::filesystem(destination.lead),
            }),
    );
    // The Books catalog follows every Service library and precedes Feeds
    // (change `add-opds-ebook-reader`, design D4): it presents while the OPDS
    // Service is Ready, so a Service that has not answered presents no tab.
    presented.extend(
        app.has_opds_books_tab()
            .then_some(GuiDestinationKind::Books),
    );
    // The Feeds tab follows every Service library, and it presents while
    // subscriptions are configured (row 11.1): the TUI's own tab-strip rule, so
    // a subscription set the session emptied presents no tab.
    presented.extend(
        app.has_feeds_subscriptions()
            .then_some(GuiDestinationKind::Feeds),
    );
    presented
}

/// The destination kind one Emby library's index names (design D1, D2, D12):
/// a Grouped Music library is the Music destination, a TV library the Shows
/// one, and every other library the plain Emby-library destination. For an
/// aggregate, `lib_idx` is the lead member's index. The active destination's
/// kind and the presented destinations' kinds both read this one owner, so a
/// new kind is a compile error here rather than a silent fallback.
pub(in crate::gui_core::gui_library) fn emby_destination_kind(
    app: &App,
    lib_idx: usize,
) -> GuiDestinationKind {
    if app.is_grouped_music_library(lib_idx) {
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(lib_idx),
        }
    } else if app.emby_library_collection_type(lib_idx) == Some("tvshows") {
        GuiDestinationKind::Shows { lib_idx }
    } else {
        GuiDestinationKind::Library { lib_idx }
    }
}

/// Whether an open-destination command's `position` names a destination the
/// GUI presents (design D2): Home, or one of the presented destinations' tab
/// positions. The command arm reads this one definition, so a stale frame's
/// position cannot activate a destination the top bar does not paint — an
/// unpresented destination opens nothing, as the absent digit key does. It
/// reads only the core's catalog, so it is a core function.
pub(crate) fn presents_open_position(app: &App, position: usize) -> bool {
    position == 0
        || presented_destinations(app)
            .iter()
            .any(|kind| super::super::tabs::destination_position(app, *kind) == Some(position))
}
