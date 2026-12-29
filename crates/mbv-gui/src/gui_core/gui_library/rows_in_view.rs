//! The Library rows in view (gui-delineated-rows design D7): the stable row ids
//! the window last painted, the row art source each id names, and the `Row`
//! fetches the Client core queues for them once navigation is idle.
//!
//! The window knows which rows it paints and the core knows which image each
//! row needs, so one command (`GuiLibraryCommand::RowsInView`) carries the ids
//! and no coordinates. A row that leaves the view before its fetch starts is
//! dropped by the cache's replaced row queue (design D7), and an interrupted
//! key retries only while its row is still in the stored set (invariant 27).
//!
//! The stored set and the queueing step are GUI-only, so they are `impl
//! GuiCore` entries; the row source lookups read the `App` alone, so they stay
//! free functions the stores seam and the projections also call (design D4,
//! task 7.4).

use mbv_emby_model::EmbyItem;
use mbv_images::ImageFetchReq;
use mbv_queue::QueueItem;

use super::GuiRowArtScope;
use super::artwork::{
    ARTIST_NAME_ROW_ID_PREFIX, GuiRowSource, artist_id_row_source, artist_row_source,
    audiobookshelf_updated_at_ms, catalog_book_row_source, emby_row_source, episode_row_source,
    feed_row_source, filesystem_cover_id_row_source, opds_cover_row_source, queue_item_row_source,
    row_fetch_req, subsonic_cover_id_row_source, upcoming_row_source as upcoming_source,
};
use super::feeds_projection::{GuiFeedEntryId, feed_entry_matches};
use super::home::GuiHomeRowId;
use super::library_presentation::{LibraryPresentation, library_presentation};
use super::list_layout::{GuiLayoutList, GuiListLayout, list_layout};
use super::podcasts_projection::GuiPodcastEpisodeId;
use super::podcasts_projection::keys::PodcastRowKey;
use super::shows_projection::keys::{ShowsPick, premiere_key, row_pick};
use crate::bridge::frame::summary::GuiSummaryMode;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_client_core::dispatch::library::artist_lookup::ArtistNameLookup;

impl GuiCore {
    /// Store one `RowsInView` set and queue its fetches once navigation is idle
    /// (design D7): the set replaces the scope's previous one and the waiting
    /// row fetches with it, the navigation clock closes the idle gate as a
    /// scroll does, and the idle pass — here or on the deadline mark — resolves
    /// each row's source.
    pub(crate) fn apply_gui_rows_in_view(&mut self, scope: GuiRowArtScope, ids: Vec<String>) {
        let app = &mut self.app;
        let gui = &mut self.gui;
        // The reported rows resolve once: their cache keys are the reads they
        // already are, and their warm hits start from the same requests, so a
        // scroll scans the stored rows once instead of twice.
        let reported = scope_row_fetches_for(app, gui, scope, &ids);
        for req in &reported {
            app.touch_row_image(&req.cache_key);
        }
        gui.rows_in_view.insert(scope, ids);
        app.stamp_navigation();
        app.drop_pending_row_fetches();
        warm_row_fetches(app, gui, scope, reported);
        queue_in_view_row_fetches(app, gui);
    }

    /// Queue a `Row` fetch for every in-view row of the active list (design D7):
    /// the idle pass and the interrupted-key retry (invariant 27) both run it.
    /// Nothing queues while navigation is in flight, and a row whose artwork
    /// policy declares no source makes no request.
    pub fn gui_queue_in_view_row_fetches(&mut self) {
        queue_in_view_row_fetches(&mut self.app, &mut self.gui);
    }
}

/// Queue a `Row` fetch for every in-view row of the lists the active
/// destination paints (design D7, and design D5 of `library-summary-panel` for
/// the panel's own scope): the main list's rows and, when the destination
/// paints a summary panel, the panel's rows. One `fetch_row_images` pass
/// replaces the waiting queue with both sets, so neither surface cancels the
/// other's pending fetches.
pub(crate) fn queue_in_view_row_fetches(app: &mut App, gui: &mut GuiClientState) {
    if !app.navigation_idle() || !app.image_cache().protocol_enabled() {
        return;
    }
    if let Some(requests) = in_view_row_requests(app, gui) {
        app.fetch_row_images(requests);
    }
}

