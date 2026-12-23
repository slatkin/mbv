pub(in crate::app) mod global;

use crate::app::SidebarId;
use crate::app::{BrowseEvent, MusicEvent};

use self::global::{
    CachedPodcastEpisode, EMBY_SEARCH_REQUEST_HITS, MAX_HITS_PER_SERVICE, context_label,
    map_emby_search_hits, search_audiobookshelf_libraries, search_subsonic_folders,
};
use super::browse::{
    build_album_index_with, fetch_all_album_index_items, recursive_album_search_eligible,
    retain_grouped_music_level_items,
};
use crate::app::App;
use crate::app::{
    AlbumIndexState, AlbumSearchEntry, BrowseLevel, LibEvent, PAGE_SIZE, PREFETCH_AHEAD,
};
use mbv_audiobookshelf::AudiobookshelfClient;
use mbv_config::{FeedSubscription, Service};
use mbv_core::service_runtime::ServiceState;
use mbv_queue::FeedEntry;
use mbv_ui_model::browse::{BrowseResting, ServerRows};
use mbv_ui_model::context_menu::FindInLibraryRequest;
use mbv_ui_model::feed_tab::FeedTabState;
use mbv_ui_model::search_sidebar::{GlobalSearchHit, GlobalSearchResponse, SearchService};
use std::collections::{HashMap, HashSet};

impl App {
    /// The Services Global Search can query right now, in the canonical order
    /// every surface lists them in (design D1 of
    /// `expand-global-search-services`): each one enabled in `[services]` and
    /// holding the client and content its search runs over. A Service with no
    /// client, no library, or no subscription has nothing to answer with, so
    /// it is left out instead of being queried for nothing. Snapcast is a
    /// Management Service and never appears.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    #[must_use]
    pub fn searchable_services(&self) -> Vec<SearchService> {
        SearchService::ALL
            .into_iter()
            .filter(|service| self.service_is_searchable(*service))
            .collect()
    }

