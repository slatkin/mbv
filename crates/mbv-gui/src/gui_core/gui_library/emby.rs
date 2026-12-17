//! The GUI Library's plain Emby-library data path (add-gui-library-panel
//! design D12, row 8.1): the per-library selection the core owns (the picked
//! row, a feed-view library's open tree group, and that library's claim on its
//! fetched results with their failed targets — gui-collection-dropdown design
//! D2, D3; change `homevideos-grouped-tree-view` design D5), and the open,
//! select, refresh, and fetch actions the core's commands apply. A feed-view
//! library's open group reads and fills the shared `feed_home_video` cache
//! without writing its `selection`, so the TUI's own pill selection stays the
//! TUI's. The root-list store
//! follows the Music collection store's precedent (design D5): the TUI's root
//! path cannot serve a full flat list — a library over `LIBRARY_PILL_THRESHOLD`
//! is bucketed by letter range and a smaller one pages as its cursor moves —
//! so the store fetches the whole root list with `get_items_sorted`, paged to
//! completion, outside `nav_stack`. Every action runs the TUI's existing
//! loaders, so the two Clients cannot drift. The TUI never reads any of it.
//!
//! Every step is a free function over the `App` the GUI core owns and the GUI
//! Client's own state beside it, with the `GuiCore` entries as one-line calls
//! (design D4), so the load sites, the tree's resolver, and the projections
//! reach them through the two values they already hold.

use std::collections::HashSet;

use mbv_emby_model::EmbyItem;

use super::GuiEmbyFeedGroup;
use super::library_presentation::{LibraryPresentation, library_presentation};
use super::pick::Pick;
use super::tabs::GuiDestinationKind;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_client_core::state::library_fetch_events::LibraryFetchEvent;
use mbv_ui_model::feed::FeedHomeVideoSelection;

/// One plain Emby library's root list in the store (row 8.1): a library's
/// first open starts its fetch, a loaded list lives for the session, and a
/// failed list stays failed until the library is opened again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum GuiEmbyRootItems {
    /// The root-list fetch is in flight.
    Loading,
    /// The whole root list, paged to completion, in the server's `SortName`
    /// order.
    Loaded(Vec<EmbyItem>),
    /// The root-list fetch failed.
    Failed,
}

/// The GUI Library's own state per Emby library (row 8.1): the row the Hero
/// shows, by stable Service id, and a feed-view library's claim on that
/// library's fetched results. A feed-view library's open tree group is the
/// GUI's own store beside it (`GuiClientState::emby_feed_open_groups`), read
/// over the library tab's shared `feed_home_video` cache without writing its
/// `selection` — the TUI's selection stays the TUI's. A stored row its active
/// list no longer carries is hidden without being cleared, so the Hero returns
/// to it when the list lists the row again (`Pick::resolve`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiEmbyLibrarySelection {
    /// The row the Hero shows, by stable Service id: the stored pick while the
    /// active list still carries it ([`Pick::resolve`]).
    pub(crate) picked_row: Pick<String>,
    /// The Movies grouped tree's branch-scoped key of the row the user pressed:
    /// the band the highlight stays under. Only the tree reads it; it names the
    /// highlight while its movie is the pick, and is ignored otherwise.
    pub(crate) picked_band: Option<String>,
    /// The GUI's claim on a feed-view library's fetched results (design D2,
    /// D3): the frame path's shown pass marks it, so the result arm accepts a
    /// target the GUI's open group wants while the stored group stays absent
    /// until a user open or the launch restore installs one — a claim is not a
    /// choice, so a painted frame never blocks the saved group. A plain
    /// Emby library never sets it.
    pub feed_claim: Option<GuiEmbyFeedClaim>,
}

/// The GUI's claim on one feed-view library's fetched results (design D2,
/// D3), held beside that library's [`GuiEmbyLibrarySelection`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiEmbyFeedClaim {
    /// Targets whose fetch failed terminally: the shown pass's ensure step
    /// offers them again only after a user press clears the mark, so an
    /// automatic repaint never retries them.
    pub failed: HashSet<FeedHomeVideoSelection>,
}

impl GuiCore {
    /// Open the Emby library `lib_idx` (row 8.1; gui-one-destination-ensure
    /// design D4).
    pub fn gui_emby_open(&mut self, lib_idx: usize) {
        open_emby(&mut self.app, &mut self.gui, lib_idx);
    }