/// Start the in-view rows the disk cache already holds, without the idle wait:
/// the wait guards the network against a scroll's fetch storm, and a local read
/// costs none of that, so a warm library paints its art at once. `reported`
/// holds the requests of the scope the caller just resolved, so only the other
/// scope the destination paints is looked up here.
fn warm_row_fetches(
    app: &mut App,
    gui: &mut GuiClientState,
    reported_scope: GuiRowArtScope,
    reported: Vec<ImageFetchReq>,
) {
    if !app.image_cache().protocol_enabled() {
        return;
    }
    // The panel and the main list paint beside each other, so a set either one
    // reports warms the other's rows too.
    let other = if reported_scope == GuiRowArtScope::Summary {
        row_art_scope(app).and_then(|main| scope_row_fetches(app, gui, main))
    } else {
        scope_row_fetches(app, gui, GuiRowArtScope::Summary)
    };
    let mut requests = reported;
    requests.extend(other.unwrap_or_default());
    if !requests.is_empty() {
        app.fetch_warm_row_images(requests);
    }
}

/// The `Row` requests of both scopes the active destination paints, or `None`
/// for a destination that paints no rows.
fn in_view_row_requests(app: &mut App, gui: &mut GuiClientState) -> Option<Vec<ImageFetchReq>> {
    let main = row_art_scope(app)?;
    let mut requests = scope_row_fetches(app, gui, main);
    // A summary set exists only while the panel paints its rows, so the stored
    // set is the panel's own presentation signal.
    if let Some(summary) = scope_row_fetches(app, gui, GuiRowArtScope::Summary) {
        requests.get_or_insert_default().extend(summary);
    }
    // A destination that paints no rows at all keeps the waiting fetches it
    // already has, as it did while one scope decided the pass.
    requests
}

/// The `Row` fetches one stored set names (design D7), or `None` while the
/// scope holds no set.
fn scope_row_fetches(
    app: &mut App,
    gui: &GuiClientState,
    scope: GuiRowArtScope,
) -> Option<Vec<ImageFetchReq>> {
    let ids = gui.rows_in_view.get(&scope)?.clone();
    Some(scope_row_fetches_for(app, gui, scope, &ids))
}

/// The `Row` fetches `ids` name in `scope`: a row whose artwork policy declares
/// no source makes no request, so the ids a source resolves nothing for cost
/// nothing.
fn scope_row_fetches_for(
    app: &mut App,
    gui: &GuiClientState,
    scope: GuiRowArtScope,
    ids: &[String],
) -> Vec<ImageFetchReq> {
    if scope == GuiRowArtScope::Music {
        for name in ids
            .iter()
            .filter_map(|id| id.strip_prefix(ARTIST_NAME_ROW_ID_PREFIX))
        {
            ArtistNameLookup::request(app, name);
        }
    }
    let layout = scope_layout(app, gui, scope);
    ids.iter()
        .filter_map(|id| row_source(app, gui, scope, id))
        .filter_map(|source| row_fetch_req(app, layout, &source))
        .collect()
}

/// The List layout whose row image size the rows in view of `scope` take
/// (design D10): the layout of the flat list the active destination paints, so
/// a row requests the size its own list paints. The scopes that paint a tree or
/// a list that offers no layout carry none, and their rows stay Compact. The
/// summary panel's rows take [`summary_row_layout`]'s answer for the panel's
/// mode, the same helper its destinations' row art reads (design D5 of
/// `library-summary-panel`), so a carousel card's read and its fetch address one
/// cache key.
fn scope_layout(app: &App, gui: &GuiClientState, scope: GuiRowArtScope) -> Option<GuiListLayout> {
    let list = match scope {
        GuiRowArtScope::Home => GuiLayoutList::Home,
        GuiRowArtScope::Emby => {
            let lib_idx = active_library_index(app)?;
            // The Movies grouped tree paints Compact rows (change
            // `movies-grouped-tree-view` design D6); `hero_layout` carries that rule.
            let presentation = library_presentation(app, lib_idx);
            return super::movies_projection::hero_layout(app, gui, lib_idx, presentation);
        }
        GuiRowArtScope::Summary => {
            return super::list_layout::summary_row_layout(active_summary_mode(app, gui));
        }
        GuiRowArtScope::Audiobooks => {
            GuiLayoutList::Audiobooks(super::audiobooks_projection::audiobooks_destination(app)?)
        }
        GuiRowArtScope::Feeds => GuiLayoutList::Feeds,
        // The Podcasts tree paints compact rows (change
        // `podcasts-grouped-tree-view` design D4), as Music and Shows do.
        GuiRowArtScope::Music | GuiRowArtScope::Shows | GuiRowArtScope::Podcasts => {
            return None;
        }
        // The Books catalog offers no List layout switch, and a cover's own URL
        // is its key, so its rows take no size class either.
        GuiRowArtScope::Opds => return None,
    };
    list_layout(app, gui, list)
}

