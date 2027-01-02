use crate::app::dispatch::library::artist_lookup::ArtistNameLookup;
use crate::app::dispatch::library::stores::{ClientLibraryEffect, ClientLibraryStores};
use crate::app::music::music_key;
use crate::app::state::app_struct::{LevelFillState, MAX_ALBUM_TRACKS_CACHE, insert_capped};
use crate::app::state::events::{
    FeedHomeVideoSelectionFailed, LibEvent, ModelContentEvent, MusicEvent, NavigateLanding,
    PendingSeriesHandoff, PlaylistEvent, SeriesEvent,
};
use crate::app::{
    AlbumIndex, AlbumIndexState, AlbumSearchEntry, App, dispatch::notify::ToastSeverity,
};
use mbv_emby_model::EmbyItem;
use mbv_music_model::MusicKey;
use mbv_ui_model::ui_util::sort_audio_tracks;

mod audiobookshelf;
mod browse_loads;
mod music;

/// Each variant keeps its own documented arm so a future
/// `ModelContentEvent` variant that must reach the shell drain cannot
/// silently fall through here.
impl App {
    pub fn handle_model_content_event(&mut self, ev: ModelContentEvent) {
        match ev {
            // Fills the TV library's Latest root level (row 7.1). The shell
            // drain calls this, then stores the snapshot and projects.
            ModelContentEvent::EmbyLatestSnapshotFetched { library_id, items } => {
                self.apply_tv_latest_snapshot(&library_id, items);
            }
            // Accepts the per-session Upcoming snapshot and fills a waiting
            // Upcoming root level (row 7.1).
            ModelContentEvent::TvUpcomingSnapshotFetched { library_id, items } => {
                self.accept_tv_upcoming_snapshot(&library_id, items);
            }
            // Marks the per-session request `Failed` and unsets a waiting
            // Upcoming root level's loading flag (row 7.1).
            ModelContentEvent::TvUpcomingSnapshotFailed { library_id } => {
                self.tv_upcoming_snapshot_failed(&library_id);
            }
            // The App stores the fetched rows under their source (row 6.2).
            // Every Client reaches this write through this one arm.
            ModelContentEvent::HomeRecentlyAddedFetched {
                source,
                generation,
                items,
            } => self.accept_home_recently_added(source, generation, items),
            // A Home content write lands in the App's stored snapshot (row
            // 6.2). Every Client reaches it through this one arm.
            // A refresh worker's drain retires its pending mark (the GUI list
            // headers' refresh busy fact); a stale drain clears nothing.
            ModelContentEvent::HomeRecentlyAddedDrained { kind, epoch } => {
                self.end_home_recent_refresh(kind, epoch);
            }
            ModelContentEvent::HomeContentRefreshed(content) => {
                self.apply_home_content(Some(*content));
            }
            ModelContentEvent::HomeContentCleared => self.apply_home_content(None),
        }
    }

    pub fn handle_lib_event(&mut self, ev: LibEvent, stores: Option<&mut dyn ClientLibraryStores>) {
        match ev {
            LibEvent::Browse(event) => match stores {
                // The Browse tree hands the Client's stores straight down to
                // the one arm that uses them (`FeedHomeVideoSelectionLoaded`);
                // the other arms take none.
                Some(stores) => self.handle_browse_event(event, Some(stores)),
                None => self.handle_browse_event(event, None),
            },
            LibEvent::Music(event) => self.handle_music_event(event, stores),
            LibEvent::Series(event) => self.handle_series_event(event, stores),
            LibEvent::Audiobookshelf(event) => self.handle_audiobookshelf_event(event),
            LibEvent::Playlist(event) => self.handle_playlist_event(event),
            // A feed-group target's failed fetch (gui-collection-dropdown
            // design D3): the GUI Library's store records the terminal failure
            // mark its shown pass honours, and the shared in-flight mark
            // retires. The library error cleanup runs first, so a deferred
            // navigation is disarmed and the failure shows one toast, exactly
            // as the `LibEvent::Error` arm this fetch used to send did.
            LibEvent::FeedHomeVideoSelectionFailed(event) => {
                self.handle_error(&event.error);
                handle_feed_home_video_selection_failed(self, event, stores);
            }
            // A `ModelContent` event's App-side half is
            // `handle_model_content_event`: both Clients' drains run it, and
            // the shell drain joins only its projection work after it.
            LibEvent::ModelContent(event) => self.handle_model_content_event(event),
            // One OPDS worker's answer (change `add-opds-ebook-reader`, review
            // fix for PR #1166, finding 5): the browse session or the reader
            // applies it under its own generation and request serial.
            LibEvent::Opds(completion) => self.apply_opds_completion(*completion),
            LibEvent::Error(error) => self.handle_error(&error),
        }
    }

