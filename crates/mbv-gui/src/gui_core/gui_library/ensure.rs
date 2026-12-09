//! The GUI Library's one destination-load driver (gui-one-destination-ensure
//! design D1, D3): every destination kind resolves to a small site value,
//! and one ordered pass runs that site's root, selection, and dependents
//! steps. The order is fixed for every destination, so a destination cannot
//! start a dependent load before its root list, and a destination with no
//! work for a step still takes the step as a no-op.
//!
//! A step that calls for a load ends the pass (design D3), as the Shows root
//! load returned after `fetch_series_detail`, so no two steps start their
//! requests in one pass. A step reached in a later pass keeps its own
//! idempotent guard, so a repaint never repeats a request.
//!
//! Two callers reach the pass: the `mbv-gui` crate's frame path, through
//! [`GuiCore::ensure_gui_active_destination`], and the destination's open step,
//! after its user-action work (design D2, D4). A collection command can name
//! an Audiobooks or Podcasts library the tab is not on, so the driver itself
//! holds the active-tab guard for those two kinds.

use std::collections::HashSet;

use crate::gui_core::GuiCollectionSet;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_queue::ServiceKind;

use super::GuiDestinationKind;
use super::store::GuiGroupAlbums;
use super::tabs::MusicDestination;

/// What one load step leaves for the rest of the pass (design D3): the step
/// that calls for a load ends the pass, so the driver never starts two
/// requests in one pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GuiStepOutcome {
    /// The step called for a load, so the pass ends here.
    LoadStarted,
    /// The step called for no load, so the next step runs.
    Continue,
}

/// The three load steps one GUI Library destination takes, in the one order
/// every destination shares (design D1). A step a destination has no work for
/// keeps its default no-op; the driver's exhaustive match on
/// `GuiDestinationKind` is what makes a new destination state its site.
pub(crate) trait GuiDestinationLoads {
    /// Start the destination's root list load, or do nothing when the root is
    /// already loaded, in flight, or owned by another path.
    fn ensure_root(&self, _app: &mut App, _gui: &mut GuiClientState) -> GuiStepOutcome {
        GuiStepOutcome::Continue
    }

    /// Start the load the root list's selection needs, or do nothing when the
    /// selection is already loaded or in flight.
    fn ensure_selection(&self, _app: &mut App, _gui: &mut GuiClientState) -> GuiStepOutcome {
        GuiStepOutcome::Continue
    }

    /// Start the content that depends on the selection, or do nothing when the
    /// dependency is already loaded or in flight. It is the last step, so it
    /// reports nothing.
    fn ensure_dependents(&self, _app: &mut App, _gui: &mut GuiClientState) {}
}

impl GuiCore {
    /// Run the one ordered load pass for `kind` (design D1): resolve the
    /// destination to its site value, then run that site's three steps in
    /// order. The match is exhaustive and has no wildcard arm, so a new
    /// destination kind does not compile until it names its site. The shell
    /// loaders of Audiobooks and Podcasts read the active tab's browse state,
    /// and a collection command can carry a stale frame's destination, so
    /// those two kinds run only for a library of their kind that is the active
    /// tab.
    pub(crate) fn ensure_gui_destination(&mut self, kind: GuiDestinationKind) {
        let app = &mut self.app;
        let gui = &mut self.gui;
        match kind {
            GuiDestinationKind::Home => run_gui_destination_loads(app, gui, &HomeLoads),
            GuiDestinationKind::Music { dest } => {
                run_gui_destination_loads(app, gui, &MusicLoads { dest });
            }
            GuiDestinationKind::Shows { lib_idx } => {
                run_gui_destination_loads(app, gui, &ShowsLoads { lib_idx });
            }
            GuiDestinationKind::Library { lib_idx } => {
                run_gui_destination_loads(app, gui, &EmbyLoads { lib_idx });
            }
            GuiDestinationKind::Audiobooks { lib_idx } => {
                if app.active_audiobookshelf_library_index() == Some(lib_idx)
                    && super::audiobooks::abs_book_library(app, lib_idx)
                {
                    run_gui_destination_loads(app, gui, &AudiobooksLoads { lib_idx });
                }
            }
            GuiDestinationKind::Podcasts { lib_idx } => {
                if app.active_audiobookshelf_library_index() == Some(lib_idx)
                    && super::podcasts::podcast_library(app, lib_idx)
                {
                    run_gui_destination_loads(app, gui, &PodcastsLoads { lib_idx });
                }
            }
            GuiDestinationKind::Feeds => run_gui_destination_loads(app, gui, &FeedsLoads),
        }
    }

