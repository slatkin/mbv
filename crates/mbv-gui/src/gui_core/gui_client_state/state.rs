//! The GUI Client's own state, as one value (design D4 of
//! `decouple-client-core`).
//!
//! Every GUI-only field the `App` used to carry lives here: the library
//! stores the GUI's projections read, the open overlay, the Settings and
//! Playlists screens, and the panel toggles. Only GUI code reads or writes
//! it. `GuiCore` holds it beside the `App` it owns (design D4).
//!
//! The core never names a field of this struct. The struct is the GUI
//! Client's state, not the core's. It is its own `ClientLibraryStores`
//! implementor, so the core's library-event seam reaches the state through
//! that trait and nothing else.

use crate::bridge::frame::summary::{GuiSummaryMode, GuiSummaryTab};
use crate::gui_core::gui_client_state::GuiOverlay;
use crate::gui_core::gui_client_state::GuiRailPins;
use crate::gui_core::gui_client_state::marks::ListMarks;
use crate::gui_core::gui_library::GuiLibraryMenuRow;
use crate::gui_core::gui_library::Pick;
use crate::gui_core::gui_library::emby_feed_wants_target_in_set;
use crate::gui_core::gui_library::tree_accordion::{GuiOpenSections, MoviesTree, ShowsTree};
use crate::gui_core::gui_library::tree_group::OpenGroups;
use crate::gui_core::gui_library::{
    GuiAudiobooksSelection, GuiCollectionSelection, GuiCollections, GuiEmbyFeedClaim,
    GuiEmbyFeedGroup, GuiEmbyLibrarySelection, GuiEmbyRootItems, GuiFeedsSelection, GuiGroupAlbums,
    GuiHomeRowId, GuiListLayout, GuiListSort, GuiMusicArtistPagePick, GuiPodcastsSelection,
    GuiSearchStore, GuiSectionRequest, GuiShowsOpenInView, GuiTvShowsSelection, MusicDestination,
    PodcastGroupKey,
};

/// The rows an open library row menu covers (spec `media-list-multi-select`,
/// "Context menu acts on the whole multi-selection"): the pressed row the
/// frame names, and every row its entries act on in display order — the
/// pressed row alone, or the whole multi-selection that held it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GuiLibraryRowMenuTargets {
    pub pressed: GuiLibraryMenuRow,
    pub rows: Vec<GuiLibraryMenuRow>,
}
use crate::gui_core::gui_settings::GuiSettingsState;
use mbv_client_core::App;
use mbv_client_core::dispatch::library::stores::{ClientLibraryEffect, ClientLibraryStores};
use mbv_config::TabIdentity;
use mbv_feed::FeedPlatform;
use mbv_ui_model::feed::{FeedHomeVideoSelection, IncomingWindow};

/// The canvas panel's two toggles: `z` collapses the panel to its rail, and
/// `q` folds the expanded panel's queue to its one-line summary. The Client
/// core holds them, so a window-content reload keeps them.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PanelToggles {
    /// The `z` toggle: the panel collapsed to the rail.
    pub(crate) collapsed: bool,
    /// The `q` toggle: the expanded panel's queue folded to its summary.
    pub(crate) queue_folded: bool,
}

/// The GUI Client's Client-core presentation state: the library stores, the
/// open overlay, the Settings and Playlists screens, and the panel toggles.
/// The TUI Client never reads it.
///
/// It is `Clone` so the core can mirror it beside an `App` a dependent
/// Client's test drives (row 8.1 of `decouple-client-core`): the tick host
/// adopts the sidecar's state at a step's start and publishes its own back at
/// the step's end, which needs a copy and not the one value.
/// The GUI pin facts the core holds (`gui-pin-window` design D10, D12).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HeldPin {
    /// The last accepted GUI pin state (design D10 of `add-gui-pin-window`):
    /// held only so the orderly exit saves it in the GUI launch location. It is
    /// not the Client core's TUI pin state, which the TUI Client owns.
    pub(crate) pinned: bool,
    /// Whether the window has sent its pin fact (the startup fact or an accepted
    /// re-dock). The saved seed is not a window fact, so it is never reported to
    /// the Owner before the window decides.
    pub(crate) window_reported: bool,
    /// Whether the window's panel is hidden, as the window last reported it
    /// (`gui-pin-window` D12). The core reports it with the pinned fact, so the
    /// Owner's Tray can read Show or Hide.
    pub(crate) panel_hidden: bool,
    /// The local Owner connection count when the pinned fact was last reported
    /// (`gui-pin-window` D12). A new local connection moves the count, and the
    /// pinned fact is then re-reported on it.
    pub(crate) reported_connections: u64,
}