/// The summary mode the active destination's panel paints (design D5, D6): the
/// panel's stored mode for the destination's stable identity, and the default
/// `Carousel` for a destination whose identity does not resolve yet, as the
/// panel's frame reads it.
fn active_summary_mode(app: &App, gui: &GuiClientState) -> GuiSummaryMode {
    super::tabs::active_destination(app)
        .and_then(|destination| super::launch::destinations::destination_identity(app, destination))
        .map_or_else(GuiSummaryMode::default, |identity| {
            gui.summary_mode(&identity)
        })
}

/// The scope whose rows the active destination paints (design D7): the list
/// that reports rows in view, so a stored set of another destination's list
/// queues nothing. A plain Emby library's flat list is its destination's own
/// main list, so its rows carry the destination's main scope.
fn row_art_scope(app: &App) -> Option<GuiRowArtScope> {
    Some(match super::tabs::active_destination(app)? {
        super::GuiDestinationKind::Home => GuiRowArtScope::Home,
        super::GuiDestinationKind::Music { .. } => GuiRowArtScope::Music,
        super::GuiDestinationKind::Shows { .. } => GuiRowArtScope::Shows,
        super::GuiDestinationKind::Library { .. } => GuiRowArtScope::Emby,
        super::GuiDestinationKind::Audiobooks { .. } => GuiRowArtScope::Audiobooks,
        super::GuiDestinationKind::Podcasts { .. } => GuiRowArtScope::Podcasts,
        // The Books catalog's rows are its books' covers (change
        // `add-opds-ebook-reader`, design D4).
        super::GuiDestinationKind::Books => GuiRowArtScope::Opds,
        super::GuiDestinationKind::Feeds => GuiRowArtScope::Feeds,
    })
}

/// The row art source an in-view row's stable id names in `scope` (design
/// D5): the App's own data resolves the id, so the window sends no source.
fn row_source(
    app: &App,
    gui: &GuiClientState,
    scope: GuiRowArtScope,
    id: &str,
) -> Option<GuiRowSource> {
    match scope {
        GuiRowArtScope::Home => home_row_source(app, id),
        GuiRowArtScope::Emby => emby_list_row_source(app, gui, id),
        GuiRowArtScope::Music => music_row_source(app, id),
        // The panel's rows name the branch-scoped keys the active destination
        // mints (design D5 of `library-summary-panel`), so its own reader names
        // them back. The Shows tree's rows are the Shows destination's alone.
        GuiRowArtScope::Shows => shows_row_source(app, gui, id),
        GuiRowArtScope::Summary => summary_row_source(app, gui, id),
        GuiRowArtScope::Podcasts => podcast_row_source(app, id),
        GuiRowArtScope::Audiobooks => {
            let lib_idx = super::audiobooks_projection::audiobooks_destination(app)?;
            let state = app.audiobookshelf_book_browse_state(lib_idx)?;
            let book = state.books.iter().find(|book| book.library_item_id == id)?;
            catalog_book_row_source(book)
        }
        // The catalog's rows are the books of the catalog, and a book row's key
        // carries the book's own stable id (change `add-opds-ebook-reader`,
        // design D4). A band or an author row names no art source.
        GuiRowArtScope::Opds => {
            let book = app.opds_catalog_book(super::opds_projection::book_id_of_row(id)?)?;
            opds_cover_row_source(book.cover_href.as_deref())
        }
        GuiRowArtScope::Feeds => {
            let entry = GuiFeedEntryId::decode(id)?;
            let entry = app
                .feeds_state()
                .all_entries
                .iter()
                .find(|candidate| feed_entry_matches(candidate, &entry))?;
            feed_row_source(entry)
        }
    }
}

/// The row art source of a plain Emby library list row (design D5): the active
/// library's own item, as the list's projection builds it.
fn emby_list_row_source(app: &App, gui: &GuiClientState, id: &str) -> Option<GuiRowSource> {
    let lib_idx = active_library_index(app)?;
    emby_row_source(&super::emby_projection::emby_item(app, gui, lib_idx, id)?)
}

