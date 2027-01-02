use crate::app::music::filesystem::QueueBlock;
use crate::app::state::playback::{DestinationLatestSource, HomeContent};
use mbv_core::service_runtime::SetupGeneration;
use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicKey, MusicLibraryRef};
use mbv_queue::QueueItem;
use mbv_ui_model::browse::{AlbumPathPart, AlbumSearchEntry, BrowseLevel};

/// Per-kind landing payload for cross-surface item navigation (design D2 of
/// change `per-destination-item-navigation`): the Movie/generic arm keeps the
/// built ancestor-chain nav stack, the show arm carries the resolved reveal
/// Series, and the album arm carries the resolved reveal album plus its
/// folder chain between the library root and it (what the recursive album
/// activation consumes). Each kind is an explicit variant so every dispatch
/// site resolves the landing exhaustively.
#[derive(Debug)]
pub enum NavigateLanding {
    /// Movie/generic video: the ancestor-chain nav stack with the cursor
    /// resting on the item (the pre-change shape, kept verbatim).
    Chain { nav_stack: Vec<BrowseLevel> },
    /// TV: land the owning Series via the searched-series activation flow
    /// (task 2.2). `reveal` is the full series item, resolved and
    /// type-verified by the worker (design D1). `episode_id` carries the
    /// chosen episode for deep selection (task 6.1, design D6) — `Some` only
    /// when the reveal was resolved from an Episode; a Season reveal stays
    /// show-level with default selection.
    Series {
        reveal: Box<EmbyItem>,
        episode_id: Option<String>,
    },
    /// Music: land the owning album via recursive album activation
    /// (task 2.3). `reveal` is the full album item; `ancestors` is the
    /// root→album folder chain the activation walks (same shape the album
    /// index builds), empty for a flat album-at-root library.
    Album {
        reveal: Box<EmbyItem>,
        ancestors: Vec<AlbumPathPart>,
        /// Deep selection (task 6.2, design D6): the chosen track's id when
        /// the reveal was resolved from an Audio track.
        track_id: Option<String>,
    },
}

/// Resolved domain target of a "Find in Library" request (from the queue
/// menu, global search activation, or Home Hero title link).
///
/// Carries pure Service/catalog identity — never GUI row keys, tree expansion
/// state, or layout assumptions — so every destination derives its own UI
/// landing from its live projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryFindTarget {
    /// An Emby Movie or generic library item.
    EmbyItem { lib_idx: usize, item_id: String },
    /// An Emby feed-view homevideo item inside its owning folder (when known).
    EmbyHomevideo {
        lib_idx: usize,
        folder_id: Option<String>,
        item_id: String,
    },
    /// An Emby TV Series, Season, or Episode.
    EmbyTv {
        lib_idx: usize,
        series_id: String,
        season_id: Option<String>,
        episode_id: Option<String>,
    },
    /// A Music artist, album, or track (Emby or Subsonic).
    Music {
        service: mbv_music_model::MusicService,
        lib_idx: usize,
        group_id: Option<String>,
        artist_id: Option<String>,
        artist_name: Option<String>,
        album_id: Option<String>,
        track_id: Option<String>,
    },
    /// An Audiobookshelf book.
    AudiobookshelfBook {
        lib_idx: usize,
        library_item_id: String,
    },
    /// An Audiobookshelf podcast show, or one of its episodes when
    /// `episode_id` is present.
    AudiobookshelfPodcast {
        lib_idx: usize,
        show_id: String,
        episode_id: Option<String>,
    },
    /// A Feed entry.
    FeedEntry { feed_url: String, guid: String },
    /// A whole Feed subscription (a Global Search result for the feed itself).
    FeedSubscription { feed_url: String },
}