    fn handle_music_event(&mut self, ev: MusicEvent, stores: Option<&mut dyn ClientLibraryStores>) {
        match ev {
            MusicEvent::AlbumIndexBuilt { library_id, result } => {
                self.handle_album_index_built(library_id, result);
            }
            MusicEvent::RecursiveAlbumActivated {
                library_id,
                nav_stack,
            } => self.handle_recursive_album_activated(&library_id, nav_stack),
            MusicEvent::AlbumArtistLevelFetched {
                level,
                generation,
                artists,
                track_counts,
                covers,
            } => {
                self.store_music_track_counts(level.service, generation, track_counts);
                self.store_music_covers(level.service, generation, covers);
                self.handle_album_artist_level_fetched(level, generation, artists);
            }
            MusicEvent::ArtistItemIdsFetched { artist_items } => {
                for (name, id) in artist_items {
                    ArtistNameLookup::record(self, &name, id);
                }
                // The resolver gained sources the rows resolve through, so
                // each Client re-queues the artwork its in-view rows lack.
                Self::apply_library_effects(
                    self,
                    stores,
                    &[ClientLibraryEffect::RowArtSourcesChanged],
                );
            }
            // The App half records the answer; the answer can give a row its
            // image source, so the Client re-queues the artwork its in-view
            // rows lack (`decouple-client-core` design D4a (b); the re-queue
            // the GUI's own `handle_gui_artist_name_searched` always ran).
            MusicEvent::ArtistNameSearched { name, candidates } => {
                ArtistNameLookup::searched(self, &name, candidates.as_deref());
                Self::apply_library_effects(
                    self,
                    stores,
                    &[ClientLibraryEffect::RowArtSourcesChanged],
                );
            }
            MusicEvent::GroupWarmupListed {
                generation,
                library,
                groups,
            } => self.handle_music_group_warmup_listed(generation, &library, groups),
            MusicEvent::AlbumTracksFetched { album_id, tracks } => {
                self.handle_album_tracks_fetched(album_id, tracks);
            }
            MusicEvent::AlbumTracksRefreshFailed { album_id } => {
                self.handle_album_tracks_refresh_failed(&album_id);
            }
            MusicEvent::AlbumTracksLoadFailed { album_id } => {
                self.handle_album_tracks_load_failed(album_id);
            }
            MusicEvent::SubsonicGroupsFetched {
                generation,
                library,
                result,
            } => self.handle_subsonic_groups_fetched(generation, &library, result),
            MusicEvent::SubsonicGroupWarmupListed {
                generation,
                library,
                entries,
            } => self.handle_subsonic_group_warmup_listed(generation, &library, &entries),
            MusicEvent::SubsonicAlbumTracksFetched {
                generation,
                album_id,
                result,
            } => self.handle_subsonic_album_tracks_fetched(generation, &album_id, result),
            MusicEvent::SubsonicAlbumRowsFetched {
                generation,
                listing,
                group,
                albums,
            } => self.handle_subsonic_album_rows_fetched(generation, listing, group, albums),
            MusicEvent::FilesystemGroupsFetched {
                generation,
                library,
                refresh,
                result,
            } => self.handle_filesystem_groups_fetched(generation, &library, refresh, result),
            MusicEvent::FilesystemAlbumTracksFetched {
                generation,
                album,
                refresh,
                result,
            } => self.handle_filesystem_album_tracks_fetched(generation, &album, refresh, result),
            MusicEvent::FilesystemBlockBuilt {
                generation,
                library,
                edit,
                block,
            } => self.land_filesystem_block_built(generation, &library, edit, block),
            MusicEvent::FilesystemFolderEntriesFetched {
                generation,
                dir,
                refresh,
                result,
            } => self.handle_filesystem_folder_entries_fetched(generation, &dir, refresh, result),
            // The Filesystem rename and Trash mutation landings (change
            // `filesystem-item-rename-delete`, task 2.3) are dispatch 4b of the
            // same task: the D6 cache invalidation and refresh they run land
            // there. They are documented no-ops here so the match stays
            // exhaustive in the meantime.
            MusicEvent::FilesystemRenamed { .. } | MusicEvent::FilesystemDeleted { .. } => {}
        }
    }