    /// Select the row the Hero shows (row 8.1).
    pub fn gui_emby_select(&mut self, lib_idx: usize, item_id: &str) {
        select_emby(&mut self.app, &mut self.gui, lib_idx, item_id);
    }

    /// Play the plain Emby-library row a command names (design D12, row 8.1).
    pub(in crate::gui_core::gui_library) fn play_gui_emby_item(
        &mut self,
        lib_idx: usize,
        item_id: &str,
    ) {
        play_emby_item(&mut self.app, &self.gui, lib_idx, item_id);
    }

    /// Add the plain Emby-library row to the queue (design D12, row 8.1)
    /// ahead of the resolved `before` anchor (`gui-native-drag-and-drop`
    /// design D12).
    pub(in crate::gui_core::gui_library) fn enqueue_gui_emby_item(
        &mut self,
        lib_idx: usize,
        item_id: &str,
        before: Option<u64>,
    ) {
        enqueue_emby_item(&mut self.app, &self.gui, lib_idx, item_id, before);
    }

    /// Refetch the feed-view library `lib_idx`'s open group (gui-list-header-
    /// buttons design D7a): the summary panel's `All` and favourites lists and
    /// the open folder band's. The root listing's own reload empties the feed
    /// cache when it lands, so the press's lists stay as they are until then
    /// and each refetches once after it (change `library-summary-panel` design
    /// D4).
    pub fn refresh_gui_feed_group(&mut self, lib_idx: usize) {
        super::emby_feed::refresh_open_feed_group(&mut self.app, &mut self.gui, lib_idx);
    }
}

/// Whether `lib_idx` names a plain Emby library destination (row 8.1): every
/// GUI Emby-library step's destination guard — an Emby library that is neither
/// a Grouped Music library nor a TV (Shows) library.
pub(in crate::gui_core::gui_library) fn emby_library(app: &App, lib_idx: usize) -> bool {
    app.emby_library_collection_type(lib_idx)
        .is_some_and(|collection_type| {
            !app.is_grouped_music_library(lib_idx) && collection_type != "tvshows"
        })
}

/// Open the Emby library `lib_idx` (row 8.1; gui-one-destination-ensure design
/// D4): the open clears the failed root mark a plain library's list may hold —
/// a failed list retries on an open, not on a repaint — and then runs the
/// destination's load pass, whose root step starts the root-list store's fetch
/// (the TUI path cannot serve the full flat list the letter rail reads, the
/// module doc) and whose selection step starts a feed-view library's checked
/// group's fetch. The TUI's own activation, the tab settlement's
/// `activate_library_position`, still starts the root listing or the
/// saved-position restore here. A `lib_idx` that names no plain Emby library is
/// an ignored command.
pub(in crate::gui_core::gui_library) fn open_emby(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
) {
    if !emby_library(app, lib_idx) {
        super::log_ignored_library_command(
            "embyOpen",
            format_args!("the destination is no plain Emby library"),
        );
        return;
    }
    if app.emby_library_level(lib_idx).is_none() {
        app.activate_library_position(lib_idx);
    }
    if app.is_feed_home_video_library(lib_idx) {
        // The Favourites band hides while empty, so opening the library fetches
        // its favourites list in place to learn whether the band should show
        // (matching Shows' open_shows_sections).
        super::favourites::refetch_favourites(app, gui, lib_idx);
    } else {
        // A failed list retries on an open (the failure "stays failed until
        // the library is opened again"), so the open clears the failed mark the
        // root step's fetch would otherwise honour.
        if matches!(gui.emby_roots.get(&lib_idx), Some(GuiEmbyRootItems::Failed)) {
            gui.emby_roots.remove(&lib_idx);
        }
        // An aggregate's checked members retry on the same open (change
        // `aggregate-libraries` design D4): each member's own list is what the
        // union reads, so a member that failed before retries here too.
        for member in super::emby_aggregate::checked_members(app, gui, lib_idx) {
            if member != lib_idx
                && matches!(gui.emby_roots.get(&member), Some(GuiEmbyRootItems::Failed))
            {
                gui.emby_roots.remove(&member);
            }
        }
    }
    // The ordered load pass is the GUI core's, so the open step hands the core
    // the App and the state it holds, and takes both back.
    let mut core = GuiCore::new(std::mem::replace(app, mbv_client_core::handoff_app()));
    *core.gui_state_mut() = std::mem::take(gui);
    core.ensure_gui_destination(GuiDestinationKind::Library { lib_idx });
    *gui = std::mem::take(core.gui_state_mut());
    *app = core.into_app();
}