#[derive(Clone)]
pub struct GuiClientState {
    /// Whether the GUI player's controls auto-hide while an item plays and
    /// the pointer is not over the artwork. Persisted as
    /// `gui_player_auto_hide`.
    pub(crate) player_auto_hide: bool,
    /// The Emby destinations' member sets the GUI last observed, by lead
    /// library index (change `aggregate-libraries` design D2): each
    /// destination's members in catalog order. The frame path compares the
    /// catalog's current mapping against it, so a membership change clears
    /// that destination's per-destination state once and only then.
    pub(crate) destination_members: Vec<(usize, Vec<usize>)>,
    /// The Subsonic destinations' member sets the GUI last observed, by lead
    /// folder index (change `aggregate-libraries` design D2; change
    /// `add-subsonic-service` design D13): the same observation for the folder
    /// mapping, which the Emby one never holds, so a folder that leaves an
    /// aggregate keeps no album-only override and its own destination paints
    /// the configured shape again.
    pub(crate) subsonic_destination_members: Vec<(usize, Vec<usize>)>,
    /// The Subsonic Library layout the GUI last observed, in the form's own
    /// value grammar, `None` before the first reconcile (change
    /// `unify-service-setup-lifecycle`, design D9). The frame path compares the
    /// layout the configuration names against it: a changed layout dropped the
    /// rows of the shape the commit cleared, so the destinations' album lists go
    /// once and only then.
    pub(crate) subsonic_layout: Option<&'static str>,
    /// The music library's album-list state, by Music destination, then by
    /// group key.
    pub(crate) music_albums: std::collections::HashMap<
        MusicDestination,
        std::collections::HashMap<String, GuiGroupAlbums>,
    >,
    /// The groups whose refetch is in flight (gui-list-header-buttons design
    /// D8), by Music destination and group key: a refetch of a loaded group
    /// keeps its albums in place because of this mark, and a second refetch of
    /// the same group starts nothing. The key names the Service, so a Subsonic
    /// folder and an Emby library of equal indexes never share a mark (change
    /// `add-subsonic-service`, design D13).
    pub(crate) music_albums_refreshing: std::collections::HashSet<(MusicDestination, String)>,
    /// The group album fetches a Subsonic Library layout change made stale
    /// (change `unify-service-setup-lifecycle`, design D9), by Music
    /// destination and group key: the change dropped the rows of the shape the
    /// commit cleared, so the landing of a fetch that was in flight then drops
    /// the rows it carries instead of painting them, and it takes its own key.
    /// The drop marks only the fetches it found in flight, so a fetch started
    /// after the change lands the layout in force.
    pub(crate) music_albums_stale_landings: std::collections::HashSet<(MusicDestination, String)>,
    /// The album a Music destination's Hero last showed, by Music destination
    /// (change `tree-accordion-library-roots` design D9): one kept album for
    /// each destination whatever collection holds it, so opening or closing a
    /// collection never changes the Hero. The Hero shows it while the
    /// destination's collections still list it ([`Pick::resolve`]); the launch
    /// file saves it as the destination's one pick.
    pub(crate) music_kept_albums: std::collections::HashMap<MusicDestination, Pick<String>>,
    /// The albums the launch file's Music picks named, most preferred first, by
    /// Music destination (change `tree-accordion-library-roots` design D9): the
    /// restore keeps the entry's picks before any album list has landed, and
    /// the Hero takes the first one its collections still hold, so an older
    /// entry whose first album is gone still shows the album it named next. A
    /// pick of the user's own clears the destination's entry from this map, so
    /// the fallback stays the launch file's.
    pub(crate) music_launch_albums: std::collections::HashMap<MusicDestination, Vec<String>>,
    /// The track a "Find in Library" landing selects in an album's tracklist, by
    /// Music destination and album id (change `add-subsonic-service`, design
    /// D13). The album id keys the pick, so a landing on one album never
    /// selects a track of another, and the album's own pick decides whether
    /// the row paints at all. Session state: nothing saves it.
    pub(crate) music_track_picks: std::collections::HashMap<(MusicDestination, String), String>,
    /// The Music artist page pick, by Music destination (gui-music-artist-page
    /// design D1; change `tree-accordion-library-roots` design D5): the
    /// collection whose artist list painted the pressed row, and the artist's
    /// identity there, while that collection still holds the artist
    /// ([`Pick::resolve`]). The key names the Service, so an Emby library and a
    /// Subsonic folder of equal indexes never share a page (change
    /// `add-subsonic-service`, design D13). Session state — the launch file
    /// never saves it, and a pick of an artist writes no album pick, so the
    /// destination keeps the album it showed before the page.
    pub(crate) music_artist_pages:
        std::collections::HashMap<MusicDestination, Pick<GuiMusicArtistPagePick>>,
    /// The Music collection each destination has open, by destination (change
    /// `tree-accordion-library-roots` design D10): the collection row the tree
    /// last reported open, by its stable Service id, so the launch entry saves
    /// it (task 7.3).
    pub(crate) music_open_collections: std::collections::HashMap<MusicDestination, String>,
    /// The Subsonic folders whose parent a Find in Library disc walk read, by
    /// folder id (change `expand-global-search-services` row 4.1): a multi-disc
    /// album's track names the disc subfolder that holds it, so the walk asks
    /// the server for the album folder above it. `Some(None)` is a folder the
    /// server named no parent of, which the walk reads as a miss and never asks
    /// again. A read that failed caches nothing, so a later find asks again
    /// (PR 1165 review). Session state: nothing saves it.
    pub(crate) subsonic_folder_parents: std::collections::HashMap<String, Option<String>>,
    /// The rows the open library row menu covers: the pressed row the frame
    /// anchors on, and every row its entries act on in display order.
    pub(crate) library_row_menu_target: Option<GuiLibraryRowMenuTargets>,
    /// The artwork rows the GUI last had in view, by row-art scope.
    pub(crate) rows_in_view:
        std::collections::HashMap<crate::gui_core::gui_library::GuiRowArtScope, Vec<String>>,
    /// The Home surface's selected row: the stored pick while the list it
    /// paints still carries the row ([`Pick::resolve`]).
    pub(crate) home_selection: Pick<GuiHomeRowId>,
    /// The top-level row each Shows tree has open, by library index (change
    /// `share-tree-accordion-and-view-modes` design D2): `None` after the user
    /// closed every one. A library with no entry shows every section closed,
    /// which is how the tree opens.
    pub(crate) shows_open: GuiOpenSections<ShowsTree>,
    /// The open Shows rows the list last reported in view (gui-list-header-
    /// buttons design D5): the loader's report. Each report replaces the last,
    /// so a row that left the view leaves the report with it.
    pub(crate) shows_open_in_view: Option<GuiShowsOpenInView>,
    /// The open Music album rows the tree last reported in view
    /// (`gui-component-architecture`): the album ids the header's Refresh
    /// reloads the tracks of. Each report replaces the last, so an album that
    /// left the view leaves the set with it.
    pub(crate) music_open_albums_in_view: Vec<String>,
    /// The series detail loads the Shows in-view loader started.
    pub(crate) shows_open_series_loads: std::collections::HashSet<String>,
    /// The season episode loads the Shows in-view loader started, by series and
    /// season id.
    pub(crate) shows_open_season_loads: std::collections::HashSet<(String, String)>,
    /// Shows section fetches, by library index and section id.
    pub(crate) shows_new:
        std::collections::HashMap<String, GuiSectionRequest<mbv_emby_model::EmbyItem>>,
    /// The Shows libraries whose New refetch is in flight (gui-list-header-
    /// buttons design D8), by library id: a refetch of a landed New list keeps
    /// its rows in place because of this mark, and a second refetch of the same
    /// library starts nothing.
    pub(crate) shows_new_refreshing: std::collections::HashSet<String>,
    /// The Favourites list of every Emby library, by library id (emby-
    /// favourites design D6): the same request state the New store uses. A
    /// first load that fails lands an empty list and an in-place refresh that
    /// fails keeps the rows already held.
    pub(crate) favourites:
        std::collections::HashMap<String, GuiSectionRequest<mbv_emby_model::EmbyItem>>,
    /// The libraries whose favourites refetch is in flight (emby-favourites
    /// design D6), by library id: a refetch of a landed list keeps its rows in
    /// place because of this mark, and a second refetch of the same library
    /// starts nothing.
    pub(crate) favourites_refreshing: std::collections::HashSet<String>,
    /// The TV surface's selection, by library index.
    pub(crate) tv_shows: std::collections::HashMap<usize, GuiTvShowsSelection>,
    /// The Emby library selection, by library index. Distinct from
    /// `emby_feed_open_groups`.
    pub(crate) emby_libs: std::collections::HashMap<usize, GuiEmbyLibrarySelection>,
    /// The tree group a feed-view Emby library has open, by library
    /// index (change `homevideos-grouped-tree-view` design D5; change
    /// `unify-tree-group-state-and-podcast-keys` design D2): the tree's one
    /// open category band, and `None` after the user closed every group. A
    /// library with no entry shows every group closed, which is how the tree
    /// opens.
    pub(crate) emby_feed_open_groups: OpenGroups<GuiEmbyFeedGroup>,
    /// The rolling window each destination's summary `Recent` tab covers, by
    /// destination identity (change `homevideos-grouped-tree-view` design D3,
    /// D6; changes `library-summary-panel` and `podcasts-grouped-tree-view`
    /// design D6, D5): Homevideos and Podcasts share the one table, and it is
    /// stored as the sorts are, so the seven-day window is a destination with no
    /// entry's.
    pub(crate) incoming_windows: Vec<(mbv_config::TabIdentity, IncomingWindow)>,
    /// The summary panel's active tab per destination, by destination identity
    /// (change `library-summary-panel` design D6): session state, so the launch
    /// file never saves it, and a destination with no entry opens on `Recent`.
    pub(crate) summary_tabs: Vec<(mbv_config::TabIdentity, GuiSummaryTab)>,
    /// The summary panel's presentation mode per destination, by destination
    /// identity (change `library-summary-panel` design D6): saved in the launch
    /// file's `summary_prefs`, and a destination with no entry opens the
    /// carousel.
    pub(crate) summary_modes: Vec<(mbv_config::TabIdentity, GuiSummaryMode)>,
    /// Whether each destination's summary panel hides played rows, by
    /// destination identity (change `library-summary-panel` design D6): saved
    /// in the launch file's `summary_prefs` beside the mode, and a destination
    /// with no entry shows its played rows.
    pub(crate) summary_hide_played: Vec<(mbv_config::TabIdentity, bool)>,
    /// A non-Music aggregate destination's checked member libraries, by lead
    /// library index (change `aggregate-libraries` design D4). Distinct from
    /// `emby_feed_open_groups` (a feed-view library's open group), so a
    /// membership change clears it without touching another destination's
    /// selection.
    pub(crate) emby_library_sets: std::collections::HashMap<usize, GuiCollectionSelection>,
    /// The targets each library's Refresh asked for, in the order it asked,
    /// until their fetches start, land, or fail (gui-list-header-buttons design
    /// D7a; change `library-summary-panel` design D4).
    pub(crate) emby_feed_refresh_targets:
        std::collections::HashMap<usize, Vec<FeedHomeVideoSelection>>,
    /// The Emby library's root items, by library index.
    pub(crate) emby_roots: std::collections::HashMap<usize, GuiEmbyRootItems>,
    /// The libraries whose root-list refetch is in flight (gui-list-header-
    /// buttons design D8), by library index: a refetch of a loaded list keeps
    /// it in place because of this mark, and a second refetch of the same
    /// library starts nothing.
    pub(crate) emby_roots_refreshing: std::collections::HashSet<usize>,
    /// The Audiobookshelf library selection, by library index.
    pub(crate) abs_libs: std::collections::HashMap<usize, GuiAudiobooksSelection>,
    /// The podcast library selection, by library index.
    pub(crate) podcast_libs: std::collections::HashMap<usize, GuiPodcastsSelection>,
    /// The show band a Podcasts library has open, by library index (change
    /// `podcasts-grouped-tree-view` design D4; change
    /// `unify-tree-group-state-and-podcast-keys` design D2): the band's typed
    /// show key, and `None` after the user closed every band. A library with no
    /// entry shows every band closed, which is how the tree opens; the summary
    /// panel's `Recent` card needs every show's episodes either way (change
    /// `library-summary-panel` design D4).
    pub(in crate::gui_core) podcast_open_groups: OpenGroups<PodcastGroupKey>,
    /// The Feeds surface's selection.
    pub(crate) feeds_selection: GuiFeedsSelection,
    /// The Feeds platform's memo (issue #1042): the collection set the cached
    /// platform was computed from, with that platform. The platform re-parses
    /// the checked subscriptions' URLs only when the set changes; a
    /// projection over an equal set reuses the cached answer.
    pub(crate) feeds_platform: Option<(GuiCollections, Option<FeedPlatform>)>,
    /// The chosen list sort per destination, keyed by the destination's
    /// stable identity and held in the order the destinations were first
    /// sorted.
    pub(crate) list_sorts: Vec<(TabIdentity, GuiListSort)>,
    /// The chosen List layout per destination, keyed by the destination's
    /// stable identity and held in the order the destinations were first laid
    /// out.
    pub(crate) list_layouts: Vec<(TabIdentity, GuiListLayout)>,
    /// The top-level row each Movies grouped tree has open, by library index
    /// (change `share-tree-accordion-and-view-modes` design D2): `None` after
    /// the user closed every one. A library with no entry shows every section
    /// closed, which is how the tree opens.
    pub(crate) movies_open: GuiOpenSections<MoviesTree>,
    /// The search store the GUI fills through `App::drain_gui_search_results`.
    pub(crate) search: GuiSearchStore,
    /// The canvas panel's `z` and `q` toggles.
    pub(crate) panel_toggles: PanelToggles,
    /// The GUI Client's open overlay: the queue row's menu, a track chip's
    /// popover, the playback-target chooser, or the Queue chooser. `None`
    /// while none is open.
    pub(crate) overlay: Option<GuiOverlay>,
    /// The GUI Settings screen's open state: `None` while closed.
    pub(crate) settings_screen: Option<GuiSettingsState>,
    /// The Playlists screen's selected row key (a playlist id or an open
    /// playlist item's id), persisted in the launch location.
    pub(crate) playlists_pick: Pick<String>,
    /// Launch-location collection entries carried forward from startup so an
    /// early save before a Service's catalog lands never drops another
    /// Service's saved selection or open category.
    pub(crate) retained_launch_collections: Vec<mbv_config::GuiDestinationCollections>,
    /// Launch-location list picks carried forward from startup for the same
    /// reason.
    pub(crate) retained_launch_picks: Vec<mbv_config::GuiLaunchListPick>,
    /// Whether the GUI's Playlists screen is open.
    pub(crate) playlists_screen_open: bool,
    /// Whether the GUI's Snapcast screen is open.
    pub(crate) snapcast_screen_open: bool,
    /// Every GUI list's marks but the Queue's, by the list instance they
    /// belong to (see [`ListMarks`]): a Ctrl or Shift press and a drag box
    /// write it, and the window paints the marked rows from the section the
    /// ledger builds over it.
    pub(crate) list_marks: ListMarks,
    /// The pinned window's navigation rail, in pin order (change
    /// `add-miniview-navigation-rail` design D5): the sections the user pinned,
    /// which the Library section resolves against the launched catalog. A pin
    /// that resolves to no presented destination stays here and paints nothing.
    pub(crate) rail_pins: GuiRailPins,
    /// The GUI pin facts the core holds (`gui-pin-window` D10, D12).
    pub(crate) pin: HeldPin,
    /// The UI-reset counter the GUI frame carries: the front end resets its
    /// interaction stores when the value changes.
    pub(crate) ui_reset_epoch: u64,
    /// Monotonic counter minting ids for "Find in Library" reveal requests.
    pub(crate) find_nonce: u64,
    /// Monotonic counter minting the request id of each window-modal
    /// Filesystem rename dialog (change `filesystem-item-rename-delete`,
    /// design D5): a commit or cancel names the id its dialog opened under,
    /// so an answer a closed dialog sent late names no open dialog.
    pub(crate) rename_nonce: u64,
    /// Monotonic counter bumped whenever a Find in Library request asks the
    /// window to surface the Library panel (Pinned Queue -> Full, Mini Queue -> Library).
    pub(crate) find_panel_reveal: u64,
    /// Monotonic counter carried on the Library section, bumped when a Search
    /// result activation ends the search (change
    /// `expand-global-search-services` design D1): the window resets its own
    /// Search input to empty on All scope when it moves.
    pub(crate) search_reset_epoch: u64,
    /// Monotonic counter carried on the Library section, bumped when a Find in
    /// Library request settles naming no row to reveal (change
    /// `expand-global-search-services` row 4.2): the window clears the `/`
    /// filter it left active, which no list frame field reports.
    pub(crate) find_clear_filter_id: u64,
    /// Pending "Find in Library" target awaiting destination catalog/detail loads.
    pub(crate) pending_find: Option<crate::gui_core::gui_library::find::PendingFind>,
    /// Settled row reveal request carried on the matching destination's list frame.
    pub(crate) active_list_reveal: Option<crate::gui_core::gui_library::find::ActiveListReveal>,
    /// The format the Book Hero's selector picked, as the book's stable entry
    /// id and the format the Read action opens (change
    /// `add-opds-ebook-reader`, design D4). `None` while the reader named no
    /// format, so each book keeps its own highest-priority acquisition as the
    /// pick. Session state: nothing saves it.
    pub(crate) opds_formats: Option<(String, mbv_opds::BookFormat)>,
    /// The Books tree's open rows (change `add-opds-ebook-reader`, design D4):
    /// the letter band and the author row the window last reported open, which
    /// the launch file saves and the frame seeds. `Default` opens every band
    /// closed, which is how the tree opens.
    pub(crate) opds_open: crate::gui_core::gui_library::opds_projection::GuiOpdsOpen,
    /// Per-destination view mode for Filesystem Music destinations (default
    /// `Folders`, toggled from the list header to `Grouped`).
    pub(crate) filesystem_views: std::collections::HashMap<
        crate::gui_core::MusicDestination,
        crate::gui_core::gui_library::filesystem_folders::FilesystemViewMode,
    >,
    /// Selected folder/track in plain folder view, keyed by destination.
    pub(crate) filesystem_folder_selected: std::collections::HashMap<
        crate::gui_core::MusicDestination,
        crate::gui_core::gui_library::filesystem_folders::FilesystemFolderPick,
    >,
}