/// The row art source of a summary panel card (design D5 of
/// `library-summary-panel`): the destination whose panel paints is the one that
/// minted the key, so its own reader names it back.
fn summary_row_source(app: &App, gui: &GuiClientState, row: &str) -> Option<GuiRowSource> {
    match super::tabs::active_destination(app)? {
        super::GuiDestinationKind::Shows { .. } => shows_row_source(app, gui, row),
        super::GuiDestinationKind::Podcasts { .. } => podcast_summary_row_source(app, row),
        super::GuiDestinationKind::Library { lib_idx } => {
            library_summary_row_source(app, gui, lib_idx, row)
        }
        // A destination that paints no panel mints no card key.
        super::GuiDestinationKind::Home
        | super::GuiDestinationKind::Music { .. }
        | super::GuiDestinationKind::Audiobooks { .. }
        | super::GuiDestinationKind::Books
        | super::GuiDestinationKind::Feeds => None,
    }
}

/// The row art source of an Emby library's panel card (design D5 of
/// `library-summary-panel`): which of the three library panels paints decides
/// the keys it mints — the grouped Movies tree's, the feed-view tree's, or the
/// plain flat list's.
fn library_summary_row_source(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    row: &str,
) -> Option<GuiRowSource> {
    match library_presentation(app, lib_idx) {
        LibraryPresentation::Flat => emby_summary_row_source(app, gui, row),
        LibraryPresentation::FeedTree => feed_summary_row_source(app, gui, row),
        LibraryPresentation::MoviesTree => movies_row_source(app, gui, row),
    }
}

/// The row art source of a Shows tree row (design D5), by its row key: a
/// premiere's series image, else the series' or episode's own image.
fn shows_row_source(app: &App, gui: &GuiClientState, row: &str) -> Option<GuiRowSource> {
    if let Some(premiere) = premiere_key(row) {
        return upcoming_row_source(app, premiere);
    }
    let item_id = match row_pick(row)? {
        ShowsPick::Series(id) | ShowsPick::Recent(id) | ShowsPick::FavouriteEpisode(id) => id,
        ShowsPick::Season { .. } | ShowsPick::TreeEpisode(_) => return None,
    };
    let lib_idx = active_shows_library_index(app)?;
    emby_row_source(&super::shows_projection::items::shows_item(
        app, gui, lib_idx, item_id,
    )?)
}

/// The row art source of a Movies summary row (design D5 of
/// `library-summary-panel`), by its branch-scoped key: the movie's own image, as
/// the grouped tree's letter rows and the flat list read it.
fn movies_row_source(app: &App, gui: &GuiClientState, row: &str) -> Option<GuiRowSource> {
    let item_id = super::movies_projection::keys::movies_item_id(row)?;
    let lib_idx = active_library_index(app)?;
    emby_row_source(&super::emby_projection::emby_item(
        app, gui, lib_idx, item_id,
    )?)
}

/// The row art source of a feed-view summary row (design D5 of
/// `library-summary-panel`), by its branch-scoped key: the video's own image, as
/// the tree's video rows read it.
fn feed_summary_row_source(app: &App, gui: &GuiClientState, row: &str) -> Option<GuiRowSource> {
    let item_id = super::emby_projection::feed_summary_video(row)?;
    let lib_idx = active_library_index(app)?;
    emby_row_source(&super::emby_projection::emby_item(
        app, gui, lib_idx, item_id,
    )?)
}

/// The row art source of a plain Emby summary row (design D5 of
/// `library-summary-panel`), by its branch-scoped key: the item's own image, as
/// the flat list's rows read it.
fn emby_summary_row_source(app: &App, gui: &GuiClientState, row: &str) -> Option<GuiRowSource> {
    let item_id = super::emby_projection::summary_item_id(row)?;
    let lib_idx = active_library_index(app)?;
    emby_row_source(&super::emby_projection::emby_item(
        app, gui, lib_idx, item_id,
    )?)
}

/// The row art source of a Music artist row (design D5): a Subsonic album
/// cover, a Service artist's own id, else the Emby artist item its name
/// resolves to.
fn music_row_source(app: &App, id: &str) -> Option<GuiRowSource> {
    filesystem_cover_id_row_source(id)
        .or_else(|| subsonic_cover_id_row_source(id))
        .or_else(|| artist_id_row_source(id))
        .or_else(|| {
            let name = id.strip_prefix(ARTIST_NAME_ROW_ID_PREFIX)?;
            ArtistNameLookup::item_id(app, name).map(artist_row_source)
        })
}