/// A `NavigateLanding::Series` the target library's corpus could not satisfy
/// yet (U2 correction): armed when the library has no loaded root level, the
/// series sits outside the loaded page, or the whole-library `all_items`
/// cache is absent. `Ensure-then-land`: the arm grows the corpus via
/// `ensure_lib_loaded_for`/`spawn_all_items_prefetch` and
/// `App::retry_pending_series_landing` retries the landing on that
/// library's next `Loaded`/`AllItemsPrefetched`/restored-position drain.
/// Cleared by the retry on success (land, save, switch per D4) or on a miss
/// against a complete corpus (flash, tab unchanged), by `LibEvent::Error` or
/// `LibEvent::FeedHomeVideoSelectionFailed`, and by any manual tab change.
#[derive(Debug)]
pub struct PendingSeriesLanding {
    pub lib_idx: usize,
    pub reveal: Box<EmbyItem>,
    pub switch_tab: bool,
    /// Deep selection carried through the deferred landing (task 6.1).
    pub episode_id: Option<String>,
}

/// A completed `NavigateLanding::Series` that still owes the shell's detail
/// hand-off (task 3.1, design D3): armed by the per-kind landing on success --
/// the immediate `NavigateTo` arm or the deferred
/// `retry_pending_series_landing` -- and consumed by the shell's sync pass
/// (`Model::drain_series_navigation_handoff`), which runs the same
/// presentation sequence Inline Search's series activation runs.
///
/// Lifecycle: the landing has already succeeded when this is armed, so it is
/// NOT cleared by `LibEvent::Error` (an unrelated error after the landing must
/// not swallow the owed workspace/overlay open); it survives to the next sync
/// pass. A manual tab change in between discards it silently, without
/// surfacing an error.
#[derive(Debug)]
pub struct PendingSeriesHandoff {
    pub lib_idx: usize,
    pub reveal: Box<EmbyItem>,
    /// Deep selection carried through the hand-off (task 6.1, design D6).
    pub episode_id: Option<String>,
}

#[derive(Debug)]
pub enum BrowseEvent {
    Loaded {
        lib_idx: usize,
        parent_id: String,
        level: Box<BrowseLevel>,
    },
    PageAppended {
        lib_idx: usize,
        parent_id: String,
        items: Vec<EmbyItem>,
        total_count: usize,
    },
    Refreshed {
        lib_idx: usize,
        parent_id: String,
        items: Vec<EmbyItem>,
        total_count: usize,
    },
    SearchItemsLoaded {
        lib_idx: usize,
        parent_id: String,
        items: Vec<EmbyItem>,
    },
    AllItemsPrefetched {
        lib_idx: usize,
        parent_id: String,
        items: Vec<EmbyItem>,
    },
    /// Completion of one lazy per-selection fetch (design D2 of change
    /// `feed-view-lazy-folder-groups`): the ranged video listing for the All
    /// root or one folder pill, fetched at selection/show time. The dispatch
    /// arm stale-guards the result against the library's current selection
    /// and root parent before it stores it in the session cache.
    FeedHomeVideoSelectionLoaded {
        lib_idx: usize,
        parent_id: String,
        selection: mbv_ui_model::feed::FeedHomeVideoSelection,
        items: Vec<EmbyItem>,
    },
    /// Completion of one per-folder count query (design D1 (b) of change
    /// `feed-view-lazy-folder-groups`): the videos-only count for one folder
    /// directly under the root listing, sent by the folder's own fan-out
    /// thread so pills fill in incrementally. Every queried folder reports
    /// exactly once — `count` is `None` when the query failed — so the
    /// dispatch arm can tell when the fan-out has quiesced. The arm
    /// stale-guards the result against the library's current root parent
    /// before it records the count in the pill-membership map.
    FeedHomeVideoFolderCountLoaded {
        lib_idx: usize,
        parent_id: String,
        folder_id: String,
        count: Option<usize>,
    },
    /// A "Find in Library" worker resolved an item into its domain target.
    FindResolved(LibraryFindTarget),
    /// `switch_tab`: true for user-initiated navigation (switch to the lib tab),
    /// false for startup restore (just populate `nav_stack`, stay on current tab).
    NavigateTo {
        lib_idx: usize,
        landing: NavigateLanding,
        switch_tab: bool,
    },
    RestoreLibraryPosition {
        lib_idx: usize,
        requested_position: mbv_queue::LibraryPosition,
        position: mbv_queue::LibraryPosition,
        nav_stack: Vec<BrowseLevel>,
    },
}

