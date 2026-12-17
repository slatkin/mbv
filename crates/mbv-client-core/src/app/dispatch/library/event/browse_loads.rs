use crate::app::dispatch::library::stores::ClientLibraryStores;
use crate::app::state::events::BrowseEvent;
use crate::app::{App, BrowseLevel};
use mbv_emby_model::EmbyItem;
use mbv_ui_model::browse::{BrowseResting, ServerRows};
use mbv_ui_model::sort_filter::LIBRARY_PILL_THRESHOLD;

impl App {
    pub(super) fn handle_browse_event(
        &mut self,
        ev: BrowseEvent,
        stores: Option<&mut dyn ClientLibraryStores>,
    ) {
        match ev {
            BrowseEvent::Loaded {
                lib_idx,
                parent_id,
                level,
            } => self.handle_lib_loaded(lib_idx, &parent_id, *level),
            BrowseEvent::PageAppended {
                lib_idx,
                parent_id,
                items,
                total_count,
            } => self.handle_lib_page_appended(lib_idx, &parent_id, items, total_count),
            BrowseEvent::Refreshed {
                lib_idx,
                parent_id,
                items,
                total_count,
            } => self.handle_lib_refreshed(lib_idx, &parent_id, items, total_count),
            BrowseEvent::SearchItemsLoaded {
                lib_idx,
                parent_id,
                items,
            } => self.handle_search_items_loaded(lib_idx, &parent_id, items),
            BrowseEvent::AllItemsPrefetched {
                lib_idx,
                parent_id,
                items,
            } => self.handle_all_items_prefetched(lib_idx, &parent_id, items),
            BrowseEvent::FeedHomeVideoSelectionLoaded {
                lib_idx,
                parent_id,
                selection,
                items,
            } => match stores {
                // The landed target's store work passes straight down: the
                // handler reads the Client's wanted-selection answer and
                // applies `FeedTargetLanded` through the same `stores`, at the
                // position the direct claim write held (before the items land).
                Some(stores) => {
                    self.handle_feed_home_video_selection_loaded(
                        lib_idx,
                        &parent_id,
                        selection,
                        items,
                        Some(stores),
                    );
                }
                None => self.handle_feed_home_video_selection_loaded(
                    lib_idx, &parent_id, selection, items, None,
                ),
            },
            BrowseEvent::FeedHomeVideoFolderCountLoaded {
                lib_idx,
                parent_id,
                folder_id,
                count,
            } => self
                .handle_feed_home_video_folder_count_loaded(lib_idx, &parent_id, &folder_id, count),
            BrowseEvent::FindResolved(target) => {
                self.pending_library_find = Some(target);
            }
            BrowseEvent::NavigateTo {
                lib_idx,
                landing,
                switch_tab,
            } => self.handle_navigate_to_event(lib_idx, landing, switch_tab),
            BrowseEvent::RestoreLibraryPosition {
                lib_idx,
                requested_position,
                position,
                nav_stack,
            } => self.handle_restored_library_position(
                lib_idx,
                &requested_position,
                position,
                nav_stack,
            ),
        }
    }

    /// #745: drop a root-level `Loaded` whose fetch key no longer matches the
    /// current root (a UI-state reset discarded its browse intent). If the
    /// dropped completion was an unfiltered root's only in-flight load,
    /// re-issue it under the reset fields so the default root still completes;
    /// a filtered root's own refresh owns its reload. Returns `true` when the
    /// completion was rejected.
    fn drop_stale_root_completion(
        &mut self,
        lib_idx: usize,
        parent_id: &str,
        level: &BrowseLevel,
    ) -> bool {
        let stale = self
            .libs
            .get(lib_idx)
            .and_then(|lib| lib.nav_stack.first().filter(|_| lib.nav_stack.len() == 1))
            .is_some_and(|root| {
                root.parent_id == parent_id
                    && mbv_ui_model::browse::LevelFetchKey::from_level(root)
                        != mbv_ui_model::browse::LevelFetchKey::from_level(level)
            });
        if !stale {
            return false;
        }
        if self.libs[lib_idx].nav_stack[0].loading
            && self.libs[lib_idx].nav_stack[0].letter_filter.is_none()
        {
            let root = &self.libs[lib_idx].nav_stack[0];
            let (parent_id, title) = (root.parent_id.clone(), root.title.clone());
            let (item_types, unplayed_only) = (root.item_types.clone(), root.unplayed_only);
            let (sort_by, sort_order) = (root.sort_by.clone(), root.sort_order.clone());
            tracing::warn!(
                name: "browse.root_completion_dropped_stale",
                target: "browse",
                library_index = lib_idx,
                parent = %parent_id,
                incoming_sort_by = %level.sort_by,
                root_sort_by = %sort_by,
                "dropped stale root completion; re-issuing under root fields"
            );
            self.spawn_browse(
                lib_idx,
                parent_id,
                title,
                item_types,
                unplayed_only,
                sort_by,
                sort_order,
            );
        }
        true
    }