    /// The series cache's own arms. Each landing changes the cache, so each
    /// arm raises [`ClientLibraryEffect::SeriesContentChanged`] for a Client
    /// whose in-view loader waits on a landing: the core holds no GUI state,
    /// so the effect is how the next load starts there. The handler names no
    /// Client type.
    fn handle_series_event(
        &mut self,
        ev: SeriesEvent,
        stores: Option<&mut dyn ClientLibraryStores>,
    ) {
        match ev {
            SeriesEvent::DetailFetched {
                series_id,
                seasons,
                episodes,
            } => {
                self.handle_series_detail_fetched(
                    &series_id,
                    mbv_ui_model::browse::SeriesDetail { seasons, episodes },
                );
                Self::apply_library_effects(
                    self,
                    stores,
                    &[ClientLibraryEffect::SeriesContentChanged],
                );
            }
            SeriesEvent::SeasonEpisodesFetched {
                series_id,
                season_id,
                episodes,
            } => {
                self.handle_series_season_episodes_fetched(&series_id, season_id, episodes);
                Self::apply_library_effects(
                    self,
                    stores,
                    &[ClientLibraryEffect::SeriesContentChanged],
                );
            }
            // A failed refresh frees its loader slot and keeps the cached
            // detail, so the pump runs as it does for a landing (design D9).
            SeriesEvent::DetailRefreshFailed { series_id } => {
                self.handle_series_detail_refresh_failed(&series_id);
                Self::apply_library_effects(
                    self,
                    stores,
                    &[ClientLibraryEffect::SeriesContentChanged],
                );
            }
            SeriesEvent::SeasonEpisodesRefreshFailed {
                series_id,
                season_id,
            } => {
                self.handle_series_season_refresh_failed(&series_id, &season_id);
                Self::apply_library_effects(
                    self,
                    stores,
                    &[ClientLibraryEffect::SeriesContentChanged],
                );
            }
            // A failed first-load fetch caches nothing (PR 1065 review, finding
            // 1): the marks retire so a later report, landing, or pick starts
            // the load again. No effect here: the pump would restart the failed
            // load at once, and a sustained outage would retry it without
            // backoff; the next report or landing runs the pump, which also
            // frees the loader's slot. No toast: an in-view load is not an
            // action the user took.
            SeriesEvent::DetailLoadFailed { series_id } => {
                self.handle_series_detail_load_failed(&series_id);
            }
            SeriesEvent::SeasonEpisodesLoadFailed {
                series_id,
                season_id,
            } => {
                self.handle_series_season_load_failed(&series_id, &season_id);
            }
        }
    }