#[derive(Debug)]
pub enum MusicEvent {
    AlbumIndexBuilt {
        library_id: String,
        result: Result<Vec<AlbumSearchEntry>, mbv_emby::EmbyError>,
    },
    RecursiveAlbumActivated {
        library_id: String,
        nav_stack: Vec<BrowseLevel>,
    },
    /// One level-fill request resolved (design D4 of
    /// `fix-music-artist-resolution-batching`): `artists` bulk-fills the
    /// album-artist cache for every album bucket in the level. Empty on a
    /// failed request, or on a level that named no artist at all, which marks
    /// the level `Failed`; the handler otherwise marks `Filled` on arrival.
    /// `level` carries the level's `MusicKey`, so the Service that owns the
    /// library qualifies the filled level and its album rows (design D3 of
    /// `add-subsonic-service`), and `generation` drops a fill the replaced
    /// setup outlived.
    AlbumArtistLevelFetched {
        level: MusicKey,
        generation: SetupGeneration,
        artists: Vec<(String, String)>,
        /// `(album id, track count)` for each album whose own listing the fill
        /// read. Only a Subsonic fill reads them: an Emby album row carries
        /// its count itself.
        track_counts: Vec<(String, u32)>,
        /// `(album id, cover)` for each album whose folder and first track the
        /// fill read, a miss included. Only a Filesystem fill reads them
        /// (change `add-filesystem-service`, task 8.4), and only there does a
        /// miss record that nothing more is read until the list reloads.
        covers: Vec<(String, Option<mbv_filesystem::Cover>)>,
    },
    /// The Service artist item ids a level fill's tracks named for its voted
    /// artist names, as `(name, id)` pairs. They fill the Music row art map
    /// only: an artist's `Primary` image is addressable by this id when the
    /// album folders carry no `ArtistItems` (a folder-based library).
    ArtistItemIdsFetched { artist_items: Vec<(String, String)> },
    /// One artist-name search answered (the GUI Library's artist lookup): the
    /// `(name, id)` artists the Service returned, or `None` when the request
    /// failed, so the name is searched again rather than treated as missing.
    ArtistNameSearched {
        name: String,
        candidates: Option<Vec<(String, String)>>,
    },
    /// Startup warm-up (design D5 of `fix-music-artist-resolution-batching`):
    /// a music library's group-level listing (its root children), fetched in
    /// the background once the Service became Ready. The handler queues one
    /// level fill per listed child and drains the bounded warm-up scheduler,
    /// deduped through the shared level-fill state; `library` names the
    /// library that read the listing, so each level keys by its own Service.
    /// Not presentation-affecting (no shell arm): it only mutates App
    /// caches, and failures arrive as empty `AlbumArtistLevelFetched`
    /// artists that merely mark the level `Failed`.
    GroupWarmupListed {
        generation: SetupGeneration,
        library: MusicLibraryRef,
        groups: Vec<EmbyItem>,
    },
    /// Track list for the album currently highlighted in the
    /// album-folder listing, fetched proactively (#145) so the inline album
    /// detail pane has data without a `nav_stack` drilldown.
    AlbumTracksFetched {
        album_id: String,
        tracks: Vec<EmbyItem>,
    },
    /// A refresh of an album's track list failed (design D9). The landing
    /// keeps the cached list, frees the album's loading mark, and flashes, so
    /// the view keeps painting the tracks it already had. A failure is never
    /// cached.
    AlbumTracksRefreshFailed { album_id: String },
    /// The first load of an album's track list failed. It lands as an empty
    /// list, so the cache holds the album, but the album does not count as
    /// landed (`music_album_landed`) until a later load succeeds.
    AlbumTracksLoadFailed { album_id: String },
    /// One Subsonic music folder's `getIndexes` listing landed (change
    /// `add-subsonic-service`, task 9.2): the collection selector's rows in the
    /// `["group", "album"]` shape. A failure caches nothing, so a later load
    /// starts again; `generation` drops a listing the replaced setup outlived.
    SubsonicGroupsFetched {
        generation: SetupGeneration,
        library: MusicLibraryRef,
        result: Result<Vec<mbv_subsonic::IndexChild>, mbv_subsonic::SubsonicError>,
    },
    /// One Subsonic music folder's `getIndexes` listing landed for the startup
    /// warm-up (design D7): the handler queues one level fill per entry that is
    /// a group, deduped through the shared level-fill state. The collection
    /// selector's own landing is [`MusicEvent::SubsonicGroupsFetched`]; this
    /// one only feeds the bounded warm-up, and `generation` drops a listing the
    /// replaced setup outlived.
    SubsonicGroupWarmupListed {
        generation: SetupGeneration,
        library: MusicLibraryRef,
        entries: Vec<mbv_subsonic::IndexChild>,
    },
    /// One Subsonic album's assembled track listing landed (design D6): its
    /// folder's tracks and its disc folders', in disc and track order. A
    /// failure keeps the listing the cache holds, if any, and frees the
    /// album's in-flight mark; `generation` drops a listing the replaced setup
    /// outlived.
    SubsonicAlbumTracksFetched {
        generation: SetupGeneration,
        album_id: String,
        result: Result<Vec<mbv_subsonic::SubsonicTrack>, mbv_subsonic::SubsonicError>,
    },
    /// One Subsonic album-level listing's rows landed (design D12): the album
    /// folders of a group, or the library folder's own entries in the
    /// album-only shape. The cache keys each row by its album folder id, so a
    /// play or an enqueue names the album its queue items carry. `listing` is
    /// the key the cache files the rows under: the group id in the
    /// `["group", "album"]` shape, and the library folder id in the album-only
    /// shape, whose one implicit group is the folder itself, so two folders'
    /// album-only rows never share one key. `group` is the group the listing's
    /// queue items name, absent in the album-only shape, and `generation`
    /// drops a listing the replaced setup outlived.
    SubsonicAlbumRowsFetched {
        generation: SetupGeneration,
        listing: String,
        group: Option<String>,
        albums: Vec<mbv_music_model::MusicAlbum>,
    },
    /// One Filesystem library folder's group rows landed (change
    /// `add-filesystem-service`, task 8.2): the collection selector's rows, in
    /// the shape `[filesystem.music] levels` names. A failure caches nothing, so
    /// a later load asks again, `refresh` names a read that Refresh started so a
    /// failure reports itself, and `generation` drops a read the folder list
    /// change outlived.
    FilesystemGroupsFetched {
        generation: SetupGeneration,
        library: MusicLibraryRef,
        refresh: bool,
        result: Result<Vec<mbv_music_model::MusicGroup>, mbv_filesystem::FilesystemError>,
    },
    /// One Filesystem album folder's track rows landed (change
    /// `add-filesystem-service`, task 8.2). `album` is the folder's absolute
    /// path, which is also the key the cache files the rows under. A failure
    /// keeps the rows the cache holds, so a refresh never blanks a painted
    /// tracklist, `refresh` names a read that Refresh started so a failure
    /// reports itself, and `generation` drops a read the folder list change
    /// outlived.
    FilesystemAlbumTracksFetched {
        generation: SetupGeneration,
        album: String,
        refresh: bool,
        result: Result<Vec<mbv_music_model::MusicTrack>, mbv_filesystem::FilesystemError>,
    },
    /// The queue block one Filesystem play or enqueue read (change
    /// `add-filesystem-service`, task 8.6, design D11): the album folders'
    /// tracks as this machine's queue items, built off the core thread. The
    /// landing submits `edit` when the folder list change `generation` names
    /// still holds, so a read the change outlived places no item.
    FilesystemBlockBuilt {
        generation: SetupGeneration,
        library: MusicLibraryRef,
        edit: FilesystemBlockEdit,
        block: Result<QueueBlock, mbv_filesystem::FilesystemError>,
    },
    /// One directory's immediate sub-folders, audio tracks, and resolved cover
    /// landed for plain folder view (change `add-filesystem-service`, task 8.9).
    FilesystemFolderEntriesFetched {
        generation: SetupGeneration,
        dir: String,
        refresh: bool,
        result: Result<
            (mbv_filesystem::FolderListing, Option<mbv_filesystem::Cover>),
            mbv_filesystem::FilesystemError,
        >,
    },
    /// One Filesystem rename mutation completed (change
    /// `filesystem-item-rename-delete`, task 2.3, design D3): the target that
    /// was renamed and the outcome — the destination path on success, the
    /// error on failure. `generation` drops a mutation the folder list change
    /// outlived. The landing that runs D6 cache invalidation and refresh is
    /// dispatch 4b of the same task.
    FilesystemRenamed {
        generation: SetupGeneration,
        target: mbv_ui_model::filesystem::FilesystemItemTarget,
        result: Result<std::path::PathBuf, mbv_filesystem::FilesystemError>,
    },
    /// One Filesystem Trash mutation completed (change
    /// `filesystem-item-rename-delete`, task 2.3, design D3): the targets and
    /// the per-path outcome. `generation` drops a mutation the folder list
    /// change outlived. The landing that runs D6 cache invalidation and
    /// refresh is dispatch 4b of the same task.
    FilesystemDeleted {
        generation: SetupGeneration,
        targets: Vec<mbv_ui_model::filesystem::FilesystemItemTarget>,
        result: Result<mbv_filesystem::TrashBatchOutcome, mbv_filesystem::FilesystemError>,
    },
}