    pub(super) fn retain_grouped_music_level_items(&self, lib_idx: usize, level: &mut BrowseLevel) {
        crate::app::dispatch::library::browse::retain_grouped_music_level_items(
            level,
            self.is_grouped_music_library(lib_idx),
        );
    }

    pub(super) fn handle_lib_loaded(
        &mut self,
        lib_idx: usize,
        parent_id: &str,
        mut level: BrowseLevel,
    ) {
        // #745: a root-level load issued before a UI-state reset carries the
        // fetch fields the reset discarded. The root's parent id survives the
        // reset, so `handle_loaded_level`'s parent match cannot reject it;
        // compare the full fetch key and drop the stale completion instead.
        if self.drop_stale_root_completion(lib_idx, parent_id, &level) {
            return;
        }
        // Filtering belongs at the event boundary so every level-row producer
        // (including refresh and restore) applies the same server-row
        // accounting invariant.
        self.retain_grouped_music_level_items(lib_idx, &mut level);
        // An implicit-group library's root listing is its albums; the root
        // level shows the one synthetic group instead.
        if self.libs[lib_idx].nav_stack.len() == 1 {
            self.install_implicit_music_group_root(lib_idx, &mut level);
        }
        // The drain's own parent id tells a root load apart from a deeper
        // level's load for the pending Series landing retry below.
        self.handle_loaded_level(lib_idx, parent_id, level);
        if let Some(mode) = self.libs[lib_idx].tv_content_mode.clone()
            && let Some(level) = self.libs[lib_idx].nav_stack.last_mut()
        {
            level.tv_content_mode = Some(mode);
        }
        self.maybe_capture_library_total_and_apply_default_pill(lib_idx);
        self.maybe_auto_push_tv_season_level(lib_idx);
        self.maybe_auto_push_music_group_level(lib_idx);
        self.complete_hidden_root_listing(lib_idx);
        self.maybe_fetch_next_page(
            lib_idx,
            self.libs[lib_idx]
                .nav_stack
                .last()
                .map_or(0, |l| l.resting().cursor()),
        );
        self.spawn_all_items_prefetch(lib_idx);
        // A pending Series landing retries once this library's ROOT level has
        // drained (U2 correction: ensure-then-land); a deeper level's load
        // re-arms and waits.
        self.retry_pending_series_landing(lib_idx, parent_id);
    }