    fn handle_playlist_event(&mut self, ev: PlaylistEvent) {
        match ev {
            PlaylistEvent::ListLoaded(items) => self.handle_playlists_loaded(items),
            PlaylistEvent::ListLoadError(error) => self.handle_playlists_load_error(error),
            PlaylistEvent::ItemsLoaded { playlist_id, items } => {
                self.handle_playlist_items_loaded(&playlist_id, items);
            }
            PlaylistEvent::ItemsLoadError { playlist_id, error } => {
                self.handle_playlist_items_load_error(&playlist_id, error);
            }
            PlaylistEvent::Renamed { new_name } => {
                self.handle_playlist_renamed(&new_name);
            }
            PlaylistEvent::Deleted { name } => self.handle_playlist_deleted(&name),
        }
    }

    fn handle_all_items_prefetched(
        &mut self,
        lib_idx: usize,
        parent_id: &str,
        items: Vec<mbv_emby_model::EmbyItem>,
    ) {
        if let Some(last) = self
            .libs
            .get_mut(lib_idx)
            .and_then(|lib| lib.nav_stack.last_mut())
            .filter(|last| last.parent_id == parent_id)
        {
            last.all_items = Some(items);
        }
        // The whole-library corpus is exactly what a pending Series
        // landing was waiting for (U2 correction).
        self.retry_pending_series_landing(lib_idx, parent_id);
    }

    fn cache_nonempty_album_artist(&mut self, key: &MusicKey, artist: &str) {
        if !artist.is_empty() {
            self.album_artist_cache
                .insert(key.clone(), artist.to_string());
        }
    }

    /// Keep the track counts a level fill read, before its artists land, in the
    /// cache of the Service that read them. A fill the replaced setup outlived
    /// stores nothing.
    fn store_music_track_counts(
        &mut self,
        service: mbv_music_model::MusicService,
        generation: mbv_core::service_runtime::SetupGeneration,
        track_counts: Vec<(String, u32)>,
    ) {
        if !self.music_generation_accepts(service, generation) {
            return;
        }
        match service {
            mbv_music_model::MusicService::Subsonic => {
                self.subsonic_music.store_track_counts(track_counts);
            }
            // A Filesystem level fill reads every album folder it votes over, so
            // the folder view reports the count it read.
            mbv_music_model::MusicService::Filesystem => {
                self.filesystem_music.store_track_counts(track_counts);
            }
            // The Emby level fill reports no count: an Emby album row carries
            // its own.
            mbv_music_model::MusicService::Emby => {}
        }
    }

    fn handle_album_artist_level_fetched(
        &mut self,
        level: MusicKey,
        generation: mbv_core::service_runtime::SetupGeneration,
        artists: Vec<(String, String)>,
    ) {
        // The slot frees either way: a result the replaced setup outlived
        // lands nothing, and the queue it would drain was cleared with it.
        let warmup_completed = self.level_artist_warmups_in_flight.remove(&level);
        if !self.music_generation_accepts(level.service, generation) {
            return;
        }
        let orphan_risk = matches!(
            self.album_artist_levels.get(&level),
            Some(LevelFillState::Loading { orphan_risk: true })
        );
        if artists.is_empty() {
            // HTTP failure (or a trackless level): no fill, the level's
            // albums resolve via the existing settle/fallback path.
            self.album_artist_levels
                .insert(level, LevelFillState::Failed);
        } else {
            for (album_id, artist) in artists {
                // An empty artist is never cached: an empty cache row
                // is terminal for readers, and the album must stay
                // free to settle via the fallback path instead.
                self.cache_nonempty_album_artist(&music_key(level.service, &album_id), &artist);
            }
            self.album_artist_levels
                .insert(level, LevelFillState::Filled { orphan_risk });
        }
        if warmup_completed {
            self.drain_level_artist_warmups();
        }
    }