/// A completed Filesystem rename or Trash mutation, recorded for the GUI (change
/// `filesystem-item-rename-delete`, task 2.3, design D6): the readable libraries
/// that contain a changed path, the paths a Trash move removed, and the
/// `(old, new)` path pair a rename moved. The GUI reconciles its own picks,
/// open collections, and cached group album rows against it; the core's own
/// cache invalidation and refresh has already run when this is recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesystemMutationNotice {
    /// The readable Filesystem library folders that contain a changed path.
    pub libraries: Vec<String>,
    /// The paths a Trash move removed from disk.
    pub deleted: Vec<std::path::PathBuf>,
    /// The `(old, new)` path pair a rename moved, when the mutation was one.
    pub renamed: Option<(std::path::PathBuf, std::path::PathBuf)>,
}

/// The one queue edit a built Filesystem block is for (change
/// `add-filesystem-service`, task 8.6, design D11): the play that replaces the
/// queue, or the append that adds the block ahead of `before`.
#[derive(Clone, Copy, Debug)]
pub enum FilesystemBlockEdit {
    /// Replace the queue with the block and play it from its start slot,
    /// shuffled when asked. `serial` is the play intent's own: a block whose
    /// reads finish after a later play's are dropped, so a slower first play
    /// never replaces the queue a newer one placed. `epoch` is the user-play
    /// epoch the request left behind (PR 1174 review): any later user play, from
    /// any Service, moves the epoch past it, and the block is then dropped.
    Play {
        serial: u64,
        epoch: u64,
        shuffle: bool,
    },
    /// Append the block from its start slot on, ahead of `before`.
    Enqueue { shuffle: bool, before: Option<u64> },
}