    /// On the FIRST unfiltered load of a library's top browse level, this
    /// captures the library's TRUE total (`LibraryTab.library_total`) --
    /// `get_user_views` doesn't carry child counts, so this fetch's
    /// `total_count` is the only place that number comes from. If the
    /// library qualifies for the letter-range pill row
    /// (`LIBRARY_PILL_THRESHOLD`) and no pill was already restored from a
    /// saved session, this applies the library's default first-range pill and
    /// issues one scoped refresh to replace the level's items with that range -- see
    /// plan §5. A no-op for every subsequent load of the same level
    /// (`library_total` is already `Some`), for music/feed/podcast
    /// libraries, and for non-root levels.
    pub(in crate::app) fn maybe_capture_library_total_and_apply_default_pill(
        &mut self,
        lib_idx: usize,
    ) {
        let Some(lib) = self.libs.get(lib_idx) else {
            return;
        };
        if lib.library_total.is_some() || lib.library.collection_type == "music" {
            return;
        }
        if lib.nav_stack.len() != 1 {
            return;
        }
        let Some(level) = lib.nav_stack.first() else {
            return;
        };
        if level.loading || level.letter_filter.is_some() {
            return;
        }
        let total = level.rows.total();
        let parent_id = level.parent_id.clone();
        let is_tv = lib.library.collection_type == "tvshows";
        let filter_kind = mbv_ui_model::sort_filter::LetterFilterKind::from_collection_type(
            lib.library.collection_type.as_str(),
        );
        // The key clones the level's fetch fields, so build it before the
        // mutations below release the `level` borrow.
        let key = mbv_ui_model::browse::LevelFetchKey::from_level(level);
        if let Some(lib) = self.libs.get_mut(lib_idx) {
            lib.library_total = Some(total);
        }
        if is_tv {
            // An explicit mode outranks the first-load default: a Series
            // landing stamps All before its list lands, and the default
            // applies only while the library has no mode yet. Latest stays
            // the default for an ordinary first open (user rule, 2026-10-11).
            let mode = self.libs[lib_idx]
                .tv_content_mode
                .clone()
                .unwrap_or_else(|| mbv_ui_model::sort_filter::resolve_tv_content_mode(total, None));
            let latest = mode == mbv_queue::TvContentMode::Latest;
            if let Some(lib) = self.libs.get_mut(lib_idx) {
                lib.tv_content_mode = Some(mode.clone());
                if let Some(level) = lib.nav_stack.last_mut() {
                    level.tv_content_mode = Some(mode);
                }
            }
            if latest {
                if let Some(last) = self.libs[lib_idx].nav_stack.last_mut() {
                    last.loading = true;
                    last.items.clear();
                }
                self.spawn_tv_latest(lib_idx, parent_id, self.libs[lib_idx].library.name.clone());
            }
            return;
        }
        if !self.letter_pills || total <= LIBRARY_PILL_THRESHOLD {
            return;
        }
        let filter = mbv_ui_model::sort_filter::LetterFilter::default_filter_for_kind(filter_kind);
        let mut key = key;
        key.letter_filter = Some(filter.clone());
        if let Some(last) = self.libs[lib_idx].nav_stack.last_mut() {
            last.loading = true;
            last.letter_filter = Some(filter);
        }
        self.spawn_refresh(lib_idx, 0, key);
    }

    pub(super) fn handle_lib_page_appended(
        &mut self,
        lib_idx: usize,
        parent_id: &str,
        items: Vec<EmbyItem>,
        total_count: usize,
    ) {
        let fetched_rows = items.len();
        let mut items = Some(items);
        if let Some(items) = items.as_mut() {
            crate::app::dispatch::library::browse::retain_grouped_music_items(
                items,
                self.is_grouped_music_library(lib_idx),
            );
        }
        self.update_current_browse_level(lib_idx, parent_id, true, |last| {
            last.items.extend(items.take().unwrap());
            last.rows.page(fetched_rows, total_count);
            last.loading = false;
        });
        self.normalize_current_browse_level_items(lib_idx);
        self.complete_hidden_root_listing(lib_idx);
        self.maybe_fetch_next_page(
            lib_idx,
            self.libs[lib_idx]
                .nav_stack
                .last()
                .map_or(0, |l| l.resting().cursor()),
        );
    }

    /// The hidden-root-listing completion hook: some collection kinds hide a
    /// root listing inside the generic browse flow and owe work when it
    /// completes. One call per generic handler (`Loaded`, `PageAppended`);
    /// the hook dispatches per kind internally. The feed home-video group
    /// view is the current kind: its root is a folder listing whose
    /// completion drives the count fan-out and the restored pill index
    /// (design D2/D3). A refreshed hidden root has its own hook
    /// (`complete_feed_home_video_refresh`), which owns the refreshed-root
    /// guard and returns the disposition the pagination re-arm needs.
    pub(in crate::app) fn complete_hidden_root_listing(&mut self, lib_idx: usize) {
        self.maybe_complete_feed_home_video_listing(lib_idx);
    }