    fn handle_music_group_warmup_listed(
        &mut self,
        generation: mbv_core::service_runtime::SetupGeneration,
        library: &mbv_music_model::MusicLibraryRef,
        groups: Vec<mbv_emby_model::EmbyItem>,
    ) {
        // One level fill per group-level child (design D5), deduped through
        // the same `LevelFillState::action_for` decision candidate creation
        // uses (`music_fill_level`'s guard). The level has no album items in
        // hand: warm-up holds only the group listing, so orphan-`Path`
        // attribution (design D3) has no album paths. A successful warm-up is
        // marked with orphan risk and receives one path-aware upgrade when
        // that level is later browsed. A fill failure arrives as an empty
        // `AlbumArtistLevelFetched`, marking the level `Failed` (retryable)
        // with no UI error; browsing state is untouched.
        if !self.emby_runtime.accepts(generation) {
            return;
        }
        for group in groups {
            self.enqueue_level_artist_warmup(library, &group.id);
        }
    }

    /// Caches a fetched album track list. A re-fetch replaces the list and
    /// restarts its eviction age; the cache's cap evicts the oldest entry
    /// (issue #917).
    pub(in crate::app) fn cache_album_tracks(&mut self, album_id: String, tracks: Vec<EmbyItem>) {
        insert_capped(
            &mut self.album_tracks_cache,
            MAX_ALBUM_TRACKS_CACHE,
            album_id,
            tracks,
        );
    }

    fn handle_album_tracks_fetched(
        &mut self,
        album_id: String,
        mut tracks: Vec<mbv_emby_model::EmbyItem>,
    ) {
        // A queued album fetch frees its bounded slot here, and the drain arms
        // the next queued album so rows keep appearing progressively;
        // selection-driven fetches share the cache but hold no slot.
        let queued_completed = self.album_track_fetches_in_flight.remove(&album_id);
        self.album_tracks_loading.remove(&album_id);
        self.album_tracks_failed.remove(&album_id);
        // The cache is also the cursor's source of truth while the album is
        // open, so normalize it once before rendering or resolving the
        // focused track for playback.
        sort_audio_tracks(&mut tracks);
        self.cache_album_tracks(album_id, tracks);
        if queued_completed {
            self.drain_album_track_fetches();
        }
    }

    /// A failed track-list refresh (design D9): the cached tracks stay, the
    /// album's loading mark frees so a later refresh may start, and the
    /// failure shows one toast.
    fn handle_album_tracks_refresh_failed(&mut self, album_id: &str) {
        self.album_tracks_loading.remove(album_id);
        self.flash("Refresh failed".to_string(), ToastSeverity::Error);
    }

    /// A failed first load lands as an empty list, with the same marks,
    /// slot, drain, and cache writes as a landing. The album is then recorded
    /// as failed, so `music_album_landed` answers not landed until a load succeeds.
    fn handle_album_tracks_load_failed(&mut self, album_id: String) {
        self.handle_album_tracks_fetched(album_id.clone(), Vec::new());
        self.album_tracks_failed.insert(album_id);
    }

    fn handle_playlists_loaded(&mut self, items: Vec<mbv_emby_model::EmbyItem>) {
        self.playlists = items;
        self.playlists_loading = false;
    }

    fn handle_playlists_load_error(&mut self, error: String) {
        self.playlists_loading = false;
        self.flash_error(error);
    }

    fn handle_playlist_items_loaded(
        &mut self,
        playlist_id: &str,
        items: Vec<mbv_emby_model::EmbyItem>,
    ) {
        if self
            .playlists_open
            .as_ref()
            .is_some_and(|playlist| playlist.id == playlist_id)
        {
            self.playlists_open_items = items;
            self.playlists_open_loading = false;
        }
    }

    fn handle_playlist_items_load_error(&mut self, playlist_id: &str, error: String) {
        if self
            .playlists_open
            .as_ref()
            .is_some_and(|playlist| playlist.id == playlist_id)
        {
            self.playlists_open_loading = false;
        }
        self.flash_error(error);
    }