#[derive(Debug)]
pub enum SeriesEvent {
    /// TV series detail (seasons + episodes) fetched proactively for inline
    /// rendering when a Series is selected.
    DetailFetched {
        series_id: String,
        seasons: Vec<EmbyItem>,
        episodes: std::collections::HashMap<String, Vec<EmbyItem>>,
    },
    /// Episodes for a specific season fetched when switching seasons in
    /// series-selection mode.
    SeasonEpisodesFetched {
        series_id: String,
        season_id: String,
        episodes: Vec<EmbyItem>,
    },
    /// A stale detail's refetch failed (gui-list-header-buttons design D9):
    /// the cache keeps the detail it holds, and the loading, quiet, and stale
    /// marks retire so a later landing may retry.
    DetailRefreshFailed { series_id: String },
    /// A quiet in-view detail load failed (PR 1065 review, finding 1): the
    /// cache stores nothing, so the view never holds a poisoned empty detail,
    /// and the marks retire so a later report or landing starts the load
    /// again. The pick path's first-load failure keeps its empty fallback.
    DetailLoadFailed { series_id: String },
    /// A stale season's episode refetch failed (gui-list-header-buttons design
    /// D9): the cache keeps the episodes it holds, and the loading and stale
    /// marks retire.
    SeasonEpisodesRefreshFailed {
        series_id: String,
        season_id: String,
    },
    /// A season's first episode fetch failed (PR 1065 review, finding 1;
    /// change `shows-hero-season-sections`, D8): the cache stores no empty
    /// episode list, and the loading and stale marks retire so a later report,
    /// landing, or pick starts the load again.
    SeasonEpisodesLoadFailed {
        series_id: String,
        season_id: String,
    },
}