/// The row art source of a Shows Upcoming row: the premiere's series image.
fn upcoming_row_source(app: &App, id: &str) -> Option<GuiRowSource> {
    let premiere = app
        .tv_upcoming_premieres()
        .find(|premiere| premiere.stable_key() == id)?;
    let series = shows_series_item(app, premiere.series_id.as_str());
    Some(upcoming_source(premiere, series.as_ref()))
}

/// The row art source of a Podcasts episode row: the show's cover.
fn podcast_row_source(app: &App, id: &str) -> Option<GuiRowSource> {
    let lib_idx = active_podcast_library_index(app)?;
    podcast_episode_row_source(app, lib_idx, &GuiPodcastEpisodeId::decode(id)?)
}

/// The row art source of a Podcasts summary row (design D5 of
/// `library-summary-panel`), by its branch-scoped `Recent` key: the parent
/// show's cover, as the tree's episode rows read it.
fn podcast_summary_row_source(app: &App, row: &str) -> Option<GuiRowSource> {
    let lib_idx = active_podcast_library_index(app)?;
    let row: PodcastRowKey = row.parse().ok()?;
    podcast_episode_row_source(app, lib_idx, row.episode())
}

/// The row art source of the episode `episode` of the Podcasts library
/// `lib_idx`: its parent show's cover through the episode row source.
fn podcast_episode_row_source(
    app: &App,
    lib_idx: usize,
    episode: &GuiPodcastEpisodeId,
) -> Option<GuiRowSource> {
    let item = super::podcasts_projection::podcast_hero_item(app, lib_idx, episode)?;
    let updated_at = audiobookshelf_updated_at_ms(app, &item.library_item_id);
    episode_row_source(&item, updated_at)
}

/// The row art source of a Home row (design D5): the row's item through its
/// provider's artwork policy. The Home ids are the frame's own stable row
/// ids, so a stale set resolves nothing.
fn home_row_source(app: &App, id: &str) -> Option<GuiRowSource> {
    let item = home_row_item(app, id)?;
    queue_item_row_source(app, &item)
}

/// The Home row's item, as the projection builds it (design D12).
fn home_row_item(app: &App, id: &str) -> Option<QueueItem> {
    let continued = app
        .home_content()
        .continue_items
        .iter()
        .find(|item| GuiHomeRowId::Continue(item.id.clone()).rows_in_view_id() == id);
    if let Some(item) = continued {
        return Some(QueueItem::Emby(Box::new(item.clone())));
    }
    let now_secs = mbv_ui_model::feed_age::current_time_secs();
    app.home_recent_rows(now_secs)
        .into_iter()
        .find(|row| GuiHomeRowId::Recent(row.item.content_id()).rows_in_view_id() == id)
        .map(|row| row.item)
}

/// The Shows root list's series item `series_id` names, from any library's
/// root level: the declared tags a series row and an Upcoming row's series
/// image are addressed by.
pub(in crate::gui_core::gui_library) fn shows_series_item(
    app: &App,
    series_id: &str,
) -> Option<EmbyItem> {
    app.emby_libraries()
        .iter()
        .filter_map(|lib| lib.nav_stack.last())
        .flat_map(|level| level.items.iter())
        .find(|item| item.id == series_id && item.item_type == "Series")
        .cloned()
}

/// The active plain Emby library's index (design D7).
fn active_library_index(app: &App) -> Option<usize> {
    match super::tabs::active_destination(app) {
        Some(super::GuiDestinationKind::Library { lib_idx }) => Some(lib_idx),
        _ => None,
    }
}

/// The active Shows library's index (design D7).
fn active_shows_library_index(app: &App) -> Option<usize> {
    match super::tabs::active_destination(app) {
        Some(super::GuiDestinationKind::Shows { lib_idx }) => Some(lib_idx),
        _ => None,
    }
}

/// The active Podcasts library's index (design D7).
fn active_podcast_library_index(app: &App) -> Option<usize> {
    match super::tabs::active_destination(app) {
        Some(super::GuiDestinationKind::Podcasts { lib_idx }) => Some(lib_idx),
        _ => None,
    }
}
