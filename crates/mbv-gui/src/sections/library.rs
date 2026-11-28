//! The Library build (add-gui-library-panel design D2, split by
//! `gui-change-driven-sections` design D8): one gated pass that builds the three
//! Library sections, `libraryList`, `libraryDetail`, and `rowMenu`, and the
//! neutral Library section beside them (design D6). Each destination makes one
//! App projection call, and that call feeds its list part, its detail part, and
//! the neutral list and Hero frames. The active destination's load pass runs
//! before the parts, so a build starts the loads its sections wait on (design
//! D12 of add-gui-library-panel; gui-one-destination-ensure design D2). The
//! ledger compares each section on its own.
//!
//! The neutral section covers the seven presented destination kinds only.
//! Playlists and Search are not `GuiDestinationKind` members: their neutral
//! frames belong to their own screens, so this pass mints none for them.

use crate::gui_core::{GuiCore, GuiDestinationKind, GuiLibraryTabs};

use crate::art::GuiArtRef;
use crate::bridge::frame::library::{
    GuiAudiobooksDetail, GuiAudiobooksList, GuiDestinationList, GuiEmbyDetail, GuiEmbyList,
    GuiFavouritesList, GuiFeedsDetail, GuiFeedsList, GuiHomeDetail, GuiHomeList, GuiLibraryDetail,
    GuiLibraryList, GuiLibraryRowMenuFrame, GuiLibrarySection, GuiLibraryTabFrame, GuiMusicDetail,
    GuiMusicList, GuiPodcastsDetail, GuiPodcastsList, GuiShowsDetail, GuiShowsList,
};

/// The Library sections one gated pass builds (design D8, D6): the neutral
/// list and Hero, the list and detail parts, and the row menu. Every section is
/// `None` while no presented destination is active, and the row menu goes with
/// them, as the menu rode the content before the split.
#[derive(Debug, Default)]
pub(crate) struct LibraryPass {
    /// The neutral Library section's value: the shown destination's list and
    /// Hero frames, `None` while no presented destination is active.
    pub(crate) neutral: Option<GuiLibrarySection>,
    /// The `libraryList` section's value.
    pub(crate) list: Option<GuiLibraryList>,
    /// The `libraryDetail` section's value.
    pub(crate) detail: Option<GuiLibraryDetail>,
    /// The `rowMenu` section's value.
    pub(crate) row_menu: Option<GuiLibraryRowMenuFrame>,
}

/// The Library sections of the active destination (design D8;
/// gui-one-destination-ensure design D2): the tabs the top bar paints with the
/// destination's list part, the detail part, and the right-click menu. Every
/// section is `None` while no presented destination is active. The
/// destination's one load pass runs before the parts are built, so a part never
/// starts a load of its own.
pub(crate) fn build(core: &mut GuiCore) -> LibraryPass {
    let destination = core.ensure_gui_active_destination();
    let Some(parts) = destination_parts(core, destination) else {
        return LibraryPass::default();
    };
    let GuiLibraryTabs { tabs, current } = core.gui_library_tabs();
    // The right-click item menu is the Library's, not one destination's (design
    // D8, D15): a row of any destination opens it.
    let row_menu = core.gui_library_row_menu();
    // The refresh busy fact is read after the parts: the load pass the parts
    // ran may have started the refresh's own loads.
    let refreshing = core.gui_destination_refreshing();
    LibraryPass {
        neutral: with_refreshing(parts.neutral, refreshing),
        list: Some(GuiLibraryList {
            tabs: tabs.into_iter().map(GuiLibraryTabFrame::from).collect(),
            current_tab: current,
            refreshing,
            destination: parts.list,
        }),
        detail: Some(parts.detail),
        row_menu: row_menu.as_ref().map(GuiLibraryRowMenuFrame::from),
    }
}

/// The neutral Library section with the refresh busy fact in its list's header
/// (gui-list-header-buttons design D7): the old painters read the fact from the
/// list section, so a mounted list spins its refresh glyph on the same value.
/// The section is `None` while no presented destination is active.
fn with_refreshing(
    neutral: Option<GuiLibrarySection>,
    refreshing: bool,
) -> Option<GuiLibrarySection> {
    neutral.map(|mut section| {
        let refresh = section.list.header.refresh;
        section.list.header.refresh = refresh.with_refreshing(refreshing);
        section
    })
}