    /// Run the presented destination's one ordered load pass (design D2): the
    /// `mbv-gui` crate's frame path makes this one call before it builds its
    /// sections, so no section starts a load of its own. A session that
    /// presents no destination loads nothing, and the pass runs for the active
    /// destination only, whose steps then hold their own idempotent guards.
    /// It returns that destination, so the caller does not resolve it again.
    ///
    /// The pass reconciles the destination mapping first (change
    /// `aggregate-libraries` design D2): a runtime membership change clears the
    /// affected destination's per-destination state before any step reads it,
    /// so the pass never loads for a selection the new membership invalidated.
    /// It then lands the tab on a presented destination when the active
    /// library left the mapping, so a hidden library never leaves the section
    /// unpresented. It takes the item an item-targeted navigation landed on
    /// (design D6) last: the destination presents that member and its own
    /// selection re-anchors to the landed item, so the next frame paints the
    /// navigated place and not the destination's first row.
    pub fn ensure_gui_active_destination(&mut self) -> Option<GuiDestinationKind> {
        super::aggregate::sync_destination_members(&mut self.app, &mut self.gui);
        self.land_unpresented_active_library();
        if let Some(landed) = self.app.take_navigated_library() {
            super::aggregate::check_navigated_member(&mut self.app, &mut self.gui, landed);
            reanchor_landed_item(&mut self.app, &mut self.gui, landed);
        }
        // A Subsonic item's "Go to Library" resolved from the item alone
        // (change `add-subsonic-service`, design D13): the core settled the tab
        // on the item's folder, and the landing names its album and track.
        if let Some(landing) = self.app.take_music_landing() {
            apply_music_landing(&mut self.app, &mut self.gui, landing);
        }
        let kind = super::tabs::active_destination(&self.app)?;
        self.ensure_gui_destination(kind);
        Some(kind)
    }
}

/// Present a Subsonic Music landing (change `add-subsonic-service`, design
/// D13): the item's album becomes the destination's pick and its track the
/// selected row of the album's tracklist, so the next frame paints the album
/// the queue row named with that track filled.
///
/// An aggregate destination opens with the item's folder as its only checked
/// member. A destination that names one folder already holds that folder, so
/// its own collection selection stays as the user left it. The album's
/// tracklist loads through the destination's Service, so the selected row
/// paints once the tracks are available.
pub(crate) fn apply_music_landing(
    app: &mut App,
    gui: &mut GuiClientState,
    landing: mbv_client_core::state::events::MusicLanding,
) {
    let member = MusicDestination::subsonic(landing.folder_index);
    let dest = super::aggregate::music_destination_of(app, member);
    if super::aggregate::music_aggregate_members(app, dest).is_some() {
        super::store::install_library_collection(
            app,
            gui,
            dest,
            GuiCollectionSet::Checked(vec![landing.library_id.clone()]),
        );
    }
    install_navigated_album(app, gui, dest, landing.album_id.clone());
    gui.music_track_picks
        .insert((dest, landing.album_id.clone()), landing.track_id.clone());
    super::item_actions::load_music_album_tracks(app, member, vec![landing.album_id]);
}