impl std::fmt::Debug for GuiClientState {
    /// The state names itself and whether an overlay holds the keyboard: its
    /// stores carry no fact a log line needs, and the label keeps the debug
    /// line as short as the `App`'s own.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuiClientState")
            .field("overlay", &self.overlay.as_ref().map(|_| "open"))
            .field("panel_collapsed", &self.panel_toggles.collapsed)
            .field("queue_folded", &self.panel_toggles.queue_folded)
            .finish_non_exhaustive()
    }
}

impl Default for GuiClientState {
    /// The lands a caller that swaps one in for the length of a core call
    /// leaves empty: every map, every screen, and the toggles start as a
    /// fresh state's do.
    fn default() -> Self {
        Self::new(false)
    }
}

impl GuiClientState {
    /// Clear one destination's selection state, by its Music destination: the
    /// kept album, the landed track picks, the artist page, and the open
    /// collection. Every destination-keyed selection map is cleared here, so a
    /// new one joins this list beside its field. The Music maps key by Music
    /// destination, so the clear names the Service as well as the index
    /// (add-subsonic-service design D3): an Emby library and a Subsonic folder
    /// whose indexes are equal keep their own state, and only the cleared
    /// destination's Service loses it. The Emby library sets key by bare Emby
    /// index, so they clear only for an Emby destination.
    pub(crate) fn clear_destination_selections(&mut self, dest: MusicDestination) {
        if let Some(lib_idx) = dest.emby_library_index() {
            self.emby_library_sets.remove(&lib_idx);
        }
        self.music_kept_albums.remove(&dest);
        self.music_launch_albums.remove(&dest);
        self.music_track_picks.retain(|(key, _), _| *key != dest);
        self.music_artist_pages.retain(|key, _| *key != dest);
        self.music_open_collections.retain(|key, _| *key != dest);
    }