/// One active destination's sections (design D8, D6): the old list and detail
/// parts, and the neutral Library section the same projection mints. One
/// projection call feeds all three, so they cannot disagree.
struct DestinationParts {
    /// The destination's old list part.
    list: GuiDestinationList,
    /// The destination's old detail part.
    detail: GuiLibraryDetail,
    /// The destination's neutral list and Hero frames.
    neutral: Option<GuiLibrarySection>,
}

/// The parts of the active destination, or `None` while no presented
/// destination is active. The match names every destination, so a new
/// destination forces a row here.
fn destination_parts(
    core: &mut GuiCore,
    destination: Option<GuiDestinationKind>,
) -> Option<DestinationParts> {
    match destination {
        None => None,
        Some(GuiDestinationKind::Home) => Some(home_parts(core)),
        Some(GuiDestinationKind::Music { lib_idx }) => Some(music_parts(core, lib_idx)),
        Some(GuiDestinationKind::Shows { lib_idx }) => Some(shows_parts(core, lib_idx)),
        Some(GuiDestinationKind::Library { lib_idx }) => Some(emby_parts(core, lib_idx)),
        Some(GuiDestinationKind::Audiobooks { lib_idx }) => Some(audiobooks_parts(core, lib_idx)),
        Some(GuiDestinationKind::Podcasts { lib_idx }) => Some(podcasts_parts(core, lib_idx)),
        Some(GuiDestinationKind::Feeds) => Some(feeds_parts(core)),
    }
}

/// A favourites view's neutral section (design D6, D5): the destination's
/// favourites list and its picked row's Hero. A favourites view mints no plain
/// list frame, so both come from the favourites part the projection carries.
/// `None` only when the projection carries no favourites part, which no
/// favourites view does.
fn favourites_neutral(
    favourites: Option<&GuiFavouritesList>,
    lib_idx: usize,
    destination: GuiDestinationKind,
) -> Option<GuiLibrarySection> {
    let favourites = favourites?;
    Some(GuiLibrarySection {
        list: favourites.list_frame(lib_idx, destination),
        hero: favourites.hero_frame(),
    })
}

/// The Music destination's parts (design D5): the projection's list facts, and
/// the detail facts with the Hero's artwork, the picked item's menu, and the
/// playing track's id.
fn music_parts(core: &mut GuiCore, lib_idx: usize) -> DestinationParts {
    let projection = core.gui_music_projection(lib_idx);
    // The Hero's art and menu follow the subject (gui-music-artist-page design
    // D5): the album subject keeps the album's art and the picked item's menu;
    // the artist page paints the artist's art and has no More actions, so its
    // menu is empty.
    let (art, menu) = match projection.hero.as_ref().map(|hero| &hero.subject) {
        Some(crate::gui_core::GuiMusicHeroSubject::Album(album)) => {
            let art = GuiArtRef::from(&core.gui_library_artwork(&album.album_id));
            let menu = core.gui_library_menu(&album.album_id);
            (Some(art), menu)
        }
        Some(crate::gui_core::GuiMusicHeroSubject::Artist(page)) => {
            let art = GuiArtRef::from(&core.gui_artist_artwork(&page.artist_key));
            (Some(art), Vec::new())
        }
        None => (None, Vec::new()),
    };
    let playing_track_id = crate::gui_core::playing_track_id_for_shell(core.app());
    let list = GuiMusicList::from_projection(lib_idx, &projection);
    let detail = GuiMusicDetail::from_projection(&projection, art, &menu, playing_track_id);
    let neutral = Some(GuiLibrarySection {
        list: list.list_frame(),
        hero: detail.hero_frame(),
    });
    DestinationParts {
        list: GuiDestinationList::Music(list),
        detail: GuiLibraryDetail::Music(detail),
        neutral,
    }
}

/// The Home destination's parts (design D12).
fn home_parts(core: &mut GuiCore) -> DestinationParts {
    let projection = core.gui_home_projection();
    let list = GuiHomeList::from_projection(&projection);
    let detail = GuiHomeDetail::from_projection(&projection);
    let neutral = Some(GuiLibrarySection {
        list: list.list_frame(),
        hero: detail.hero_frame(),
    });
    DestinationParts {
        list: GuiDestinationList::Home(list),
        detail: GuiLibraryDetail::Home(detail),
        neutral,
    }
}

