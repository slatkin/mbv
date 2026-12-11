use crate::app::dispatch::notify::ToastSeverity;
use crate::app::state::app_struct::{MAX_SERIES_DETAIL_CACHE, insert_capped};
use crate::app::state::events::{PendingSeriesHandoff, PendingSeriesLanding};
use crate::app::{App, SeriesDetail};
use mbv_emby_model::EmbyItem;
use mbv_ids::ItemId;
use mbv_ui_model::browse::ServerRows;
use mbv_ui_model::sort_filter::{
    LIBRARY_PILL_THRESHOLD, LetterFilter, LetterFilterKind, effective_sort_str,
    initial_group_artist_sort_key,
};

impl App {
    pub(in crate::app) fn is_viewing_album_folders(&self, lib_idx: usize) -> bool {
        let lib = &self.libs[lib_idx];
        if lib.library.collection_type != "music" {
            return false;
        }
        let levels = self.music_levels_for(lib_idx);
        if levels.is_empty() {
            return false;
        }
        let stack_len = lib.nav_stack.len();
        if stack_len < 1 {
            return false;
        }
        // An implicit-group config (`["album"]`) has a synthetic group level
        // above its one configured level, so the album level sits one deeper.
        if crate::app::dispatch::music::is_implicit_group_levels(levels) {
            return stack_len == 2;
        }
        levels.get(stack_len - 1).is_some_and(|s| s == "album")
    }

    /// True when a miss against `lib_idx`'s current root corpus is not yet
    /// final: an unloaded library (no level), a level still loading or showing
    /// a partial page, or an active letter pill whose `all_items` is absent can
    /// all still grow to hold the pending series. A loaded, fully listed,
    /// unfiltered level (or one whose whole-library cache is already in hand)
    /// is complete, so a miss against it is the task 4.2 miss.
    fn series_corpus_can_grow(&self, lib_idx: usize) -> bool {
        self.libs
            .get(lib_idx)
            .and_then(|lib| lib.nav_stack.last())
            .is_none_or(|lvl| {
                lvl.all_items.is_none()
                    && (lvl.loading || lvl.letter_filter.is_some() || !lvl.is_fully_loaded())
            })
    }

    /// True when `lib_idx`'s root level is materialized (not loading) but its
    /// whole-library `all_items` cache is absent, so the pending series landing
    /// needs `spawn_all_items_prefetch` to grow the corpus.
    fn series_landing_needs_prefetch(&self, lib_idx: usize) -> bool {
        self.libs
            .get(lib_idx)
            .and_then(|lib| lib.nav_stack.last())
            .is_some_and(|lvl| !lvl.loading && lvl.all_items.is_none())
    }

    /// Arm the pending Series landing and start growing the target library's
    /// corpus (`ensure_lib_loaded_for` for an unloaded library, the
    /// whole-library prefetch when the root is loaded but `all_items` is
    /// absent). Returns false when the miss is already final (complete
    /// corpus), which keeps the caller's flash-and-keep-tab path.
    pub(in crate::app) fn arm_pending_series_landing(
        &mut self,
        lib_idx: usize,
        reveal: Box<EmbyItem>,
        switch_tab: bool,
        episode_id: Option<String>,
    ) -> bool {
        if !self.series_corpus_can_grow(lib_idx) {
            return false;
        }
        self.pending_series_landing = Some(PendingSeriesLanding {
            lib_idx,
            reveal,
            switch_tab,
            episode_id,
        });
        self.ensure_lib_loaded_for(lib_idx);
        if self.series_landing_needs_prefetch(lib_idx) {
            self.spawn_all_items_prefetch(lib_idx);
        }
        true
    }