    /// Clear every destination's selection state, as a UI reset does.
    pub(crate) fn clear_all_destination_selections(&mut self) {
        self.emby_library_sets.clear();
        self.music_kept_albums.clear();
        self.music_launch_albums.clear();
        self.music_track_picks.clear();
        self.music_artist_pages.clear();
        self.music_open_collections.clear();
    }

    /// The state a fresh `App` starts with, with the auto-hide preference it
    /// reads from the Client prefs.
    pub(crate) fn new(player_auto_hide: bool) -> Self {
        Self {
            player_auto_hide,
            destination_members: Vec::new(),
            subsonic_destination_members: Vec::new(),
            subsonic_layout: None,
            music_albums: std::collections::HashMap::new(),
            music_albums_refreshing: std::collections::HashSet::new(),
            music_albums_stale_landings: std::collections::HashSet::new(),
            music_kept_albums: std::collections::HashMap::new(),
            music_launch_albums: std::collections::HashMap::new(),
            music_track_picks: std::collections::HashMap::new(),
            music_artist_pages: std::collections::HashMap::new(),
            music_open_collections: std::collections::HashMap::new(),
            subsonic_folder_parents: std::collections::HashMap::new(),
            library_row_menu_target: None,
            rows_in_view: std::collections::HashMap::new(),
            home_selection: Pick::default(),
            shows_open: GuiOpenSections::default(),
            shows_open_in_view: None,
            music_open_albums_in_view: Vec::new(),
            shows_open_series_loads: std::collections::HashSet::new(),
            shows_open_season_loads: std::collections::HashSet::new(),
            shows_new: std::collections::HashMap::new(),
            shows_new_refreshing: std::collections::HashSet::new(),
            favourites: std::collections::HashMap::new(),
            favourites_refreshing: std::collections::HashSet::new(),
            tv_shows: std::collections::HashMap::new(),
            emby_libs: std::collections::HashMap::new(),
            emby_feed_open_groups: OpenGroups::default(),
            incoming_windows: Vec::new(),
            summary_tabs: Vec::new(),
            summary_modes: Vec::new(),
            summary_hide_played: Vec::new(),
            emby_library_sets: std::collections::HashMap::new(),
            emby_feed_refresh_targets: std::collections::HashMap::new(),
            emby_roots: std::collections::HashMap::new(),
            emby_roots_refreshing: std::collections::HashSet::new(),
            abs_libs: std::collections::HashMap::new(),
            podcast_libs: std::collections::HashMap::new(),
            podcast_open_groups: OpenGroups::default(),
            feeds_selection: GuiFeedsSelection::default(),
            feeds_platform: None,
            list_sorts: Vec::new(),
            list_layouts: Vec::new(),
            movies_open: GuiOpenSections::default(),
            search: GuiSearchStore::default(),
            panel_toggles: PanelToggles::default(),
            overlay: None,
            settings_screen: None,
            list_marks: ListMarks::new(),
            playlists_pick: Pick::default(),
            retained_launch_collections: Vec::new(),
            retained_launch_picks: Vec::new(),
            playlists_screen_open: false,
            snapcast_screen_open: false,
            rail_pins: GuiRailPins::default(),
            pin: HeldPin::default(),
            ui_reset_epoch: 0,
            find_nonce: 0,
            rename_nonce: 0,
            find_panel_reveal: 0,
            search_reset_epoch: 0,
            find_clear_filter_id: 0,
            pending_find: None,
            active_list_reveal: None,
            opds_formats: None,
            opds_open: crate::gui_core::gui_library::opds_projection::GuiOpdsOpen::default(),
            filesystem_views: std::collections::HashMap::new(),
            filesystem_folder_selected: std::collections::HashMap::new(),
        }
    }