/// The Shows destination's parts (design D14). A favourites view mints its
/// list and Hero from the favourites part the projection carries.
fn shows_parts(core: &mut GuiCore, lib_idx: usize) -> DestinationParts {
    let projection = core.gui_shows_projection(lib_idx);
    let list = GuiShowsList::from_projection(lib_idx, &projection);
    let detail = GuiShowsDetail::from_projection(&projection);
    let neutral = match list.list_frame() {
        Some(frame) => Some(GuiLibrarySection {
            list: frame,
            hero: detail.hero_frame(),
        }),
        None => favourites_neutral(
            list.favourites.as_ref(),
            lib_idx,
            GuiDestinationKind::Shows { lib_idx },
        ),
    };
    DestinationParts {
        list: GuiDestinationList::Shows(list),
        detail: GuiLibraryDetail::Shows(detail),
        neutral,
    }
}

/// The Emby-library destination's parts (design D12, row 8.1). A favourites
/// view mints its list and Hero from the favourites part the projection
/// carries.
fn emby_parts(core: &mut GuiCore, lib_idx: usize) -> DestinationParts {
    let projection = core.gui_emby_projection(lib_idx);
    let list = GuiEmbyList::from_projection(lib_idx, &projection);
    let detail = GuiEmbyDetail::from_projection(&projection);
    let neutral = match list.list_frame() {
        Some(frame) => Some(GuiLibrarySection {
            list: frame,
            hero: detail.hero_frame(),
        }),
        None => favourites_neutral(
            list.favourites.as_ref(),
            lib_idx,
            GuiDestinationKind::Library { lib_idx },
        ),
    };
    DestinationParts {
        list: GuiDestinationList::Emby(list),
        detail: GuiLibraryDetail::Emby(detail),
        neutral,
    }
}

/// The Audiobooks destination's parts (design D12, row 9.1).
fn audiobooks_parts(core: &mut GuiCore, lib_idx: usize) -> DestinationParts {
    let projection = core.gui_audiobooks_projection(lib_idx);
    let list = GuiAudiobooksList::from_projection(lib_idx, &projection);
    let detail = GuiAudiobooksDetail::from_projection(&projection);
    let neutral = Some(GuiLibrarySection {
        list: list.list_frame(),
        hero: detail.hero_frame(),
    });
    DestinationParts {
        list: GuiDestinationList::Audiobooks(list),
        detail: GuiLibraryDetail::Audiobooks(detail),
        neutral,
    }
}

/// The Podcasts destination's parts (design D12, row 10.1).
fn podcasts_parts(core: &mut GuiCore, lib_idx: usize) -> DestinationParts {
    let projection = core.gui_podcasts_projection(lib_idx);
    let list = GuiPodcastsList::from_projection(lib_idx, &projection);
    let detail = GuiPodcastsDetail::from_projection(&projection);
    let neutral = Some(GuiLibrarySection {
        list: list.list_frame(),
        hero: detail.hero_frame(),
    });
    DestinationParts {
        list: GuiDestinationList::Podcasts(list),
        detail: GuiLibraryDetail::Podcasts(detail),
        neutral,
    }
}

/// The Feeds destination's parts (design D12, row 11.1). The entries arrive
/// from the shared startup fetch, and the Hero's body narrows the list's rows
/// to the picked entry's subscription, so it takes the list value.
fn feeds_parts(core: &mut GuiCore) -> DestinationParts {
    let projection = core.gui_feeds_projection();
    let list = GuiFeedsList::from_projection(&projection);
    let detail = GuiFeedsDetail::from_projection(&projection);
    let neutral = Some(GuiLibrarySection {
        list: list.list_frame(),
        hero: detail.hero_frame(&list),
    });
    DestinationParts {
        list: GuiDestinationList::Feeds(list),
        detail: GuiLibraryDetail::Feeds(detail),
        neutral,
    }
}

/// The Library sections' revisions and the active destination's shape, logged
/// when either section's revision changes (the GUI log names the selection's
/// shape and the list's size, so an empty list is visible in a live session).
pub(crate) fn log_built(
    list_revision: u64,
    detail_revision: u64,
    list: Option<&GuiLibraryList>,
    detail: Option<&GuiLibraryDetail>,
) {
    let (kind, pills, rows) = list.map_or(("none", 0, 0), |list| {
        let destination = &list.destination;
        (
            destination.kind_word(),
            destination
                .collections()
                .map_or(0, |collections| collections.entries.len()),
            destination.rows(),
        )
    });
    let hero = detail.is_some_and(GuiLibraryDetail::has_hero);
    tracing::info!(
        name: "gui_library.content.built",
        target: "gui_library",
        list_revision,
        detail_revision,
        kind,
        pills,
        rows,
        hero,
        "the Library sections changed"
    );
}