    /// Whether `service` meets the enablement and content gates
    /// [`Self::searchable_services`] applies to it.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    fn service_is_searchable(&self, service: SearchService) -> bool {
        match service {
            SearchService::Emby => {
                self.service_enabled(Service::Emby)
                    && self.emby_snapshot().is_some()
                    && !self.libs.is_empty()
            }
            SearchService::Audiobookshelf => {
                self.service_enabled(Service::Audiobookshelf)
                    && self.audiobookshelf_service_state() == ServiceState::Ready
                    && !self.audiobookshelf_libraries.is_empty()
            }
            SearchService::Subsonic => {
                self.service_enabled(Service::Subsonic)
                    && self.subsonic_music_client_ready()
                    && self.subsonic_music_folder_count() > 0
            }
            SearchService::Feeds => {
                self.service_enabled(Service::Feeds) && self.has_feeds_subscriptions()
            }
        }
    }

    /// Open the global search sidebar. Sets the flag; the shell Model mounts
    /// the `SearchSidebarComponent` when it syncs after this call (task 3.2).
    pub(in crate::app) fn open_search_sidebar(&mut self) {
        self.request_sidebar_open(SidebarId::Search);
    }

    /// The Feeds Service's answer to `query`, computed on the calling thread
    /// from what the Feeds tab already holds (design D3 of
    /// `expand-global-search-services`): no request leaves the process, so the
    /// answer is ready on the tick that asked.
    ///
    /// The match is a case-insensitive substring match on the trimmed `query`.
    /// Matching subscriptions answer first, then matching entries newest-first,
    /// and at most `MAX_HITS_PER_SERVICE` rows answer in all, so one long
    /// subscription list never crowds the other Services out of the dropdown.
    #[must_use]
    pub fn search_feeds_in_memory(&self, query: &str) -> Vec<GlobalSearchHit> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        let feeds = self.feeds_state();
        let mut hits = Vec::new();
        for subscription in &feeds.subscriptions {
            if !matches_query(&subscription.name, &query)
                && !matches_query(&subscription.url, &query)
            {
                continue;
            }
            hits.push(feed_subscription_hit(subscription));
        }
        for (subscription, entry) in matching_entries_newest_first(feeds, &query) {
            hits.push(feed_entry_hit(subscription, entry));
        }
        hits.truncate(MAX_HITS_PER_SERVICE);
        hits
    }

    /// Spawn the worker that answers `query_id` for one Service (design D2 of
    /// `expand-global-search-services`): one independent thread per Service, so
    /// a slow server answers when it answers instead of holding the other
    /// Services behind it. The worker always sends exactly one response on the
    /// App's search channel, and the surface that drains it drops an answer a
    /// newer query superseded.
    ///
    /// Feeds is the exception: every hit it can give is already in memory, so
    /// it answers on the calling thread and hands its hits back as `Some`,
    /// with nothing sent on the channel. Every Service that runs a request
    /// answers `None`, because its worker sends instead.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub fn spawn_global_search_for_service(
        &self,
        query_id: u64,
        service: SearchService,
        query: String,
    ) -> Option<Vec<GlobalSearchHit>> {
        match service {
            SearchService::Feeds => Some(self.search_feeds_in_memory(&query)),
            SearchService::Emby => {
                self.spawn_emby_global_search(query_id, query);
                None
            }
            SearchService::Subsonic => {
                self.spawn_subsonic_global_search(query_id, query);
                None
            }
            SearchService::Audiobookshelf => {
                self.spawn_audiobookshelf_global_search(query_id, query);
                None
            }
        }
    }

    /// Hand one Service's answer to the App's search channel. A closed receiver
    /// drops it: the App is shutting down, so no surface would read it.
    fn send_global_search_response(
        &self,
        query_id: u64,
        service: SearchService,
        result: Result<Vec<GlobalSearchHit>, String>,
    ) {
        let _ = self.channels.search_tx.send(GlobalSearchResponse {
            query_id,
            service,
            result,
        });
    }

    /// Run `work` on a thread of its own and send its answer as `service`'s
    /// reply to `query_id` (design D2): the one place a worker builds and sends
    /// a [`GlobalSearchResponse`], so each Service names only the request it
    /// makes and the failures it reports.
    fn spawn_search_worker(
        &self,
        query_id: u64,
        service: SearchService,
        work: impl FnOnce() -> Result<Vec<GlobalSearchHit>, String> + Send + 'static,
    ) {
        let tx = self.channels.search_tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(GlobalSearchResponse {
                query_id,
                service,
                result: work(),
            });
        });
    }

    /// The Emby worker: one `search_items` request over the whole catalog, asked
    /// for more rows than the Service's cap so the navigable-type filter has
    /// room to fill it, and narrowed to the kinds Find in Library can navigate
    /// to.
    fn spawn_emby_global_search(&self, query_id: u64, query: String) {
        let Some(client) = self.emby_snapshot() else {
            self.send_global_search_response(
                query_id,
                SearchService::Emby,
                Err("Emby is not connected".to_owned()),
            );
            return;
        };
        self.spawn_search_worker(query_id, SearchService::Emby, move || {
            client
                .search_items(&query, EMBY_SEARCH_REQUEST_HITS)
                .map(|items| map_emby_search_hits(items, &query))
                .map_err(|error| error.to_string())
        });
    }

    /// The Subsonic worker: one `search2` request per Music folder, read in that
    /// folder's own layout, merged into one capped answer.
    fn spawn_subsonic_global_search(&self, query_id: u64, query: String) {
        let Some(client) = self.subsonic_runtime.gate.committed.clone() else {
            self.send_global_search_response(
                query_id,
                SearchService::Subsonic,
                Err("Subsonic is not connected".to_owned()),
            );
            return;
        };
        let folders = self.subsonic_search_folders();
        if folders.is_empty() {
            self.send_global_search_response(query_id, SearchService::Subsonic, Ok(Vec::new()));
            return;
        }
        let cached_artists = self.subsonic_cached_artists_by_folder();
        self.spawn_search_worker(query_id, SearchService::Subsonic, move || {
            search_subsonic_folders(&query, &folders, &cached_artists, |folder_id| {
                client.search2(&query, Some(folder_id), 10, 10, 15)
            })
        });
    }

    /// Every Music folder the worker searches, with the layout its `search2`
    /// answer is read in (design D3). The album-only shape is the configured
    /// one, a Client's override of one folder, or an aggregation of two or more
    /// folders -- an aggregate destination presents each folder as one level, so
    /// its `search2.artist` entries are that folder's albums.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    fn subsonic_search_folders(&self) -> Vec<(String, bool)> {
        let aggregated = {
            let config = self.config.lock().unwrap();
            config.subsonic_music.aggregate_libraries && self.subsonic_runtime.folders.len() >= 2
        };
        self.subsonic_runtime
            .folders
            .iter()
            .map(|folder| {
                (
                    folder.id.clone(),
                    aggregated || self.subsonic_album_only_for(&folder.id),
                )
            })
            .collect()
    }

    /// The artist names the Music cache voted, per Music folder: what that
    /// folder's artist rows address, since a Subsonic artist is a tag-voted
    /// display name rather than a folder the server lists (design D3).
    ///
    /// A vote belongs to the folder that listed the album it voted on, so two
    /// folders never share one: stamping every folder with every vote would
    /// address `sub:artist:<folder>:<name>` rows that folder cannot navigate
    /// to, and those rows would answer every matching query again in each
    /// folder, crowding the Service's cap before the later folders run. An
    /// album no loaded folder listing owns is left out for the same reason;
    /// the `artist` tags the folder's own `search2` answer carries still name
    /// its artists.
    pub(in crate::app) fn subsonic_cached_artists_by_folder(&self) -> HashMap<String, Vec<String>> {
        self.subsonic_runtime
            .folders
            .iter()
            .map(|folder| {
                (
                    folder.id.clone(),
                    self.subsonic_folder_cached_artists(&folder.id),
                )
            })
            .collect()
    }

    /// The tag-voted artist names of the albums `folder_id` listed, once each
    /// case-insensitively, in the order the cache voted them.
    fn subsonic_folder_cached_artists(&self, folder_id: &str) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut artists = Vec::new();
        for (_, artist) in self.subsonic_folder_album_artists(folder_id) {
            if seen.insert(artist.to_lowercase()) {
                artists.push(artist.clone());
            }
        }
        artists
    }

    /// The Audiobookshelf worker: one library search per configured library,
    /// merged with the podcast episodes the catalog already holds into one
    /// capped answer.
    fn spawn_audiobookshelf_global_search(&self, query_id: u64, query: String) {
        let setup_and_key =
            crate::app::dispatch::session::service_startup::audiobookshelf_setup_and_key(
                &self.config.lock().unwrap(),
            );
        let Some((setup, key)) = setup_and_key else {
            self.send_global_search_response(
                query_id,
                SearchService::Audiobookshelf,
                Err("Audiobookshelf is not configured".to_owned()),
            );
            return;
        };
        let libraries: Vec<(String, String)> = self
            .audiobookshelf_libraries
            .iter()
            .map(|library| (library.id.clone(), library.media_type.clone()))
            .collect();
        if libraries.is_empty() {
            self.send_global_search_response(
                query_id,
                SearchService::Audiobookshelf,
                Ok(Vec::new()),
            );
            return;
        }
        let cached_episodes = self.cached_podcast_episodes(&query);
        self.spawn_search_worker(query_id, SearchService::Audiobookshelf, move || {
            let Ok(client) = AudiobookshelfClient::new(&setup.server_url) else {
                return Err("Audiobookshelf refused its own server URL".to_owned());
            };
            search_audiobookshelf_libraries(&libraries, &cached_episodes, |library_id| {
                client.search_library_bounded(
                    &key,
                    library_id,
                    &query,
                    MAX_HITS_PER_SERVICE,
                    AudiobookshelfClient::REQUEST_HARD_BOUND,
                )
            })
        });
    }

    /// Every podcast episode the catalog already holds whose title matches
    /// `query` (design D3). A library's search only sees what that library's
    /// index holds, so an episode the Client downloaded but the index does not
    /// carry would otherwise never answer; each cached episode is paired with
    /// the show that fetched it and the library it lives in, so the merge
    /// deduplicates and lands it exactly as a server hit lands.
    fn cached_podcast_episodes(&self, query: &str) -> Vec<CachedPodcastEpisode> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        self.audiobookshelf_browse
            .iter()
            .flat_map(|state| cached_library_episodes(state, &query))
            .collect()
    }

    pub fn recursive_album_search_enabled(&self, lib_idx: usize) -> bool {
        self.libs.get(lib_idx).is_some_and(|lib| {
            recursive_album_search_eligible(
                &lib.library.collection_type,
                self.music_levels_for(lib_idx),
            )
        })
    }

    pub fn library_tabs_for_nav(&self) -> Vec<(usize, String, String)> {
        self.libs
            .iter()
            .enumerate()
            .map(|(idx, tab)| {
                (
                    idx,
                    tab.library.id.clone(),
                    tab.library.collection_type.clone(),
                )
            })
            .collect()
    }

    pub fn start_album_index(&mut self, lib_idx: usize, refresh: bool) {
        if !self.recursive_album_search_enabled(lib_idx) {
            return;
        }
        let library_id = self.libs[lib_idx].library.id.clone();
        let should_spawn = match self.album_indexes.get_mut(&library_id) {
            None => {
                self.album_indexes.insert(
                    library_id.clone(),
                    AlbumIndexState::Loading {
                        rebuild_pending: false,
                    },
                );
                true
            }
            Some(AlbumIndexState::Loading { rebuild_pending }) if refresh => {
                *rebuild_pending = true;
                false
            }
            Some(state) if refresh => {
                *state = AlbumIndexState::Loading {
                    rebuild_pending: false,
                };
                true
            }
            Some(_) => false,
        };
        if should_spawn {
            self.spawn_album_index_build(library_id);
        }
    }

    // Visibility bump: private -> `pub(in crate::app)`. Called from
    // `handle_lib_event`'s `AlbumIndexBuilt` rebuild-pending branch, which
    // stays behind in `actions.rs`.
    pub(in crate::app) fn spawn_album_index_build(&self, library_id: String) {
        let Some(client) = self.emby_snapshot() else {
            return;
        };
        let levels = self.music_levels_for_library(&library_id).to_vec();
        let tx = self.channels.lib_tx.clone();
        std::thread::spawn(move || {
            let mut fetch = |parent_id: &str, start: usize, limit: usize| {
                client.get_items_sorted(
                    parent_id,
                    None,
                    false,
                    start,
                    limit,
                    "SortName",
                    "Ascending",
                )
            };
            let result = build_album_index_with(&library_id, &levels, &mut fetch);
            let _ = tx.send(LibEvent::Music(MusicEvent::AlbumIndexBuilt {
                library_id,
                result,
            }));
        });
    }

    pub fn activate_recursive_album(&mut self, lib_idx: usize, entry: AlbumSearchEntry) -> bool {
        // A catalog change between resolve and drain can leave `lib_idx`
        // stale; a miss flashes (the caller's false branch) instead of
        // panicking on the raw index (U2 correction, matching the sibling
        // Series/Chain arms' `libs.get` guards).
        let Some(lib) = self.libs.get(lib_idx) else {
            return false;
        };
        let library_id = lib.library.id.clone();
        let library_name = lib.library.display_name();
        let grouped_music = self.is_grouped_music_library(lib_idx);
        // An implicit-group library's root level is its one synthetic group
        // (the landing's first ancestor), not a listing of the albums.
        let implicit_group = self.implicit_music_group(lib_idx);
        let Some(client) = self.emby_snapshot() else {
            return false;
        };
        let tx = self.channels.lib_tx.clone();
        std::thread::spawn(move || {
            let fetch = |parent_id: &str| {
                let mut call = |id: &str, start: usize, limit: usize| {
                    client.get_items_sorted(id, None, false, start, limit, "SortName", "Ascending")
                };
                fetch_all_album_index_items(parent_id, &mut call)
            };
            let mut parents = vec![(library_id.clone(), library_name)];
            parents.extend(
                entry
                    .ancestors
                    .iter()
                    .map(|part| (part.id.clone(), part.name.clone())),
            );
            let mut targets: Vec<String> =
                entry.ancestors.iter().map(|part| part.id.clone()).collect();
            targets.push(entry.album.id.clone());
            let mut nav_stack = Vec::new();
            for ((parent_id, title), target_id) in parents.into_iter().zip(targets) {
                let items = match (nav_stack.is_empty(), &implicit_group) {
                    (true, Some(group)) => vec![group.clone()],
                    _ => match fetch(&parent_id) {
                        Ok(items) => items,
                        Err(error) => {
                            let _ = tx.send(LibEvent::Error(error.to_string()));
                            return;
                        }
                    },
                };
                let total_count = items.len();
                let mut level = BrowseLevel {
                    parent_id,
                    title,
                    rows: ServerRows::loaded(items.len(), total_count),
                    items,
                    resting: BrowseResting::new(0, 0),
                    item_types: None,
                    unplayed_only: false,
                    sort_by: "SortName".into(),
                    sort_order: "Ascending".into(),
                    loading: false,

                    all_items: None,
                    letter_filter: None,
                    tv_content_mode: None,
                };
                // Grouped-state construction: apply the same boundary filter
                // `handle_lib_loaded` applies to every group-view level
                // before the prepared landing is published, so the built
                // stack is what the tree would have shown.
                retain_grouped_music_level_items(&mut level, grouped_music);
                let Some(cursor) = level.items.iter().position(|item| item.id == target_id) else {
                    let _ = tx.send(LibEvent::Error(format!(
                        "Album path changed before activation: missing {target_id}"
                    )));
                    return;
                };
                level.resting = BrowseResting::new(cursor, 0);
                nav_stack.push(level);
            }
            let _ = tx.send(LibEvent::Music(MusicEvent::RecursiveAlbumActivated {
                library_id,
                nav_stack,
            }));
        });
        true
    }

    // Visibility bump: private -> `pub(in crate::app)`. Called from
    // `select_letter_pill` (moved to `music_actions.rs`) plus
    // `refresh_lib`/`maybe_capture_library_total_and_apply_default_pill`,
    // which stay behind in `actions.rs`.
    pub fn spawn_refresh(
        &self,
        lib_idx: usize,
        loaded_count: usize,
        key: mbv_ui_model::browse::LevelFetchKey,
    ) {
        let mbv_ui_model::browse::LevelFetchKey {
            parent_id,
            item_types,
            unplayed_only,
            sort_by,
            sort_order,
            letter_filter,
        } = key;
        let Some(client) = self.emby_snapshot() else {
            return;
        };
        let tx = self.channels.lib_tx.clone();
        let limit = loaded_count.max(PAGE_SIZE);
        let (name_ge, name_lt) = letter_filter.map_or((None, None), |f| (f.name_ge, f.name_lt));
        std::thread::spawn(move || {
            match client.get_items_sorted_ranged(&mbv_emby::SortedItemsParams {
                parent_id: &parent_id,
                item_types: item_types.as_deref(),
                unplayed_only,
                start_index: 0,
                limit,
                sort_by: &sort_by,
                sort_order: &sort_order,
                name_ge,
                name_lt,
            }) {
                Ok((items, total_count)) => {
                    tracing::info!(name: "browse.items.refreshed", target: "browse", library_index = lib_idx, parent = %parent_id, total_count, fetched_count = items.len(), first_items = ?items.iter().take(3).map(|item| format!("{}:{}", item.id, item.name)).collect::<Vec<_>>(), "browse items refreshed");
                    let _ = tx.send(LibEvent::Browse(BrowseEvent::Refreshed {
                        lib_idx,
                        parent_id,
                        items,
                        total_count,
                    }));
                }
                Err(e) => {
                    let _ = tx.send(LibEvent::Error(e.to_string()));
                }
            }
        });
    }

    /// Arm the next source page when a focused Grouped Music artist has a
    /// child album near the loaded edge. The tree owns artist/album selection;
    /// the shell resolves these stable album targets back to its browse level
    /// here, so no component cursor or source-row index crosses the boundary.
    pub fn maybe_fetch_next_page_for_music_artist(
        &mut self,
        lib_idx: usize,
        album_targets: &[String],
    ) {
        let cursor = {
            let Some(level) = self.libs.get(lib_idx).and_then(|lib| lib.nav_stack.last()) else {
                return;
            };
            album_targets
                .iter()
                .filter_map(|target| level.items.iter().position(|item| item.id == *target))
                .max()
        };
        if let Some(cursor) = cursor {
            self.maybe_fetch_next_page(lib_idx, cursor);
        }
    }

    /// Check whether another page should be fetched for the level at the top
    /// of `lib_idx`'s nav stack, and spawn it. `cursor` is the resolved
    /// position to threshold against (the caller's live/resting cursor) —
    /// never re-read from the level, so the prefetch decision no longer
    /// depends on `BrowseLevel.cursor` (task 4.3, R7).
    pub fn maybe_fetch_next_page(&mut self, lib_idx: usize, cursor: usize) {
        self.maybe_fetch_next_page_sized(lib_idx, cursor, PREFETCH_AHEAD, PAGE_SIZE);
    }

    /// Whether `lib_idx`'s top level is a TV series root in a mode whose rows
    /// are a client-side-aggregated series corpus (`All` or a letter `Range`).
    /// Such levels must paginate to completion unconditionally: the TV
    /// workspace re-sorts and letter-buckets the series client-side and its
    /// inline search filters the loaded slice, while the component owns the
    /// selection cursor (`TvMoveRows`/`TvJumpCursor` are deliberate App
    /// no-ops), so no cursor-proximity trigger can ever fire on that surface
    /// -- see `maybe_fetch_next_page_sized`. `Latest`/`Upcoming` levels are
    /// complete by construction (`ServerRows::complete`), and an unresolved
    /// mode (`None`) is the capture load that the size default may replace, so
    /// neither qualifies.
    pub(in crate::app) fn is_tv_series_root_view(&self, lib_idx: usize) -> bool {
        self.libs.get(lib_idx).is_some_and(|lib| {
            lib.nav_stack.len() == 1
                && lib.library.collection_type == "tvshows"
                && lib.nav_stack.last().is_some_and(|lvl| {
                    matches!(
                        lvl.tv_content_mode,
                        Some(mbv_queue::TvContentMode::All | mbv_queue::TvContentMode::Range(_))
                    )
                })
        })
    }

    /// `maybe_fetch_next_page` with caller-chosen near-edge margin and page
    /// size. `cursor` is the resolved position to threshold against (the
    /// caller's live/resting cursor) — never re-read from the level, so the
    /// prefetch decision no longer depends on `BrowseLevel.cursor` (task 4.3,
    /// R7).
    pub(crate) fn maybe_fetch_next_page_sized(
        &mut self,
        lib_idx: usize,
        cursor: usize,
        ahead: usize,
        limit: usize,
    ) {
        let lib = &self.libs[lib_idx];
        let Some(lvl) = lib.nav_stack.last() else {
            return;
        };
        if lvl.loading {
            return;
        }
        if lvl.is_fully_loaded() {
            return;
        }
        // The root folder listing of a feed-home-video library isn't scrolled
        // by the user directly -- it sources the pill row's folder pills and
        // their per-folder video counts, so the pills can't decide membership
        // from a partially loaded listing. Waiting for the cursor to approach
        // the loaded edge (as normal browse levels do) would stall pagination
        // forever for libraries with more folders than PAGE_SIZE +
        // PREFETCH_AHEAD, since nothing moves the cursor on that hidden
        // level. Paginate it to completion unconditionally.
        let is_feed_home_video_root =
            lib.nav_stack.len() == 1 && self.is_feed_home_video_library(lib_idx);
        // The Grouped Music album level groups its flat items by artist
        // client-side and the tree's local inline-search filter only ever
        // searches what's loaded (never re-fetches on its own), so this level
        // paginates to completion unconditionally too, exactly like the feed
        // home-video root above -- there's no cursor-proximity heuristic that
        // stays correct once artists collapse/expand independently of the
        // underlying flat array position. `is_tv_series_root_view` levels are
        // the same shape (see its doc).
        let paginate_to_completion = is_feed_home_video_root
            || self.is_music_group_view(lib_idx)
            || self.is_tv_series_root_view(lib_idx);
        if !paginate_to_completion && cursor + ahead < lvl.items.len() {
            return;
        }
        let start_index = lvl.rows.next_page_start();
        let key = mbv_ui_model::browse::LevelFetchKey::from_level(lvl);
        if let Some(last) = self.libs[lib_idx].nav_stack.last_mut() {
            last.loading = true;
        }
        self.spawn_browse_page_sized(lib_idx, start_index, limit, key);
    }
}