#[derive(Debug)]
pub enum AudiobookshelfEvent {
    DetailFetched {
        generation: mbv_core::service_runtime::SetupGeneration,
        /// The fetch's request serial (the browse state's
        /// `next_detail_request` at spawn): an arrival retires its in-flight
        /// mark and may write the cache only when the show's current mark
        /// still carries this serial.
        request: u64,
        library_item_id: String,
        result: Result<
            Vec<mbv_audiobookshelf::AudiobookshelfDownloadedEpisode>,
            mbv_audiobookshelf::AudiobookshelfError,
        >,
    },
    ShowsFetched {
        generation: mbv_core::service_runtime::SetupGeneration,
        /// The catalog request serial the fetch was issued under (the browse
        /// state's `catalog_request`): a pre-refresh result carrying a
        /// superseded serial is discarded whole.
        request: u64,
        library_id: String,
        result: Result<
            mbv_audiobookshelf::AudiobookshelfShowPage,
            mbv_audiobookshelf::AudiobookshelfError,
        >,
    },
    BooksFetched {
        generation: mbv_core::service_runtime::SetupGeneration,
        /// The catalog request serial the fetch was issued under (the browse
        /// state's `catalog_request`): a pre-refresh result carrying a
        /// superseded serial is discarded whole.
        request: u64,
        library_id: String,
        result: Result<
            mbv_audiobookshelf::AudiobookshelfBookPage,
            mbv_audiobookshelf::AudiobookshelfError,
        >,
    },
    ShelfFetched {
        generation: mbv_core::service_runtime::SetupGeneration,
        library_id: String,
        result: Result<
            Vec<mbv_audiobookshelf::AudiobookshelfShelf>,
            mbv_audiobookshelf::AudiobookshelfError,
        >,
    },
    BookDetailLoaded {
        generation: mbv_core::service_runtime::SetupGeneration,
        /// The fetch's request serial (the book browse state's
        /// `next_detail_request` at spawn): an arrival retires its in-flight
        /// mark and may write the cache only when the book's current mark
        /// still carries this serial.
        request: u64,
        library_item_id: String,
        result: Result<
            (
                Vec<mbv_audiobookshelf::AudiobookshelfChapter>,
                Vec<mbv_audiobookshelf::AudiobookshelfAudioFile>,
            ),
            mbv_audiobookshelf::AudiobookshelfError,
        >,
    },
}

#[derive(Debug)]
pub enum PlaylistEvent {
    ListLoaded(Vec<EmbyItem>),
    ListLoadError(String),
    ItemsLoaded {
        playlist_id: String,
        items: Vec<EmbyItem>,
    },
    ItemsLoadError {
        playlist_id: String,
        error: String,
    },
    Renamed {
        new_name: String,
    },
    Deleted {
        name: String,
    },
}