    /// Retry a pending Series landing when the target library's corpus drains
    /// (`Loaded`, `AllItemsPrefetched`, or a restored position). A success
    /// lands per D4 (land, save position, switch); a miss that can still grow
    /// re-arms and asks for the next growth step; a miss against a complete
    /// corpus flashes and leaves the tab unchanged (task 4.2). A drain for any
    /// other library (or any level other than the library root, `parent_id`)
    /// leaves the pending untouched.
    pub(in crate::app) fn retry_pending_series_landing(&mut self, lib_idx: usize, parent_id: &str) {
        let Some(pending) = self.pending_series_landing.take() else {
            return;
        };
        let root_parent = self
            .libs
            .get(lib_idx)
            .and_then(|lib| lib.nav_stack.first())
            .map(|lvl| lvl.parent_id.as_str());
        if pending.lib_idx != lib_idx || root_parent != Some(parent_id) {
            self.pending_series_landing = Some(pending);
            return;
        }
        let reveal = pending.reveal;
        let episode_id = pending.episode_id;
        let name = reveal.name.clone();
        if self.activate_searched_series(lib_idx, &reveal) {
            self.save_default_library_position(lib_idx);
            if pending.switch_tab {
                self.land_navigation_tab(lib_idx);
            }
            // The deferred landing completed on THIS drain: arm the same
            // hand-off the immediate arm arms (task 3.1), carrying the deep
            // selection (task 6.1).
            self.pending_series_handoff = Some(PendingSeriesHandoff {
                lib_idx,
                reveal,
                episode_id,
            });
        } else {
            let rearmed =
                self.arm_pending_series_landing(lib_idx, reveal, pending.switch_tab, episode_id);
            if !rearmed {
                self.flash_error(format!("Could not land on '{name}' in its library"));
            }
        }
    }

    /// Enter on an Inline Search Series result: navigate the library list to
    /// the series' natural place -- cursor on it, its letter-range pill
    /// marked when pills are shown -- using the search corpus already in
    /// hand, with no refetch. Returns false when the corpus doesn't hold the
    /// item; the caller keeps the ordinary folder activation.
    pub fn activate_searched_series(&mut self, lib_idx: usize, item: &EmbyItem) -> bool {
        if item.item_type != "Series" || item.id.is_empty() {
            return false;
        }
        let Some(level) = self.libs[lib_idx].nav_stack.last() else {
            return false;
        };
        let grouped_music = self.is_grouped_music_library(lib_idx);
        let mut corpus = level
            .all_items
            .clone()
            .unwrap_or_else(|| level.items.clone());
        // The whole-library search corpus is intentionally unfiltered, so
        // apply the same grouped-music boundary rule before projecting it
        // back into the browse level.
        crate::app::dispatch::library::browse::retain_grouped_music_items(
            &mut corpus,
            grouped_music,
        );
        // The pill group the series sorts into (pills only exist at the
        // top level of pill-eligible libraries).
        let filter = if self.should_show_letter_pills(lib_idx) {
            let filter_kind = mbv_ui_model::sort_filter::LetterFilterKind::from_collection_type(
                self.libs[lib_idx].library.collection_type.as_str(),
            );
            LetterFilter::for_sort_key_for_kind(effective_sort_str(item), filter_kind)
        } else {
            None
        };
        let mut filtered = corpus.clone();
        if let Some(filter) = &filter {
            filtered.retain(|candidate| {
                let key = effective_sort_str(candidate);
                filter.name_ge.is_none_or(|ge| key >= ge)
                    && filter.name_lt.is_none_or(|lt| key < lt)
            });
        }
        let Some(cursor) = filtered.iter().position(|i| i.id == item.id) else {
            return false;
        };
        let Some(level) = self.libs[lib_idx].nav_stack.last_mut() else {
            return false;
        };
        level.letter_filter = filter;
        level.items = filtered;
        // The level was replaced by a complete subset of the corpus: nothing
        // remains to page in, so row accounting reads fully loaded (the old
        // code left `fetched_rows` stale here and could page again).
        level.rows = ServerRows::complete(level.items.len());
        level.all_items = Some(corpus);
        level.set_resting_cursor(cursor);
        level.set_resting_scroll(0);
        level.loading = false;
        // Ensure the series detail (seasons + episodes) is fetched.
        self.fetch_series_detail(&item.id);
        self.save_default_library_position(lib_idx);
        true
    }