/// Re-anchor the destination's own selection to the item an item-targeted
/// navigation landed on (the `item-library-navigation` "Retained destinations
/// re-anchor to the navigation" rule, applied to the GUI's own selection
/// stores). A landing moves the App's browse cursor, but the GUI paints its
/// destinations from `GuiClientState`, so without this step a Go to Library or
/// a Home Hero title link would land the right library on the wrong row.
///
/// The landed item is the target level's resting row: the series on a TV
/// landing, the album on a grouped Music landing, and the item itself on a
/// plain Emby landing. The pick installs under the destination's lead, because
/// a member of an aggregate destination paints through the lead's selection.
pub(crate) fn reanchor_landed_item(app: &mut App, gui: &mut GuiClientState, member: usize) {
    let Some(item_id) = app.emby_library_resting_item_id(member) else {
        return;
    };
    let lead = super::aggregate::destination_of(app, member).unwrap_or(member);
    match super::launch::destinations::emby_destination_kind(app, lead) {
        GuiDestinationKind::Shows { lib_idx } => {
            // A landed series lives in the All tree, so a New, Upcoming, or
            // Favourites view the library last showed gives way to All.
            gui.library_views
                .insert(lib_idx, super::GuiLibraryView::All);
            let entry = gui.tv_shows.entry(lib_idx).or_default();
            if entry.series_id.as_deref() != Some(item_id.as_str()) {
                entry.season_id = None;
            }
            entry.series_id = Some(item_id);
        }
        GuiDestinationKind::Music { dest } => {
            install_navigated_album(app, gui, dest, item_id);
        }
        GuiDestinationKind::Library { lib_idx } => {
            gui.emby_libs.entry(lib_idx).or_default().picked_row = Some(item_id);
        }
        // A navigation lands only on an Emby library, so no other destination
        // kind can occur here.
        GuiDestinationKind::Home
        | GuiDestinationKind::Audiobooks { .. }
        | GuiDestinationKind::Podcasts { .. }
        | GuiDestinationKind::Feeds => {}
    }
}

/// Install the landed album as the grouped Music destination's pick: the one
/// checked group's kept pick, else the session's union pick — the two stores
/// `picked_album_id` reads. The artist page ends first, as it does on an album
/// press, so the page cannot hide the album the navigation landed on.
fn install_navigated_album(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    album_id: String,
) {
    gui.music_artist_pages.remove(&dest);
    let single_group = match super::projection::effective_music_set(app, gui, dest).as_ref() {
        GuiCollectionSet::Checked(keys) if keys.len() == 1 => keys.first().cloned(),
        _ => None,
    };
    match single_group {
        Some(group_id) => {
            gui.library_picks.insert((dest, group_id), album_id);
        }
        None => {
            gui.music_union_picks.insert(dest, album_id);
        }
    }
}

/// Run one site's steps in the shared order (design D1): root, then selection,
/// then dependents, stopping at the first step that calls for a load (design
/// D3). This is the only place the order lives; every destination reaches it
/// through [`GuiCore::ensure_gui_destination`]. It takes the `App` the sites
/// step over, so it stays a core driver and never a GUI-core method.
pub(crate) fn run_gui_destination_loads<L: GuiDestinationLoads>(
    app: &mut App,
    gui: &mut GuiClientState,
    loads: &L,
) {
    if loads.ensure_root(app, gui) == GuiStepOutcome::LoadStarted {
        return;
    }
    if loads.ensure_selection(app, gui) == GuiStepOutcome::LoadStarted {
        return;
    }
    loads.ensure_dependents(app, gui);
}

/// Whether an Audiobookshelf catalog (book or show list) is unloaded in a shape
/// a catalog load may start from (design D3, Risks): an empty list, a zero
/// total, no page in flight, no replacement batch collecting, and no failed
/// mark. The in-flight page marks count as unloaded's negation, because the
/// startup chain's first page is already walking and a load beside it would
/// start a second chain.
///
/// The failed mark is load-bearing: a failed fetch records `state.error` and
/// aborts the replacement batch, which leaves the list empty, the total zero,
/// and no page in flight, so without the mark a repaint would retry the failed
/// chain every frame. An open clears the mark (design D4); a repaint never
/// does. Both catalog kinds call this one rule from their root step, so the
/// two starts cannot drift.
pub(in crate::gui_core::gui_library) fn catalog_unloaded(
    list_empty: bool,
    total: usize,
    loading_pages: &HashSet<usize>,
    no_replacement: bool,
    no_error: bool,
) -> bool {
    list_empty && total == 0 && loading_pages.is_empty() && no_replacement && no_error
}

/// The Home destination's site: Home rows arrive with the shared Home data,
/// so every step is a no-op.
#[derive(Debug)]
struct HomeLoads;

impl GuiDestinationLoads for HomeLoads {}

/// The Music destination's site (design D3): an aggregate destination's root
/// step opens its selected members through the core's own library-open intents,
/// and the selection step fans the shown collections' album fetches out per
/// source — a single library's groups under the library's index, an
/// aggregate's members under each member's own index and library id
/// (change `aggregate-libraries` design D3). The shared startup fetch owns a
/// single library's groups catalog, so its root keeps the no-op.
///
/// The Service decides what a group and an album load is (change
/// `add-subsonic-service` design D13): an Emby destination opens its members
/// through the core's library intents, and a Subsonic one takes the album-only
/// shape of its aggregate members and reads a folder's own group listing.
#[derive(Debug)]
struct MusicLoads {
    dest: MusicDestination,
}