#[derive(Debug)]
pub enum ModelContentEvent {
    EmbyLatestSnapshotFetched {
        library_id: String,
        items: Vec<EmbyItem>,
    },
    /// One TV library's Upcoming rows for the per-session snapshot (user
    /// rule, 2026-10-11): fetched eagerly once when the TV tab loads,
    /// materialized into the root level on pill selection, and refreshed only
    /// by the focused manual refresh. The shell stores the items and fills an
    /// active Upcoming root level that is waiting for them.
    TvUpcomingSnapshotFetched {
        library_id: String,
        items: Vec<mbv_emby_model::UpcomingPremiere>,
    },
    /// The eager TV Upcoming fetch failed: the shell clears the per-session
    /// request mark so a later pill selection can retry, and unsets the
    /// loading flag of an active waiting Upcoming root level.
    TvUpcomingSnapshotFailed { library_id: String },
    /// One eligible library's Home Recently added items (spec
    /// `home-latest-sections`, "Recently added loads at launch independent of
    /// destinations"): Emby through its Latest rules,
    /// Audiobookshelf through the podcast `Newest Episodes` shelf, Feeds
    /// derived at merge time (never fetched). The App accepts the event only
    /// under the source's live Service generation and stores the items
    /// against the source; the Client that presents Home joins its
    /// projection (row 6.2).
    HomeRecentlyAddedFetched {
        source: DestinationLatestSource,
        generation: SetupGeneration,
        items: Vec<QueueItem>,
    },
    /// One Home Recently added refresh worker's drain: the spawn body sends
    /// it after its last library fetch attempt, success or failure, so the
    /// App retires that worker's pending mark for the refresh epoch it names
    /// (`App::home_recent_refresh`). A stale drain — one a newer refresh's
    /// epoch superseded — clears nothing, so the busy fact always ends when
    /// the newest refresh's workers are out.
    HomeRecentlyAddedDrained {
        kind: mbv_queue::ServiceKind,
        epoch: u64,
    },
    /// A freshly computed Continue Watching snapshot delivered by an
    /// App-internal writer. App-internal callers cannot run the shell's
    /// assignment side (eviction and the owner push), so the result travels
    /// here for the assignment that lands in the App's `home_content`.
    HomeContentRefreshed(Box<HomeContent>),
    /// The Emby service has been cleared (removed/replaced); the shell
    /// resets the stored Continue Watching items in the App's `home_content`
    /// and re-projects. The `loading` flag is intentionally untouched,
    /// matching the legacy `clear_emby_memory` which never reset it.
    HomeContentCleared,
}

/// One feed-group target's items fetch failed (gui-collection-dropdown design
/// D3): the library index, the target the fetch named, and the error. The
/// dispatch arm retires the target's outstanding-fetch mark and records the
/// GUI's terminal failure mark, which its shown pass skips until a user press
/// clears it. Both Clients' fetch paths send it, so a TUI selection's failed
/// fetch retires its mark too.
#[derive(Debug)]
pub struct FeedHomeVideoSelectionFailed {
    pub lib_idx: usize,
    pub selection: mbv_ui_model::feed::FeedHomeVideoSelection,
    pub error: String,
}

/// Library events are grouped by the App state handler that owns them.
/// A new variant goes in the family whose handler file owns its state.
#[derive(Debug)]
pub enum LibEvent {
    Browse(BrowseEvent),
    Music(MusicEvent),
    Series(SeriesEvent),
    Audiobookshelf(AudiobookshelfEvent),
    Playlist(PlaylistEvent),
    ModelContent(ModelContentEvent),
    /// One feed-group target's items fetch failed (gui-collection-dropdown
    /// design D3). Both Clients' fetch paths send it, and the GUI's store
    /// owns the terminal failure mark it records.
    FeedHomeVideoSelectionFailed(FeedHomeVideoSelectionFailed),
    /// One OPDS worker's answer (change `add-opds-ebook-reader`, review fix for
    /// PR #1166, finding 5): a catalog request, a book download, or a book file
    /// read that ran off the core thread. The drain fences it by the Service
    /// setup generation and by the request serial its slot holds.
    Opds(Box<crate::app::dispatch::opds::worker::OpdsCompletion>),
    Error(String),
}

#[derive(Debug)]
pub enum SessionEvent {
    Loaded {
        sessions: Vec<mbv_emby::SessionInfo>,
    },
    PlaylistMutationComplete {
        mutation_id: u64,
        playlist_id: String,
        origin: crate::app::state::queue_owner::QueueOrigin,
        source_playlist_id: String,
        result: Result<(), mbv_emby::EmbyError>,
    },
    PlaylistReplacementComplete {
        mutation_id: u64,
        playlist_id: String,
        origin: crate::app::state::queue_owner::QueueOrigin,
        name: String,
        result: Result<String, mbv_emby::EmbyError>,
    },
    PlaylistCreateComplete {
        mutation_id: u64,
        coordinator_key: String,
        name: String,
        origin: crate::app::state::queue_owner::QueueOrigin,
        source_playlist_id: Option<String>,
        result: Result<String, mbv_emby::EmbyError>,
    },
    Error(String),
}