    /// Open the series named by a TV Upcoming premiere notice in its
    /// Workspace. The flat `Latest`/`Upcoming` level holds no series, so its
    /// corpus can never satisfy a Series landing. Switch the library to its
    /// series-bearing mode through the existing `select_letter_pill` level
    /// machinery (the letter range the series sorts into, or `All`), then arm
    /// the shared ensure-then-land path (`PendingSeriesLanding`): the series
    /// corpus drain lands the reveal and the shell's hand-off opens the Wide
    /// Workspace / Narrow Library Hero overlay.
    pub fn open_series_for_premiere(
        &mut self,
        lib_idx: usize,
        series_id: &ItemId,
        series_name: &str,
    ) {
        // The reveal's letter range comes from its name (`SortName` stays
        // empty), so it sorts like the series itself.
        let mut reveal =
            EmbyItem::folder(series_id.to_string(), series_name.to_owned(), String::new());
        reveal.item_type = "Series".into();
        if self.should_show_letter_pills(lib_idx) {
            let large = self.libs[lib_idx]
                .library_total
                .is_some_and(|total| total > LIBRARY_PILL_THRESHOLD);
            let filter_kind = LetterFilterKind::from_collection_type(
                self.libs[lib_idx].library.collection_type.as_str(),
            );
            // Range pill indices are offset by the two leading flat-mode
            // pills (`Latest`, `Upcoming`); the small-library row's `All` is
            // index 2.
            let pill_index = if large {
                LetterFilter::for_sort_key_for_kind(effective_sort_str(&reveal), filter_kind)
                    .map_or(2, |filter| filter.index + 2)
            } else {
                2
            };
            self.select_letter_pill(lib_idx, pill_index);
        } else {
            // Unresolved total/mode (e.g. a restored flat position before the
            // first load): no pill row exists to switch, so force the
            // unfiltered series fetch the landing needs.
            let Some(level) = self.libs[lib_idx].nav_stack.last_mut() else {
                return;
            };
            let mut key = mbv_ui_model::browse::LevelFetchKey::from_level(level);
            key.item_types = Some("Series".into());
            key.letter_filter = None;
            level.tv_content_mode = Some(mbv_queue::TvContentMode::All);
            level.letter_filter = None;
            level.all_items = None;
            level.items.clear();
            level.loading = true;
            level.item_types = Some("Series".into());
            level.set_resting_cursor(0);
            level.set_resting_scroll(0);
            self.libs[lib_idx].tv_content_mode = Some(mbv_queue::TvContentMode::All);
            self.spawn_refresh(lib_idx, 0, key);
        }
        // A notice never plays; a landing that is already unsatisfiable
        // simply leaves the level on the series-bearing mode.
        let _ = self.arm_pending_series_landing(lib_idx, Box::new(reveal), false, None);
    }

    /// Ensures the series detail is fetched for the wide TV component.
    pub(in crate::app) fn enter_series_selection(&mut self, _lib_idx: usize, item: &EmbyItem) {
        if item.item_type != "Series" || item.id.is_empty() {
            return;
        }
        // Ensure the series detail (seasons + episodes) is fetched.
        self.fetch_series_detail(&item.id);
    }

    /// Caches a fetched series detail. A late completion for an id already
    /// cached must not replace the newer projection, so the first entry
    /// wins. The cache's cap evicts the oldest entry (issue #917).
    pub(in crate::app) fn cache_series_detail(&mut self, series_id: &str, detail: SeriesDetail) {
        if self.series_detail_cache.contains_key(series_id) {
            return;
        }
        insert_capped(
            &mut self.series_detail_cache,
            MAX_SERIES_DETAIL_CACHE,
            series_id.to_string(),
            detail,
        );
    }