impl GuiDestinationLoads for MusicLoads {
    /// Open the aggregate destination's selected members through the core's
    /// own library-open intents (change `aggregate-libraries` design D3): each
    /// selected member takes the album-only shape intent, and while its nav
    /// stack holds no level the activation the tab-open path itself runs, whose
    /// one-time initial load fetches the member's root. Every member opens,
    /// because the destination lists every collection (change
    /// `tree-accordion-library-roots` design D6); a single library opens
    /// nothing here. The step is its own load-once guard: the intent is a set
    /// insert and an opened library's activation is a no-op, so a repaint
    /// re-opens nothing. A pass that opened a member ends here, so the
    /// members' album fetches start on later passes, one at a time.
    fn ensure_root(&self, app: &mut App, _gui: &mut GuiClientState) -> GuiStepOutcome {
        match self.dest.service {
            ServiceKind::Emby => emby_music_root(app, self.dest),
            ServiceKind::Subsonic => subsonic_music_root(app, self.dest),
            // The Audiobookshelf Service holds books and podcasts and never a
            // Music library, so its root has no Music work.
            ServiceKind::Audiobookshelf => GuiStepOutcome::Continue,
        }
    }

    /// Start the shown collections' album fetches when the store holds no list
    /// for them (design D5, gui-collection-dropdown design D1): the frame path
    /// runs this for the Music destination, so All's and every checked
    /// collection's list loads without a pick. A single library's sources are
    /// its groups under the library's own destination; an aggregate's are its
    /// selected members under each member's own destination and library id, so
    /// the fetches fan out per member source. One fetch runs at a time per
    /// source: the next source's fetch starts on a later pass, when the
    /// previous one landed. A failed fetch is not retried here: a pass never
    /// re-issues it, so a hard failure does not retry on every paint; a
    /// selection change through
    /// [`GuiCore::install_gui_library_collection`] drops the selection's failed
    /// marks, so the next pass starts their fetches again.
    fn ensure_selection(&self, app: &mut App, gui: &mut GuiClientState) -> GuiStepOutcome {
        let sources = super::projection::music_source_keys(app, self.dest);
        let stored = |store: MusicDestination, key: &str| {
            gui.music_albums
                .get(&store)
                .and_then(|groups| groups.get(key))
        };
        if sources
            .iter()
            .any(|(store, key)| matches!(stored(*store, key), Some(GuiGroupAlbums::Loading)))
        {
            return GuiStepOutcome::Continue;
        }
        let Some((store_dest, key)) = sources
            .into_iter()
            .find(|(store, key)| stored(*store, key).is_none())
        else {
            return GuiStepOutcome::Continue;
        };
        super::store::fetch_group_albums(app, gui, store_dest, &key);
        GuiStepOutcome::LoadStarted
    }

    /// Start the track loads of the shown artist page's albums
    /// (gui-music-artist-page design D3): the loads are the core's bounded,
    /// deduplicated per-album fan-out, so a repaint starts no second request,
    /// and a page a collection change widened loads the albums the union
    /// grew by. Nothing loads while no page shows — the album rows' own
    /// opens and the pick's fetch own their loads.
    fn ensure_dependents(&self, app: &mut App, gui: &mut GuiClientState) {
        let album_ids = super::projection::artist_page_album_ids(app, gui, self.dest);
        if album_ids.is_empty() {
            return;
        }
        super::item_actions::load_music_album_tracks(app, self.dest, album_ids);
    }
}

/// The Emby Music destination's root step (change `aggregate-libraries` design
/// D3): each selected member of an aggregate takes the album-only shape and
/// the core's own open intent, one member per pass. A single library has no
/// root work, because the shared startup fetch owns its groups catalog.
fn emby_music_root(app: &mut App, dest: MusicDestination) -> GuiStepOutcome {
    let Some(lib_idx) = dest.emby_library_index() else {
        return GuiStepOutcome::Continue;
    };
    if super::aggregate::aggregate_members(app, lib_idx).is_none() {
        return GuiStepOutcome::Continue;
    }
    let sources = super::projection::music_source_keys(app, dest);
    let mut opened = false;
    for (member, member_id) in sources {
        let Some(member_idx) = member.emby_library_index() else {
            continue;
        };
        app.set_library_music_album_only(&member_id);
        if app.emby_library_level(member_idx).is_none() {
            app.activate_library_position(member_idx);
            opened = true;
        }
    }
    if opened {
        GuiStepOutcome::LoadStarted
    } else {
        GuiStepOutcome::Continue
    }
}