    fn handle_playlist_renamed(&mut self, new_name: &str) {
        self.dismiss_save_playlist();
        self.force_clear = true;
        self.flash(format!("Renamed to '{new_name}'"), ToastSeverity::Success);
    }

    fn handle_playlist_deleted(&mut self, name: &str) {
        self.dismiss_confirm();
        self.flash(format!("Deleted '{name}'"), ToastSeverity::Success);
    }

    fn handle_error(&mut self, error: &str) {
        self.pending_navigate_tab_switch = None;
        self.pending_series_landing = None;
        self.flash(format!("Library error: {error}"), ToastSeverity::Error);
    }

    /// Apply the store effects one library event raised, in order. A Client
    /// that keeps no library stores passes `None`, so nothing runs.
    ///
    /// The Client's stores are its own state (design D4a (c)), not the core's,
    /// so a caller that holds them applies the effects as its own events
    /// (the GUI Client's own event drain, which its
    /// step loops over). This entry serves the core
    /// instructions that run outside a Client drain.
    pub(crate) fn apply_library_effects(
        &mut self,
        stores: Option<&mut dyn ClientLibraryStores>,
        effects: &[ClientLibraryEffect],
    ) {
        let Some(stores) = stores else {
            return;
        };
        for effect in effects {
            stores.apply(self, effect.clone());
        }
    }

    /// The `RecursiveAlbumActivated` arm: install the landed nav stack and
    /// consume the deferred tab switch when it belongs to this navigation.
    fn handle_recursive_album_activated(
        &mut self,
        library_id: &str,
        nav_stack: Vec<mbv_ui_model::browse::BrowseLevel>,
    ) {
        let Some(lib_idx) = self
            .libs
            .iter()
            .position(|lib| lib.library.id == library_id)
        else {
            return;
        };
        if let Some(lib) = self.libs.get_mut(lib_idx) {
            lib.nav_stack = nav_stack;
        }
        // Entering inline track focus for the activated album is the
        // shell's job now (the component owns the cursor; the shell
        // delivers a one-shot enter request at the next sync — wide
        // only, narrow stays unfocused).
        self.save_default_library_position(lib_idx);
        // A `NavigateLanding::Album` landing defers its tab switch to
        // this drain (D4): the landed stack has replaced the nav
        // stack and the saved position above, so the switch's
        // activation compares equal and never restores. Consume it
        // only when this landing belongs to the pending navigation's
        // library; an Inline Search activation, or any other
        // library's landing, must leave it armed (U2 correction).
        let belongs_to_pending = self.pending_navigate_tab_switch.is_some_and(|idx| {
            self.libs
                .get(idx)
                .is_some_and(|lib| lib.library.id == library_id)
        });
        if belongs_to_pending && let Some(idx) = self.pending_navigate_tab_switch.take() {
            self.land_navigation_tab(idx);
        }
    }