    pub(super) fn handle_lib_refreshed(
        &mut self,
        lib_idx: usize,
        parent_id: &str,
        items: Vec<EmbyItem>,
        total_count: usize,
    ) {
        let mut items = Some(items);
        let updated = self.update_current_browse_level(lib_idx, parent_id, false, |last| {
            last.items = items.take().unwrap();
            last.rows = ServerRows::loaded(last.items.len(), total_count);
            last.loading = false;
        });
        if updated {
            let grouped_music = self.is_grouped_music_library(lib_idx);
            if self.libs[lib_idx].nav_stack.len() == 1
                && let Some(group) = self.implicit_music_group(lib_idx)
                && let Some(root) = self.libs[lib_idx].nav_stack.first_mut()
            {
                root.items = vec![group];
                root.rows = ServerRows::loaded(1, 1);
            }
            if let Some(level) = self
                .libs
                .get_mut(lib_idx)
                .and_then(|lib| lib.nav_stack.last_mut())
            {
                crate::app::dispatch::library::browse::retain_grouped_music_level_items(
                    level,
                    grouped_music,
                );
            }
        }
        self.normalize_current_browse_level_items(lib_idx);
        // A feed-view root listing refresh re-reads the folder listing (design
        // D2): the session cache drops, the counts re-query, and the current
        // selection refetches through the shown projection's lazy-fetch
        // trigger; unloaded pills stay unloaded. The hook owns the guard —
        // the feed-view library check plus the single-root parent match — and
        // returns whether the refreshed root was the hidden listing, so the
        // pagination re-arm below sees one disposition instead of a
        // per-kind predicate that must agree with the hook's own guard.
        let is_feed_root_refresh = self.complete_feed_home_video_refresh(lib_idx, parent_id);
        self.spawn_all_items_prefetch(lib_idx);
        // A group switch (music) or pill switch / stop-refresh (TV series
        // root) refreshes the level in place -- no `Loaded` event, no
        // App-side cursor movement -- so re-arm completion pagination here;
        // see `is_music_group_view` and `is_tv_series_root_view`. A feed-view
        // root listing refresh that landed only part of the folders (the
        // library total grew since the last full pagination) resumes its
        // unconditional pagination the same way: the refresh-completion work
        // waits for the full listing, and the final page append completes it
        // (review P2, b603f329b..9e454b62d).
        if self.is_music_group_view(lib_idx)
            || self.is_tv_series_root_view(lib_idx)
            || is_feed_root_refresh
        {
            self.maybe_fetch_next_page(lib_idx, 0);
        }
    }

    pub(super) fn handle_restored_library_position(
        &mut self,
        lib_idx: usize,
        requested_position: &mbv_queue::LibraryPosition,
        position: mbv_queue::LibraryPosition,
        nav_stack: Vec<BrowseLevel>,
    ) {
        if self.saved_library_position(lib_idx).as_ref() != Some(requested_position) {
            return;
        }
        let nav_stack =
            self.restore_library_position_levels(lib_idx, requested_position, nav_stack);
        let position = self.rebuild_restored_library_position(
            lib_idx,
            position,
            requested_position,
            &nav_stack,
        );

        // A restore an armed pending Series landing is waiting on is never
        // stale: the landing spawned it and cannot retry until it applies,
        // and the landing is initiated from another tab (queue "Go to
        // Library") whose tab switch happens only on completion.
        let serves_pending_landing = self
            .pending_series_landing
            .as_ref()
            .is_some_and(|pending| pending.lib_idx == lib_idx);
        if self.active_library_position_scope_for(lib_idx).is_none() && !serves_pending_landing {
            return;
        }
        if let Some(lib) = self.libs.get_mut(lib_idx) {
            lib.apply_library_position(&position, nav_stack);
        }
        self.finish_restored_library_position(lib_idx);
        // Deliberately no `spawn_all_items_prefetch` call here (unlike
        // `handle_lib_loaded`'s sibling call, which is safe): this method
        // fires for every library restored at app *startup*, all
        // concurrently. Eagerly fetching+parsing a whole library's worth of
        // full-field items (People, MediaStreams, ...) here piles CPU-bound
        // JSON parsing on top of N other libraries' simultaneous restore
        // fetches and visibly stalls first paint of the default library
        // (#260). `all_items` is a pure cache for instant fuzzy-search open
        // via the unified search modal. The modal reads it lazily
        // (see `AllItemsPrefetched` handling), so nothing here requires
        // it to be warm. If you're tempted to add
        // this back, don't: benchmark against a library with 500+ items
        // first and check `~/.local/state/mbv/mbv.log` for `parent=<id>`
        // `http=`/`parse=` timings from `get_items_sorted`.
    }