    /// The active view mode of a Filesystem destination (`Folders` by default).
    #[must_use]
    pub(crate) fn filesystem_view_mode(
        &self,
        dest: crate::gui_core::MusicDestination,
    ) -> crate::gui_core::gui_library::filesystem_folders::FilesystemViewMode {
        self.filesystem_views
            .get(&dest)
            .copied()
            .unwrap_or_default()
    }

    /// Whether a Music destination shows its Folders view. Only a Filesystem
    /// destination carries a view mode, so no other Service shows Folders.
    #[must_use]
    pub(crate) fn filesystem_folders_shown(&self, dest: crate::gui_core::MusicDestination) -> bool {
        match dest.service {
            mbv_music_model::MusicService::Filesystem => {
                self.filesystem_view_mode(dest)
                    == crate::gui_core::gui_library::filesystem_folders::FilesystemViewMode::Folders
            }
            mbv_music_model::MusicService::Emby | mbv_music_model::MusicService::Subsonic => false,
        }
    }

    /// Switch the active view mode of a Filesystem destination.
    pub(crate) fn set_filesystem_view_mode(
        &mut self,
        dest: crate::gui_core::MusicDestination,
        mode: crate::gui_core::gui_library::filesystem_folders::FilesystemViewMode,
    ) {
        self.filesystem_views.insert(dest, mode);
    }