/// The Subsonic Music destination's root step (change `add-subsonic-service`
/// design D13): an aggregate's member folders take the album-only shape, and a
/// single folder in the group shape starts its own `getIndexes` read, which
/// names the groups the selection lists. The album-only shape's one group is
/// the folder itself, so the read never runs for it. The core owns both marks
/// the step reads: a landed listing — a folder the server reports no group for
/// included — is settled, and the core's in-flight mark makes the start one
/// request per folder.
fn subsonic_music_root(app: &mut App, dest: MusicDestination) -> GuiStepOutcome {
    let Some(library) = dest.library_ref(app) else {
        return GuiStepOutcome::Continue;
    };
    if let Some(members) = super::aggregate::music_aggregate_members(app, dest) {
        for member in members {
            if let Some(member_library) = member.library_ref(app) {
                app.set_library_music_album_only(&member_library.library_id);
            }
        }
        return GuiStepOutcome::Continue;
    }
    if app.music_groups_landed(&library) {
        return GuiStepOutcome::Continue;
    }
    app.music_fetch_groups(&library);
    GuiStepOutcome::LoadStarted
}

/// The Shows destination's site (design D3): the root step starts the All
/// series list when the library holds none, the selection step starts the
/// default series' detail, and the dependents step starts the selected
/// season's episodes once that detail is cached.
///
/// An aggregate Shows destination takes its root step over the checked
/// members instead (change `aggregate-libraries` design D4): each member
/// settles its own All series root through the same activation and All-mode
/// path, one member per pass. The selection and dependent steps read the
/// union projection (`shows_default_series`), so they work from the members'
/// merged series roots.
#[derive(Debug)]
struct ShowsLoads {
    lib_idx: usize,
}

impl GuiDestinationLoads for ShowsLoads {
    fn ensure_root(&self, app: &mut App, gui: &mut GuiClientState) -> GuiStepOutcome {
        // The destination's own library, or each checked member of an
        // aggregate, settles its All series root: one library per pass, so two
        // roots never load together, and a library whose root already rests in
        // All is left alone (design D4).
        let Some(source) = super::emby_aggregate::scope_members(app, gui, self.lib_idx)
            .into_iter()
            .find(|source| super::shows_projection::items::shows_root_needs_load(app, *source))
        else {
            return GuiStepOutcome::Continue;
        };
        super::tv::load_shows_root(app, source);
        GuiStepOutcome::LoadStarted
    }

    fn ensure_selection(&self, app: &mut App, gui: &mut GuiClientState) -> GuiStepOutcome {
        let Some(series_id) =
            super::shows_projection::items::shows_default_series(app, gui, self.lib_idx)
        else {
            return GuiStepOutcome::Continue;
        };
        if app.series_detail(&series_id).is_some() {
            return GuiStepOutcome::Continue;
        }
        app.fetch_series_detail(&series_id);
        GuiStepOutcome::LoadStarted
    }

    fn ensure_dependents(&self, app: &mut App, gui: &mut GuiClientState) {
        let Some(series_id) =
            super::shows_projection::items::shows_default_series(app, gui, self.lib_idx)
        else {
            return;
        };
        let Some(season_id) = super::shows_projection::hero::shows_selected_season(
            app,
            gui,
            self.lib_idx,
            &series_id,
        ) else {
            return;
        };
        app.fetch_series_season_episodes(series_id, season_id);
    }
}

/// The plain Emby library destination's site (design D3): a plain library's
/// root step fetches its root list, and a feed-view library's selection step
/// fetches the first target of its checked set. A library is one kind or the
/// other, so the two steps never both have work.
///
/// A non-Music aggregate destination takes the same two steps over its checked
/// members instead (change `aggregate-libraries` design D4): the root step
/// opens the members, one per pass, and the selection step starts their
/// root-list fetches, one per pass, so the union list's own stores fill without
/// a parallel load per member.
#[derive(Debug)]
struct EmbyLoads {
    lib_idx: usize,
}