/// Select the row the Hero shows (row 8.1; change
/// `homevideos-grouped-tree-view` design D2, D5): the selection the core owns, so
/// the frame carries it back. A plain library's row must be one the root-list
/// store holds — or one whose list is still landing, which the list is what
/// would name stale — and a feed-view library's row is its tree's
/// branch-scoped row key. A stale frame's id changes nothing, as every
/// item-named command's stale arm does.
pub(in crate::gui_core::gui_library) fn select_emby(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    item_id: &str,
) {
    if !emby_library(app, lib_idx) {
        super::log_ignored_library_command(
            "embySelect",
            format_args!("the destination is no plain Emby library"),
        );
        return;
    }
    // A Favourites row's pick is the list's own, so the All pick is left as it
    // was (emby-favourites design D6).
    if super::library_view::paints_favourites(gui, lib_idx) {
        if !super::favourites::select_favourites_row(app, gui, lib_idx, item_id) {
            super::log_stale_library_item("embySelect", item_id);
        }
        return;
    }
    // A feed-view library paints a tree, and its pick is the row's key rather
    // than the video's id (change `homevideos-grouped-tree-view` design D2): the
    // same video listed in two bands keeps the row the user pressed.
    if library_presentation(app, gui, lib_idx) == LibraryPresentation::FeedTree {
        super::emby_projection::select_feed_tree_row(app, gui, lib_idx, item_id);
        return;
    }
    if !emby_row_known(app, gui, lib_idx, item_id) {
        super::log_stale_library_item("embySelect", item_id);
        return;
    }
    set_emby_pick(app, gui, lib_idx, item_id);
}

/// Store `id` as `lib_idx`'s pick: the write both pick paths end on once the
/// row is known. An unchanged pick writes nothing.
pub(in crate::gui_core::gui_library) fn set_emby_pick(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    id: &str,
) {
    let unchanged = gui.emby_libs.get(&lib_idx).is_some_and(|selection| {
        selection
            .picked_row
            .resolve(|picked| picked.as_str() == id)
            .is_some()
    });
    if unchanged {
        return;
    }
    gui.emby_libs
        .entry(lib_idx)
        .or_default()
        .picked_row
        .set(id.to_string());
    // A pick move is library navigation: it closes the image warm gate, so fast
    // arrow traffic warms no neighbour art (the TUI's own rule).
    app.stamp_navigation();
}

/// Whether the active list can still name `item_id` (row 8.1): an aggregate
/// destination's union list, else the root-list store's loaded list — or the
/// item a summary panel card names, which its `Favourites` tab paints beside the
/// flat list (change `library-summary-panel` design D4). A loading or
/// not-yet-started list admits the pick, because the list is what would name it
/// stale; a failed list names only its favourites. A feed-view library never
/// reads it: its pick is a tree row key, which [`select_emby`] resolves through
/// the tree's own rows.
fn emby_row_known(app: &App, gui: &GuiClientState, lib_idx: usize, item_id: &str) -> bool {
    if super::emby_projection::favourites_member(app, gui, lib_idx, item_id).is_some() {
        return true;
    }
    if super::emby_aggregate::is_member_aggregate(app, lib_idx) {
        return super::emby_aggregate::union_row_known(app, gui, lib_idx, item_id);
    }
    match gui.emby_roots.get(&lib_idx) {
        Some(GuiEmbyRootItems::Loaded(items)) => items.iter().any(|item| item.id == item_id),
        Some(GuiEmbyRootItems::Failed) => false,
        Some(GuiEmbyRootItems::Loading) | None => true,
    }
}