    pub(in crate::app) fn handle_series_detail_fetched(
        &mut self,
        series_id: &str,
        detail: SeriesDetail,
    ) {
        // A late completion must not replace a newer cached projection (for
        // example, a refresh that completed while this request was in flight).
        // A stale id is that rule's one exception: the refresh is the newer
        // projection, so its landing replaces the cached detail (design D9).
        if self.series_detail_stale.remove(series_id) {
            self.replace_stale_series_detail(series_id, detail);
        } else {
            self.cache_series_detail(series_id, detail);
        }
        self.series_detail_loading.remove(series_id);
        self.series_detail_fetches_in_flight.remove(series_id);
        // A quiet in-view load (design D6) caches the detail without the first
        // season's episodes: the seasons stay closed until a pick or an
        // expansion asks for them. Pending expansions still run.
        let quiet = self.series_detail_quiet.remove(series_id);
        let pending_seasons = self
            .pending_series_season_expansions
            .iter()
            .filter(|(pending_series, _)| pending_series.as_str() == series_id)
            .cloned()
            .collect::<Vec<_>>();
        for key in &pending_seasons {
            self.pending_series_season_expansions.remove(key);
        }
        let first_season_id = self
            .series_detail_cache
            .get(series_id)
            .and_then(|detail| detail.seasons.first())
            .map(|season| season.id.clone());
        if !quiet && let Some(season_id) = first_season_id {
            self.fetch_series_season_episodes(series_id.to_string(), season_id);
        }
        for (_, season_id) in pending_seasons {
            self.fetch_series_season_episodes(series_id.to_string(), season_id);
        }
        self.refresh_series_detail_loading(series_id);
    }

    pub(in crate::app) fn handle_series_season_episodes_fetched(
        &mut self,
        series_id: &str,
        season_id: String,
        episodes: Vec<EmbyItem>,
    ) {
        let key = (series_id.to_string(), season_id.clone());
        self.series_season_loading.remove(&key);
        // A stale season's landing replaces the list the cache holds; any other
        // landing keeps the first-wins rule (design D9).
        let stale = self.series_season_stale.remove(&key);
        let Some(detail) = self.series_detail_cache.get_mut(series_id) else {
            self.refresh_series_detail_loading(series_id);
            return;
        };
        if !detail.seasons.iter().any(|season| season.id == season_id)
            || (detail.episodes.contains_key(&season_id) && !stale)
        {
            self.refresh_series_detail_loading(series_id);
            return;
        }
        detail.episodes.insert(season_id, episodes);
        self.refresh_series_detail_loading(series_id);
    }

    /// Replaces a stale detail with the landed one (design D9): the seasons the
    /// new detail still holds keep the episodes the cache already held for them,
    /// so an open season never empties while its own refresh runs. An entry the
    /// cache no longer holds takes the bounded insert of a first landing.
    fn replace_stale_series_detail(&mut self, series_id: &str, mut detail: SeriesDetail) {
        let Some(old) = self.series_detail_cache.get(series_id) else {
            insert_capped(
                &mut self.series_detail_cache,
                MAX_SERIES_DETAIL_CACHE,
                series_id.to_string(),
                detail,
            );
            return;
        };
        for (season_id, episodes) in &old.episodes {
            if detail
                .seasons
                .iter()
                .any(|season| season.id.as_str() == season_id)
            {
                detail
                    .episodes
                    .entry(season_id.clone())
                    .or_insert_with(|| episodes.clone());
            }
        }
        self.series_detail_cache
            .insert(series_id.to_string(), detail);
    }

    /// A failed stale-detail refresh (design D9): the cached detail stays,
    /// and the loading, quiet, and stale marks retire so the failure never
    /// retries on each landing. The loading mark still follows the season
    /// fetches that run for the id. One toast reports it.
    pub(in crate::app) fn handle_series_detail_refresh_failed(&mut self, series_id: &str) {
        self.series_detail_fetches_in_flight.remove(series_id);
        self.series_detail_quiet.remove(series_id);
        self.series_detail_stale.remove(series_id);
        self.refresh_series_detail_loading(series_id);
        self.flash("Refresh failed".to_string(), ToastSeverity::Error);
    }

    /// A failed stale-season refetch (design D9): the cached episodes stay, and
    /// the loading and stale marks retire so the failure never retries. The
    /// series detail's loading mark follows the season fetches still running.
    /// One toast reports it.
    pub(in crate::app) fn handle_series_season_refresh_failed(
        &mut self,
        series_id: &str,
        season_id: &str,
    ) {
        let key = (series_id.to_string(), season_id.to_string());
        self.series_season_loading.remove(&key);
        self.series_season_stale.remove(&key);
        self.refresh_series_detail_loading(series_id);
        self.flash("Refresh failed".to_string(), ToastSeverity::Error);
    }