    /// The Series landing (D1, D4, U2): put the library's root into the All
    /// series list, land on the show, or arm the pending landing while its
    /// corpus is not yet in hand. A miss against a complete corpus flashes
    /// the library error and leaves the active tab unchanged (task 4.2).
    fn land_series_navigation(
        &mut self,
        lib_idx: usize,
        reveal: Box<EmbyItem>,
        switch_tab: bool,
        episode_id: Option<String>,
    ) {
        let name = reveal.name.clone();
        if self.libs.get(lib_idx).is_none() {
            self.flash_error(format!("Could not land on '{name}' in its library"));
            return;
        }
        // A series lives in the All series list: a root level in the Latest
        // or Upcoming mode holds episodes or premieres, so the series is
        // absent from its corpus (and the whole-library prefetch would fetch
        // the same wrong kind). Put the root into All first; a load it starts
        // arms the pending landing below, which retries on the All list's
        // drain.
        self.ensure_series_root(lib_idx);
        if self.activate_searched_series(lib_idx, &reveal) {
            // D4: the landed root level (pill + cursor) is the saved position
            // from now on; the fence in `handle_restored_library_position`
            // then discards any stale pre-navigation restore.
            self.save_default_library_position(lib_idx);
            if switch_tab {
                self.land_navigation_tab(lib_idx);
            }
            // The landing completed; the Model drain owes the detail hand-off
            // (task 3.1, design D3).
            self.pending_series_handoff = Some(PendingSeriesHandoff {
                lib_idx,
                reveal,
                episode_id,
            });
        } else if !self.arm_pending_series_landing(lib_idx, reveal, switch_tab, episode_id) {
            // Miss against a complete corpus (absent item, an unloadable
            // library): flash the library-error path and leave the active tab
            // unchanged (task 4.2's semantics). A satisfiable-but-not-yet
            // corpus was armed above instead (U2 correction).
            self.flash_error(format!("Could not land on '{name}' in its library"));
        }
    }

    /// Put a TV library's root level into the All series list before a Series
    /// landing (the `item-library-navigation` series rule): a root in the
    /// Latest or Upcoming mode holds episodes or premieres, so the series
    /// cannot be found there. A load the call starts arms the pending landing,
    /// which retries on the All list's drain.
    fn ensure_series_root(&mut self, lib_idx: usize) {
        if self
            .libs
            .get(lib_idx)
            .is_none_or(|lib| lib.library.collection_type != "tvshows")
        {
            return;
        }
        if self.libs[lib_idx].nav_stack.is_empty() {
            self.ensure_lib_loaded_for(lib_idx);
        }
        self.apply_tv_letter_mode(lib_idx, &mbv_queue::TvContentMode::All);
    }

    /// Switch to the library tab an item-targeted navigation landed on.
    pub(in crate::app) fn land_navigation_tab(&mut self, lib_idx: usize) {
        self.set_library_tab(lib_idx + 1);
    }

    /// The `NavigateTo` arm: land the requested navigation target.
    fn handle_navigate_to_event(
        &mut self,
        lib_idx: usize,
        landing: NavigateLanding,
        switch_tab: bool,
    ) {
        match landing {
            NavigateLanding::Chain { mut nav_stack } => {
                for level in &mut nav_stack {
                    self.retain_grouped_music_level_items(lib_idx, level);
                }
                if let Some(lib) = self.libs.get_mut(lib_idx) {
                    lib.nav_stack = nav_stack;
                    // A completed navigation IS the saved position from now on;
                    // without this the `switch_tab` activation below compares the
                    // navigated stack against the stale saved position, takes the
                    // restore branch, and clobbers the navigation the user asked
                    // for (queue "Find in Library" / search-sidebar activation
                    // degraded to a bare tab switch).
                    self.save_default_library_position(lib_idx);
                }
                if switch_tab {
                    self.land_navigation_tab(lib_idx);
                }
            }
            NavigateLanding::Series { reveal, episode_id } => {
                self.land_series_navigation(lib_idx, reveal, switch_tab, episode_id);
            }
            NavigateLanding::Album {
                reveal,
                ancestors,
                track_id,
            } => {
                let entry = AlbumSearchEntry::from_chain(*reveal, ancestors);
                // Fully async, exactly like Inline Search's album
                // activation: the nav stack is replaced (and the
                // landed position saved) on the
                // `RecursiveAlbumActivated` drain, which then consumes
                // `pending_navigate_tab_switch` so the tab switch
                // never compares the landed stack against the stale
                // saved position (D4).
                if self.activate_recursive_album(lib_idx, entry) {
                    if switch_tab {
                        self.pending_navigate_tab_switch = Some(lib_idx);
                    }
                    // Deep selection (task 6.2, design D6): the
                    // chosen track rides the activation; the shell
                    // binds it to the activated album at the
                    // `RecursiveAlbumActivated` drain.
                    self.pending_track_selection = track_id.map(|id| (lib_idx, id));
                } else {
                    self.flash_error("Could not start the album navigation".to_string());
                }
            }
        }
    }