/// Start the lists `lib_idx`'s feed-view destination is missing (change
/// `homevideos-grouped-tree-view` design D5; change `library-summary-panel`
/// design D4): the summary panel's `All` list for `Recent` and its favourites
/// store are loaded eagerly, because both tabs paint on the library's open,
/// while a folder band's list loads only when the user opens that band. A list
/// starts when the cache holds no entry and no terminal failure mark blocks it,
/// while no fetch is outstanding and the destination still wants that list
/// ([`emby_feed_wants_target_in_set`], the result arm's own rule).
///
/// `fetching` names the one fetch that runs, so a later pass starts the next
/// target's fetch once it clears: one fetch at a time, as the TUI's own
/// selection fetch. The shared `FeedHomeVideoState::selection` is never written
/// here, so the TUI keeps its own selection. A refresh's queued targets come
/// first (design D7a): a press's targets are refetched even while the cache
/// holds their lists, which the walk below skips. They wait while the press's
/// root-listing reload is still out, because that reload empties the cache when
/// it lands, and then start one at a time.
pub(in crate::gui_core::gui_library) fn ensure_emby_feed_fetch(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
) {
    // The GUI owns this library's results from the first frame it shows: the
    // claim marks them as the GUI's own, which the result arm's second
    // acceptance rule reads. The claim is not a stored group, so a painted
    // frame never blocks the launch restore. A Client that never shows the
    // destination claims nothing, so the TUI's own stale-drop rule alone
    // governs its results.
    gui.emby_libs
        .entry(lib_idx)
        .or_default()
        .feed_claim
        .get_or_insert_with(GuiEmbyFeedClaim::default);
    if app.emby_library_feed_home_video(lib_idx).is_none() {
        return;
    }
    // The summary panel's `Favourites` tab paints the library's favourites
    // store, whose own fetch runs beside the feed lists (design D4).
    super::emby_feed::ensure_favourites_loaded(app, gui, lib_idx);
    if app
        .emby_library_feed_home_video(lib_idx)
        .is_some_and(|state| state.fetching.is_some())
    {
        return;
    }
    // A press's root-listing reload empties the feed cache when it lands
    // (mbv-client-core's `complete_feed_home_video_refresh`), so a list this
    // pass started would be discarded unused and asked for again by the pass
    // after the wipe. The press's queued targets therefore wait for the reload
    // to land, and the walk below refetches each of them once after it (design
    // D7a; change `library-summary-panel` design D4).
    if gui.emby_feed_refresh_targets.contains_key(&lib_idx)
        && app.emby_library_root_loading(lib_idx)
    {
        return;
    }
    // A refresh's queued targets start first, even while the cache holds their
    // lists (design D7a): each starts through the shared spawn body, and the
    // queue drops the target once it has started.
    if let Some(target) = gui
        .emby_feed_refresh_targets
        .get(&lib_idx)
        .and_then(|queued| queued.first())
        .cloned()
    {
        if app.spawn_feed_home_video_fetch(lib_idx, target.clone()) {
            gui.drop_feed_refresh_target(lib_idx, &target);
        }
        return;
    }
    // A folder band paints only while it is open, so the user's own open comes
    // before the eager lists: only the open group's target starts here (design
    // D5).
    if let Some(target) = super::emby_feed::open_group(gui, lib_idx).map(GuiEmbyFeedGroup::target)
        && start_feed_target(app, gui, lib_idx, target)
    {
        return;
    }
    // The panel's `Recent` tab always paints the `All` list (design D4), so the
    // destination loads it beside the favourites the store above holds.
    start_feed_target(app, gui, lib_idx, FeedHomeVideoSelection::All);
}

/// Start `target`'s fetch when the destination still wants it and nothing
/// blocks it (design D5): the cache holds no list for it, no terminal failure
/// mark names it, and [`emby_feed_wants_target_in_set`] accepts its landing. A
/// target the destination no longer keeps starts no fetch, because a landing it
/// would drop is never cached, so fetching it would refetch the same list on
/// every pass.
fn start_feed_target(
    app: &mut App,
    gui: &GuiClientState,
    lib_idx: usize,
    target: FeedHomeVideoSelection,
) -> bool {
    let cached = app
        .emby_library_feed_home_video(lib_idx)
        .is_some_and(|state| state.items.contains_key(&target));
    if cached || feed_target_failed(gui, lib_idx, &target) {
        return false;
    }
    emby_feed_wants_target_in_set(app, gui, lib_idx, &target)
        && app.spawn_feed_home_video_fetch(lib_idx, target)
}

/// Whether `target`'s fetch failed terminally under `lib_idx`'s claim (design
/// D2, D3): `false` before the frame path's shown pass marks the library.
pub(in crate::gui_core::gui_library) fn feed_target_failed(
    gui: &GuiClientState,
    lib_idx: usize,
    target: &FeedHomeVideoSelection,
) -> bool {
    gui.emby_libs
        .get(&lib_idx)
        .and_then(|selection| selection.feed_claim.as_ref())
        .is_some_and(|claim| claim.failed.contains(target))
}