/// Whether `haystack` holds `query`, which the caller has already trimmed and
/// lowercased: the Feeds match is a plain case-insensitive substring match.
fn matches_query(haystack: &str, query: &str) -> bool {
    haystack.to_lowercase().contains(query)
}

/// The entries `feeds` holds that match `query` (already trimmed and
/// lowercased), newest publish date first and an entry with no date last,
/// paired with the subscription that fetched it.
fn matching_entries_newest_first<'a>(
    feeds: &'a FeedTabState,
    query: &str,
) -> Vec<(&'a FeedSubscription, &'a FeedEntry)> {
    let mut entries: Vec<(&FeedSubscription, &FeedEntry)> = feeds
        .subscriptions
        .iter()
        .zip(&feeds.entries)
        .flat_map(|(subscription, list)| list.iter().map(move |entry| (subscription, entry)))
        .filter(|(subscription, entry)| {
            matches_query(&entry.title, query) || matches_query(&subscription.name, query)
        })
        .collect();
    // Each subscription's list arrives newest-first, but the subscriptions do
    // not interleave, so the merged list takes the Feeds tab's own order.
    entries.sort_by(|(_, left), (_, right)| {
        mbv_ui_model::feed_tab::newest_first(left.pub_date_secs, right.pub_date_secs)
    });
    entries
}