    fn restore_library_position_levels(
        &self,
        lib_idx: usize,
        requested_position: &mbv_queue::LibraryPosition,
        mut nav_stack: Vec<BrowseLevel>,
    ) -> Vec<BrowseLevel> {
        for (index, level) in nav_stack.iter_mut().enumerate() {
            self.retain_grouped_music_level_items(lib_idx, level);
            if index == 0 {
                self.install_implicit_music_group_root(lib_idx, level);
            }
            // A position saved before pill fetch fields were aligned carries the
            // legacy `SortName` root key on a Latest/Upcoming level; align it so
            // the next pill response is not dropped as stale (#745 guard).
            if index == 0
                && let Some(mode) = level.tv_content_mode.clone().or_else(|| {
                    self.libs
                        .get(lib_idx)
                        .and_then(|lib| lib.tv_content_mode.clone())
                })
            {
                crate::app::dispatch::library::browse::align_level_to_tv_mode(level, &mode);
            }
            if let Some(saved_level) = requested_position.levels.get(index) {
                let cursor = saved_level
                    .focused_item_id
                    .as_ref()
                    .and_then(|id| level.items.iter().position(|item| &item.id == id))
                    .unwrap_or_else(|| {
                        saved_level
                            .cursor_index
                            .min(level.items.len().saturating_sub(1))
                    });
                level.resting = BrowseResting::new(
                    cursor,
                    BrowseLevel::scroll_for_cursor(cursor, self.lib_page_size()),
                );
            }
        }
        // A saved child below a newly empty folder is no longer a reachable
        // path. The worker may have fetched it before the boundary filter ran,
        // so stop at the deepest retained parent.
        let mut valid_levels = nav_stack.len().min(1);
        while valid_levels < nav_stack.len() {
            let parent_id = nav_stack[valid_levels].parent_id.as_str();
            if nav_stack[valid_levels - 1]
                .items
                .iter()
                .any(|item| item.id == parent_id)
            {
                valid_levels += 1;
            } else {
                break;
            }
        }
        nav_stack.truncate(valid_levels);
        nav_stack
    }

    fn rebuild_restored_library_position(
        &self,
        lib_idx: usize,
        mut position: mbv_queue::LibraryPosition,
        requested_position: &mbv_queue::LibraryPosition,
        nav_stack: &[BrowseLevel],
    ) -> mbv_queue::LibraryPosition {
        // Rebuild the saved position from the filtered levels so a dropped
        // empty folder cannot leave a stale focused id or server-row count.
        let library_total = position
            .levels
            .first()
            .and_then(|level| level.library_total);
        position.levels = nav_stack
            .iter()
            .map(BrowseLevel::to_position_level)
            .collect();
        if let Some(root) = position.levels.first_mut() {
            root.library_total = library_total;
            root.tv_content_mode =
                (self.libs[lib_idx].library.collection_type == "tvshows").then(|| {
                    mbv_ui_model::sort_filter::resolve_tv_content_mode(
                        library_total.unwrap_or_default(),
                        requested_position
                            .levels
                            .first()
                            .and_then(|level| level.tv_content_mode.as_ref()),
                    )
                });
            if let Some(mbv_queue::TvContentMode::Range(index)) = &root.tv_content_mode {
                root.letter_filter_index = Some(*index);
            } else if root.tv_content_mode.is_some() {
                root.letter_filter_index = None;
            }
        }
        position
    }

    fn finish_restored_library_position(&mut self, lib_idx: usize) {
        // Positions saved before the letter-pill feature existed carry no
        // `library_total`, so without this call `should_show_letter_pills`
        // would stay false forever for those libraries. This is a no-op for
        // saves that already have `library_total` set (see the function's
        // own early-return checks).
        self.maybe_capture_library_total_and_apply_default_pill(lib_idx);
        let feed_counted_ids = self.feed_home_video_counted_folder_ids(lib_idx);
        let restored = self
            .libs
            .get(lib_idx)
            .map(|lib| lib.library_position_snapshot(&feed_counted_ids));
        if restored.as_ref() != self.saved_library_position(lib_idx).as_ref()
            && let Some(restored) = restored
        {
            self.replace_saved_library_position(lib_idx, restored);
        }
        // A pending Series landing retries against the restored root corpus.
        // `arm` only pays the whole-library prefetch for a user-initiated
        // pending landing, so a startup restore stays in the no-prefetch
        // regime the note below protects.
        if let Some(parent_id) = self
            .libs
            .get(lib_idx)
            .and_then(|lib| lib.nav_stack.first())
            .map(|lvl| lvl.parent_id.clone())
        {
            self.retry_pending_series_landing(lib_idx, &parent_id);
        }
    }
}