    /// The format the Book Hero's selector holds for the book `id` (change
    /// `add-opds-ebook-reader`, design D4), `None` while no press named one, so
    /// each book keeps its highest-priority acquisition as the pick.
    #[must_use]
    pub(crate) fn opds_picked_format(&self, id: &str) -> Option<mbv_opds::BookFormat> {
        self.opds_formats
            .as_ref()
            .filter(|(picked, _)| picked == id)
            .map(|(_, format)| *format)
    }

    /// Pick the format the Book Hero's Read action opens (change
    /// `add-opds-ebook-reader`, design D4): one book's pick, so the selector
    /// paints what the last press named and a switcher of books never carries
    /// one book's format to another.
    pub(crate) fn set_opds_format(&mut self, id: &str, format: mbv_opds::BookFormat) {
        self.opds_formats = Some((id.to_owned(), format));
    }

    /// Whether an overlay holds the GUI Client's keyboard (the row menu, a
    /// track popover, the playback-target chooser, or the Queue chooser). The
    /// GUI Client's core reads it to dismiss the overlay on an outside press.
    #[must_use]
    pub fn overlay_is_open(&self) -> bool {
        self.overlay.is_some()
    }

    /// Take the overlay this Client's state holds, clearing it: a test of the
    /// entries a right-click opened reads them once. It compiles under the
    /// `test` feature as well, because the row-menu fixture a Client's test
    /// builds reads it (`split-tui-gui-clients` design D4e).
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub(crate) fn take_overlay_for_test(&mut self) -> Option<GuiOverlay> {
        self.overlay.take()
    }