/// One subscription's Global Search hit: the Feed itself, which Find in Library
/// opens without a row to focus.
fn feed_subscription_hit(subscription: &FeedSubscription) -> GlobalSearchHit {
    GlobalSearchHit {
        key: format!("feed:sub:{}", subscription.url),
        service: SearchService::Feeds,
        title: subscription.name.clone(),
        subtitle: Some("Feed".to_owned()),
        target: FindInLibraryRequest::FeedSubscription {
            feed_url: subscription.url.clone(),
        },
        // A subscription row paints no row menu of its own, so it names none.
        menu_item: None,
    }
}

/// One entry's Global Search hit. The key length-prefixes the subscription URL,
/// so no URL/guid pair can imitate another pair's key.
fn feed_entry_hit(subscription: &FeedSubscription, entry: &FeedEntry) -> GlobalSearchHit {
    GlobalSearchHit {
        key: format!(
            "feed:entry:{}:{}{}",
            subscription.url.len(),
            subscription.url,
            entry.guid
        ),
        service: SearchService::Feeds,
        title: entry.title.clone(),
        subtitle: Some(context_label("Entry", &[Some(subscription.name.as_str())])),
        target: FindInLibraryRequest::Feed {
            feed_url: subscription.url.clone(),
            guid: entry.guid.clone(),
        },
        // An entry's menu acts on this entry itself, which `target` resolves.
        menu_item: None,
    }
}

/// One Audiobookshelf library's downloaded episodes whose title matches
/// `query` (already trimmed and lowercased), each paired with the show that
/// fetched it.
fn cached_library_episodes(
    state: &mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseState,
    query: &str,
) -> Vec<CachedPodcastEpisode> {
    let show_titles: HashMap<&str, &str> = state
        .shows
        .iter()
        .map(|show| (show.library_item_id.as_str(), show.title.as_str()))
        .collect();
    let mut cached = Vec::new();
    for (show_id, episodes) in &state.detail_cache {
        let show_title = show_titles
            .get(show_id.as_str())
            .copied()
            .unwrap_or_default();
        for episode in episodes {
            if !matches_query(&episode.title, query) {
                continue;
            }
            cached.push(CachedPodcastEpisode {
                library_id: state.library.id.clone(),
                show_title: show_title.to_owned(),
                episode: episode.clone(),
            });
        }
    }
    cached
}