    /// The `SearchItemsLoaded` arm: the flat inline-search fetch re-homes
    /// the write the deleted direct flat-result projector used to do against
    /// the component: the completion lands in the nav level's `all_items`
    /// cache (the same guarded write as `AllItemsPrefetched`) and the shell's
    /// event-scoped projection (5.3d.20c) pushes it into the component. A
    /// completion racing a navigation -- `parent_id` no longer the last
    /// level's -- is stale and must not write.
    fn handle_search_items_loaded(
        &mut self,
        lib_idx: usize,
        parent_id: &str,
        items: Vec<mbv_emby_model::EmbyItem>,
    ) {
        if let Some(lib) = self.libs.get_mut(lib_idx)
            && let Some(last) = lib.nav_stack.last_mut()
            && last.parent_id == parent_id
        {
            last.all_items = Some(items);
        }
    }

    /// The `AlbumIndexBuilt` arm: arm a pending rebuild or install the built
    /// index (or its unavailability).
    fn handle_album_index_built(
        &mut self,
        library_id: String,
        result: Result<Vec<AlbumSearchEntry>, mbv_emby::EmbyError>,
    ) {
        let rebuild_pending = matches!(
            self.album_indexes.get(&library_id),
            Some(AlbumIndexState::Loading {
                rebuild_pending: true
            })
        );
        if rebuild_pending {
            self.album_indexes.insert(
                library_id.clone(),
                AlbumIndexState::Loading {
                    rebuild_pending: false,
                },
            );
            self.spawn_album_index_build(library_id);
        } else {
            match result {
                Ok(entries) => {
                    self.album_indexes.insert(
                        library_id.clone(),
                        AlbumIndexState::Ready(std::sync::Arc::new(AlbumIndex::new(entries))),
                    );
                }
                Err(error) => {
                    self.album_indexes
                        .insert(library_id.clone(), AlbumIndexState::Unavailable);
                    self.flash(
                        format!("Couldn't load album index: {error}"),
                        ToastSeverity::Error,
                    );
                }
            }
        }
    }
}

/// Land one feed-group target's failed fetch (gui-collection-dropdown design
/// D3): the fetch has returned, so retire the shared outstanding-fetch mark
/// when it names this target. Retiring the mark and the log stay here, in the
/// core. Recording the terminal failure beside the Client's claim is
/// `FeedTargetFailed`, applied through `stores` at the position the direct
/// claim write held — before the log: the shown pass then skips the target, so
/// an automatic repaint never retries it; a user press clears the mark. A
/// library the Client has not claimed keeps no mark, so the TUI's own rules
/// alone govern its fetches.
fn handle_feed_home_video_selection_failed(
    app: &mut App,
    event: FeedHomeVideoSelectionFailed,
    stores: Option<&mut dyn ClientLibraryStores>,
) {
    let FeedHomeVideoSelectionFailed {
        lib_idx,
        selection,
        error,
    } = event;
    app.retire_feed_home_video_fetch(lib_idx, &selection);
    // The Client's terminal failure mark is recorded where the direct claim
    // write used to sit — after the outstanding-fetch mark retires and before
    // the log — so it is applied through `stores` here and not collected to
    // the end of the arm.
    app.apply_library_effects(
        stores,
        &[ClientLibraryEffect::FeedTargetFailed { lib_idx, selection }],
    );
    tracing::info!(
        name: "feed.home_video.selection_fetch_failed",
        target: "feed_home_video",
        library_index = lib_idx,
        error = %error,
        "the feed-group target's items failed to load"
    );
    app.log_feed_home_video_state(lib_idx, "selection_fetch_failed");
}