    /// Write the auto-hide preference (design D4): the GUI owns the
    /// `gui_player_auto_hide` key, so it persists it through the core's
    /// Client-key writer.
    pub(crate) fn save_player_auto_hide(&self) {
        App::save_client_pref(
            "gui_player_auto_hide",
            serde_json::json!(self.player_auto_hide),
        );
    }
    /// Apply one effect a library event raised (design D4a (c)): this state
    /// does the store work on its own fields, in the order the event raised
    /// it, and the core `app` serves the work that stays the core's.
    pub(crate) fn apply_library_effect(&mut self, app: &mut App, effect: ClientLibraryEffect) {
        match effect {
            // The rows in view changed, so their artwork sources are stale:
            // the GUI re-queues the artwork the in-view rows lack (the call
            // this effect replaced, design D4a's table).
            ClientLibraryEffect::RowArtSourcesChanged => {
                crate::gui_core::gui_library::queue_in_view_row_fetches(app, self);
            }
            // A series content load landed or failed, so the series cache
            // changed: the Shows in-view loader starts the next open row it
            // still misses (design D5).
            ClientLibraryEffect::SeriesContentChanged => {
                crate::gui_core::gui_library::shows_open_loads::pump_shows_open_loads(app, self);
            }
            // A favourite write landed (emby-favourites design D4): this
            // state's own copies of the item take the new value by id, and a
            // library whose open list is its favourites fetches that list
            // again so a row the user unfavourited leaves it.
            ClientLibraryEffect::FavouriteChanged { item_id, favourite } => {
                crate::gui_core::gui_library::apply_favourite_change(
                    app, self, &item_id, favourite,
                );
            }
            // A played-state write landed: this state's own copies of the
            // item take the new pair by id, so a row the mark just changed
            // repaints without waiting for the destination's next refetch.
            ClientLibraryEffect::PlayedChanged { item_id, played } => {
                crate::gui_core::gui_library::apply_played_change(self, &item_id, played);
            }
            // A landed target retires its terminal failure mark, so a later
            // cache miss can fetch it again.
            ClientLibraryEffect::FeedTargetLanded { lib_idx, selection } => {
                self.drop_feed_refresh_target(lib_idx, &selection);
                if let Some(claim) = self.feed_claim_mut(lib_idx) {
                    claim.failed.remove(&selection);
                }
            }
            // A failed target records the mark, so the shown pass skips it
            // until a user press clears it and no repaint retries it.
            ClientLibraryEffect::FeedTargetFailed { lib_idx, selection } => {
                self.drop_feed_refresh_target(lib_idx, &selection);
                if let Some(claim) = self.feed_claim_mut(lib_idx) {
                    claim.failed.insert(selection);
                }
            }
        }
    }