impl GuiDestinationLoads for EmbyLoads {
    fn ensure_root(&self, app: &mut App, gui: &mut GuiClientState) -> GuiStepOutcome {
        if !super::emby::emby_library(app, self.lib_idx) {
            return GuiStepOutcome::Continue;
        }
        if super::emby_aggregate::is_member_aggregate(app, self.lib_idx) {
            // All opens every member and a checked set only its members; one
            // open per pass keeps each member's own root load alone.
            if super::emby_aggregate::open_checked_member(app, gui, self.lib_idx) {
                return GuiStepOutcome::LoadStarted;
            }
            return GuiStepOutcome::Continue;
        }
        if app.is_feed_home_video_library(self.lib_idx) {
            return GuiStepOutcome::Continue;
        }
        super::emby::fetch_emby_root_items(app, gui, self.lib_idx);
        GuiStepOutcome::LoadStarted
    }

    fn ensure_selection(&self, app: &mut App, gui: &mut GuiClientState) -> GuiStepOutcome {
        if !super::emby::emby_library(app, self.lib_idx) {
            return GuiStepOutcome::Continue;
        }
        if super::emby_aggregate::is_member_aggregate(app, self.lib_idx) {
            // The union list reads every checked member's own root store, so
            // each member gets its own completion fetch, one per pass.
            if super::emby_aggregate::ensure_checked_member_root(app, gui, self.lib_idx) {
                return GuiStepOutcome::LoadStarted;
            }
            return GuiStepOutcome::Continue;
        }
        if !app.is_feed_home_video_library(self.lib_idx) {
            return GuiStepOutcome::Continue;
        }
        super::emby::ensure_emby_feed_fetch(app, gui, self.lib_idx);
        GuiStepOutcome::LoadStarted
    }
}

/// The Audiobooks destination's site (design D3): the root step starts the
/// book catalog's refresh when the catalog is unloaded in a loadable shape,
/// the selection step starts the effective pick's detail load, and the
/// dependents step has no work.
#[derive(Debug)]
struct AudiobooksLoads {
    lib_idx: usize,
}

impl GuiDestinationLoads for AudiobooksLoads {
    fn ensure_root(&self, app: &mut App, _gui: &mut GuiClientState) -> GuiStepOutcome {
        if !super::audiobooks::abs_catalog_needs_load(app, self.lib_idx) {
            return GuiStepOutcome::Continue;
        }
        app.audiobookshelf_book_refresh();
        GuiStepOutcome::LoadStarted
    }

    fn ensure_selection(&self, app: &mut App, gui: &mut GuiClientState) -> GuiStepOutcome {
        if let Some(book_id) = super::audiobooks::abs_effective_pick(app, gui, self.lib_idx) {
            app.start_audiobookshelf_book_detail(book_id);
        }
        GuiStepOutcome::Continue
    }
}

/// The Podcasts destination's site (design D3): the root step starts the show
/// list's refresh when the list is unloaded in a loadable shape, the selection
/// step commits the checked shows' scope, and the dependents step starts All's
/// shelf fetch and the bounded per-show fan-out.
#[derive(Debug)]
struct PodcastsLoads {
    lib_idx: usize,
}

impl GuiDestinationLoads for PodcastsLoads {
    fn ensure_root(&self, app: &mut App, _gui: &mut GuiClientState) -> GuiStepOutcome {
        if !super::podcasts::podcast_catalog_needs_load(app, self.lib_idx) {
            return GuiStepOutcome::Continue;
        }
        app.audiobookshelf_refresh(false);
        GuiStepOutcome::LoadStarted
    }

    fn ensure_selection(&self, app: &mut App, gui: &mut GuiClientState) -> GuiStepOutcome {
        super::podcasts::commit_podcast_effective_scope(app, gui, self.lib_idx);
        GuiStepOutcome::Continue
    }

    fn ensure_dependents(&self, app: &mut App, gui: &mut GuiClientState) {
        super::podcasts::ensure_podcast_dependents(app, gui, self.lib_idx);
    }
}

/// The Feeds destination's site (design D3): the shared startup fetch owns the
/// feed entries, so every step is a no-op.
#[derive(Debug)]
struct FeedsLoads;

impl GuiDestinationLoads for FeedsLoads {}