    /// A failed quiet in-view detail load (PR 1065 review, finding 1): the
    /// cache stores nothing, so the view never holds a poisoned empty detail
    /// that no scroll or reopen could fill, and the marks retire so the load
    /// starts again on a later report or landing. No toast: an in-view load is
    /// not an action the user took, and a sustained outage would flash once per
    /// open row. The failure raises no `SeriesContentChanged` effect: the pump
    /// would restart the failed load at once, and a sustained outage would
    /// retry it without backoff; the next report or landing runs the pump.
    pub(in crate::app) fn handle_series_detail_load_failed(&mut self, series_id: &str) {
        self.series_detail_fetches_in_flight.remove(series_id);
        self.series_detail_quiet.remove(series_id);
        self.refresh_series_detail_loading(series_id);
    }

    /// A failed season episode fetch (PR 1065 review, finding 1; change
    /// `shows-hero-season-sections`, D8): the cache stores no empty episode
    /// list, whether the list was never held or was held and refreshed, so the
    /// season counts as not arrived and a later report, landing, or pick starts
    /// the load again. A held list survives its failed refresh, because the
    /// stale mark retires with this failure and the view paints what it had. No
    /// toast, and no `SeriesContentChanged` effect: the pump would restart the
    /// failed load at once, and a sustained outage would retry it without
    /// backoff.
    pub(in crate::app) fn handle_series_season_load_failed(
        &mut self,
        series_id: &str,
        season_id: &str,
    ) {
        let key = (series_id.to_string(), season_id.to_string());
        self.series_season_loading.remove(&key);
        self.series_season_stale.remove(&key);
        self.refresh_series_detail_loading(series_id);
    }

    /// Whether a fetch for `series_id` runs: its own detail fetch, or one of its
    /// seasons' episode fetches. The loading mark derives from both, so a season
    /// landing never clears it while its series' detail fetch is still in flight
    /// (unit 7 review, finding P1), and a stale detail waits for a running season
    /// fetch before its refetch starts.
    pub(in crate::app) fn series_fetch_running(&self, series_id: &str) -> bool {
        self.series_detail_fetches_in_flight.contains(series_id)
            || self
                .series_season_loading
                .iter()
                .any(|(active_series, _)| active_series == series_id)
    }

    fn refresh_series_detail_loading(&mut self, series_id: &str) {
        if self.series_fetch_running(series_id) {
            self.series_detail_loading.insert(series_id.to_owned());
        } else {
            self.series_detail_loading.remove(series_id);
        }
    }

    pub(in crate::app) fn is_home_video_view(&self, lib_idx: usize) -> bool {
        let lib = &self.libs[lib_idx];
        lib.library.collection_type == "homevideos"
    }

    pub(in crate::app) fn snap_grouped_album_cursor_to_display_order(&mut self, lib_idx: usize) {
        if !self.is_viewing_album_folders(lib_idx) {
            return;
        }
        // The grouped-by-artist album views (music.rs/list.rs) display albums
        // sorted by artist, not in the raw SortName-by-album-title order the
        // API returns them in — so the freshly-loaded default cursor (index 0
        // in raw order) can land on an arbitrary album instead of the first one
        // the user actually sees on screen. Snap it to the first album in (a
        // synchronous best-effort guess at) display order. Mirrors
        // `App::resolve_group_album_artist`'s fallback chain via
        // `initial_group_artist_sort_key`.
        if let Some(last) = self
            .libs
            .get_mut(lib_idx)
            .and_then(|lib| lib.nav_stack.last_mut())
            && !last.items.is_empty()
        {
            let mut order: Vec<usize> = (0..last.items.len()).collect();
            order.sort_by_key(|&i| {
                initial_group_artist_sort_key(&mbv_emby::music_album(&last.items[i]))
            });
            last.set_resting_cursor(order[0]);
        }
    }
}