/// Whether the GUI may bind a press to `folder_id` (row 8.1): the root listing
/// holds the folder, or the listing has not landed yet — it is what would name
/// the folder gone.
pub(super) fn emby_folder_known(app: &App, lib_idx: usize, folder_id: &str) -> bool {
    app.emby_library_root_level(lib_idx).is_none_or(|root| {
        root.loading
            || root
                .items
                .iter()
                .any(|item| item.is_folder && item.id == folder_id)
    })
}

/// The feed state's cached video `item_id` names, in the `All` list or any
/// folder list.
pub(super) fn feed_cached_video<'a>(
    app: &'a App,
    lib_idx: usize,
    item_id: &str,
) -> Option<&'a EmbyItem> {
    app.emby_library_feed_home_video(lib_idx)?
        .items
        .values()
        .flatten()
        .find(|item| item.id == item_id)
}

/// Whether `target` is a list the GUI's feed-view destination still wants
/// (change `homevideos-grouped-tree-view` design D5; change
/// `library-summary-panel` design D4): the result arm's second acceptance rule,
/// once the Client's own state has decided the library is claimed (that read is
/// the state's, not the `App`'s — design D4a (c)), and the shown pass's own rule
/// for the list it may start. The summary panel's `All` list is always wanted,
/// because its `Recent` tab always paints; the open folder band's own target and
/// any target a refresh queued are wanted too, and every other list is a stale
/// arrival, so no target list is built.
#[must_use]
pub(crate) fn emby_feed_wants_target_in_set(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    target: &FeedHomeVideoSelection,
) -> bool {
    // A refresh's queued target is wanted whatever group is open (design D7a):
    // the press asked for that list, so its landing paints.
    if gui
        .emby_feed_refresh_targets
        .get(&lib_idx)
        .is_some_and(|queued| queued.contains(target))
    {
        return true;
    }
    if target == &FeedHomeVideoSelection::All {
        return true;
    }
    match super::emby_feed::open_group(gui, lib_idx) {
        // A folder band stops wanting its list once the root listing no longer
        // holds the folder: the listing is what names the folder gone.
        Some(GuiEmbyFeedGroup::Folder(id)) => {
            matches!(target, FeedHomeVideoSelection::Folder(wanted) if wanted == id)
                && emby_folder_known(app, lib_idx, id)
        }
        // A closed tree paints no folder's list.
        None => false,
    }
}

/// Start `lib_idx`'s root-list fetch when the store holds no list (row 8.1):
/// the Client core thread never fetches, and the completion lands in the store
/// outside `nav_stack`. A failed fetch is not retried here: it stays failed
/// until the library is opened again, so a paint never re-issues it. `true` when
/// this call started the fetch — the load pass's step ends on it, so the lists
/// beside the root load in a later pass (design D3).
pub(crate) fn fetch_emby_root_items(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
) -> bool {
    if matches!(
        gui.emby_roots.get(&lib_idx),
        Some(GuiEmbyRootItems::Loading | GuiEmbyRootItems::Loaded(_) | GuiEmbyRootItems::Failed)
    ) {
        return false;
    }
    let Some(client) = app.emby_snapshot() else {
        gui.emby_roots.insert(lib_idx, GuiEmbyRootItems::Failed);
        return false;
    };
    let Some(listing) = emby_root_listing(app, lib_idx) else {
        return false;
    };
    gui.emby_roots.insert(lib_idx, GuiEmbyRootItems::Loading);
    spawn_emby_root_items_fetch(app, client, lib_idx, listing);
    true
}

/// Refetch `lib_idx`'s root list over the `App` the GUI core owns (design D8):
/// with no loaded list the refetch clears the failed mark and takes the
/// first-load path, and with a loaded list it keeps that list in place and
/// starts the fetch, recording the library in the in-flight set so a second
/// refetch while that fetch runs starts nothing. No Emby client starts nothing
/// at all.
pub(crate) fn refetch_emby_root_items(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    let Some(client) = app.emby_snapshot() else {
        // The no-client condition is not a fetch failure (design D8): the
        // refetch stores no mark and starts nothing.
        return;
    };
    let loaded = matches!(
        gui.emby_roots.get(&lib_idx),
        Some(GuiEmbyRootItems::Loaded(_))
    );
    if !loaded {
        clear_failed_emby_roots(gui, lib_idx);
        fetch_emby_root_items(app, gui, lib_idx);
        return;
    }
    let Some(listing) = emby_root_listing(app, lib_idx) else {
        return;
    };
    if !gui.emby_roots_refreshing.insert(lib_idx) {
        return;
    }
    spawn_emby_root_items_fetch(app, client, lib_idx, listing);
}