    /// The GUI's claim on `lib_idx`'s fetched results, for a write.
    pub(crate) fn feed_claim_mut(&mut self, lib_idx: usize) -> Option<&mut GuiEmbyFeedClaim> {
        self.emby_libs
            .get_mut(&lib_idx)
            .and_then(|stored| stored.feed_claim.as_mut())
    }

    /// Drop `lib_idx`'s refresh target `selection` (design D7a): the target's
    /// landing, its failure, or the start of its fetch ends the refresh's
    /// interest in it, and the library leaves the queue once its last target
    /// has gone.
    pub(crate) fn drop_feed_refresh_target(
        &mut self,
        lib_idx: usize,
        selection: &FeedHomeVideoSelection,
    ) {
        let Some(queued) = self.emby_feed_refresh_targets.get_mut(&lib_idx) else {
            return;
        };
        queued.retain(|target| target != selection);
        if queued.is_empty() {
            self.emby_feed_refresh_targets.remove(&lib_idx);
        }
    }
}

/// The GUI Client's library stores, as the core's library event seam takes
/// them (design D4a (c)): the state reads and writes its own fields, through
/// the `app` the core passes for the work that stays the core's.
impl ClientLibraryStores for GuiClientState {
    fn wants_feed_target(
        &self,
        app: &App,
        lib_idx: usize,
        target: &FeedHomeVideoSelection,
    ) -> bool {
        // The claim this state holds still wants the target, checked against
        // the effective set the core's root listing resolves.
        self.emby_libs
            .get(&lib_idx)
            .is_some_and(|selection| selection.feed_claim.is_some())
            && emby_feed_wants_target_in_set(app, self, lib_idx, target)
    }

    fn apply(&mut self, app: &mut App, effect: ClientLibraryEffect) {
        self.apply_library_effect(app, effect);
    }
}

/// The auto-hide preference a fresh Client state starts from (design D4 leaves
/// the `gui_player_auto_hide` key a Client key, so its reader sits beside the
/// state it fills, beside `save_player_auto_hide`).
#[must_use]
pub(crate) fn player_auto_hide_from_prefs(prefs: &serde_json::Value) -> bool {
    prefs["gui_player_auto_hide"].as_bool().unwrap_or(false)
}