/// Clear `lib_idx`'s failed mark (design D8): a refetch of a store with no
/// loaded list is the user's retry, so the first-load path starts the fetch
/// again.
fn clear_failed_emby_roots(gui: &mut GuiClientState, lib_idx: usize) {
    if matches!(gui.emby_roots.get(&lib_idx), Some(GuiEmbyRootItems::Failed)) {
        gui.emby_roots.remove(&lib_idx);
    }
}

/// The root-list request `lib_idx` reads (row 8.1): the library level's item
/// type filter and the library's own parent id, from the level fields the TUI
/// root listing also reads.
fn emby_root_listing(app: &App, lib_idx: usize) -> Option<(String, Option<String>)> {
    let (item_types, _unplayed_only, sort_by, sort_order) =
        app.default_library_level_fields(lib_idx);
    debug_assert_eq!(
        sort_by.as_str(),
        "SortName",
        "the root-list store reads the name sort"
    );
    debug_assert_eq!(sort_order.as_str(), "Ascending");
    app.emby_library_id(lib_idx)
        .map(|parent_id| (parent_id.to_string(), item_types))
}

/// Start `lib_idx`'s root-list fetch worker (row 8.1, design D8): the one
/// spawn body the first load and the refetch share, so both send the same
/// result event, whose landing replaces the store's value or reports a failed
/// refresh.
fn spawn_emby_root_items_fetch(
    app: &App,
    client: mbv_emby::EmbyClient,
    lib_idx: usize,
    listing: (String, Option<String>),
) {
    let (parent_id, item_types) = listing;
    let tx = app.library_fetch_event_sender();
    std::thread::spawn(move || {
        let result = mbv_client_core::fetch_all_pages(&client, &parent_id, item_types.as_deref());
        tx.send(LibraryFetchEvent::EmbyRootItems { lib_idx, result });
    });
}
/// Play the plain Emby-library row a command names (design D12, row 8.1): the
/// shared library play path, whose folder-play rule expands a folder or a
/// boxset into its playable content and whose admission and route checks are
/// the Owner's queue's own. The row's own member library, not the aggregate
/// destination's lead, is the route origin (`aggregate-libraries` design D7).
/// A stale id plays nothing.
pub(in crate::gui_core::gui_library) fn play_emby_item(
    app: &mut App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) {
    // The row resolution is the GUI's, so it reads its own stores beside the
    // core's; the play itself is the shared core path.
    let item = super::emby_projection::emby_item_member(app, gui, lib_idx, item_id);
    match item {
        Some((member, item)) => app.play_or_activate_lib_item(member, item),
        None => super::log_stale_library_item("embyPlay", item_id),
    }
}

/// Add the plain Emby-library row to the queue (design D12, row 8.1): the
/// shared add path, routed from the row's own member library (change
/// `aggregate-libraries` design D7), ahead of the resolved `before` anchor
/// (`gui-native-drag-and-drop` design D12).
pub(in crate::gui_core::gui_library) fn enqueue_emby_item(
    app: &mut App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
    before: Option<u64>,
) {
    let item = super::emby_projection::emby_item_member(app, gui, lib_idx, item_id);
    match item {
        Some((member, item)) => app.enqueue_lib_item(member, item, before),
        None => super::log_stale_library_item("embyQueue", item_id),
    }
}

/// The root items the GUI store loaded for `lib_idx` (row 8.1): the list the
/// letter rail and the projection read. Empty while the list is loading or its
/// fetch failed.
pub(crate) fn stored_emby_root_items(
    gui: &GuiClientState,
    lib_idx: usize,
) -> impl Iterator<Item = &EmbyItem> {
    match gui.emby_roots.get(&lib_idx) {
        Some(GuiEmbyRootItems::Loaded(items)) => items.iter(),
        Some(GuiEmbyRootItems::Loading | GuiEmbyRootItems::Failed) | None => [].iter(),
    }
}
