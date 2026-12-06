use crate::app::PlayOrigin;
use crate::app::{
    App, BrowseLevel, PendingQueueAction, ReplacementExecutor, RoutedReplacementPrep,
};
use mbv_emby_model::EmbyItem;
use mbv_ui_model::browse::{BrowseResting, ServerRows};
use mbv_ui_model::ui_util::{is_playable, natural_sort_key, sort_audio_tracks};

use crate::app::dispatch::notify::ToastSeverity;

impl App {
    /// Ctrl+P activation tail for an explicitly supplied library item (task
    /// 5.3d, Emby browser effect decoupling): folder items play the folder
    /// through the collection queue source and save the queue, non-folder
    /// items activate via `select_item`. Extracted verbatim from the legacy
    /// `handle_lib_key` Ctrl+P arm (the legacy arm resolves
    /// `current_lib_item` and calls this; the `EmbyLibraryContent` resolves its
    /// own selected item and routes it through the same tail) so the two
    /// paths share one body — the effect acts on the supplied item directly,
    /// never on a re-read App cursor.
    pub fn play_or_activate_lib_item(&mut self, lib_idx: usize, item: EmbyItem) {
        if item.is_folder {
            let ct = self.libs[lib_idx].library.collection_type.clone();
            self.play_folder(&item.id.clone(), ct, PlayOrigin::Library(lib_idx));
        } else {
            self.select_item(lib_idx, item);
        }
    }

    pub fn select_item(&mut self, lib_idx: usize, item: EmbyItem) {
        if item.is_folder {
            self.open_browse_folder(lib_idx, item);
        } else if is_playable(&item) {
            self.restore_playable_cursor(lib_idx, &item);
            let Some(fresh) = self.fetch_fresh_item(item) else {
                return;
            };
            if self.play_autoloaded_siblings(lib_idx, &fresh) {
                return;
            }
            self.play_item(fresh, PlayOrigin::Library(lib_idx));
        }
    }

    fn open_browse_folder(&mut self, lib_idx: usize, item: EmbyItem) {
        let lib = &mut self.libs[lib_idx];
        lib.nav_stack.push(BrowseLevel {
            rows: ServerRows::new(0),
            parent_id: item.id.clone(),
            title: item.name.clone(),
            items: vec![],
            resting: BrowseResting::new(0, 0),
            item_types: None,
            unplayed_only: false,
            sort_by: "SortName".into(),
            sort_order: "Ascending".into(),
            loading: true,

            all_items: None,
            letter_filter: None,
            tv_content_mode: None,
            music_grouping: None,
        });
        self.save_default_library_position(lib_idx);
        self.spawn_browse(
            lib_idx,
            item.id,
            item.name,
            None,
            false,
            "SortName".into(),
            "Ascending".into(),
        );
    }

    fn restore_playable_cursor(&mut self, lib_idx: usize, item: &EmbyItem) {
        if self.is_feed_home_video_group_view(lib_idx) {
            let pos = self
                .feed_home_video_selected_items(lib_idx)
                .iter()
                .position(|i| i.id == item.id);
            if let Some(pos) = pos
                && let Some(state) = self.libs[lib_idx].feed_home_video.as_mut()
            {
                state.video_cursor = pos;
            }
        } else if let Some(lvl) = self.libs[lib_idx].nav_stack.last_mut()
            && let Some(pos) = lvl.items.iter().position(|i| i.id == item.id)
        {
            lvl.set_resting_cursor(pos);
        }
    }

    fn fetch_fresh_item(&mut self, item: EmbyItem) -> Option<EmbyItem> {
        let Some(client) = self.emby_client() else {
            self.flash("Emby is unavailable".into(), ToastSeverity::Warning);
            return None;
        };
        let c = client.lock().unwrap();
        Some(
            c.get_items_by_ids(std::slice::from_ref(&item.id))
                .ok()
                .and_then(|mut v| {
                    if v.is_empty() {
                        None
                    } else {
                        Some(v.remove(0))
                    }
                })
                .unwrap_or(item),
        )
    }

    /// Play one TV episode under the autoload policy. With autoload on, the
    /// episode's season fills the queue from that episode — the same
    /// folder-sibling rule `select_item` applies to a played browse row; with
    /// it off, only the episode plays. The season comes from the shell's
    /// cached series detail (the source the TV Workspace renders from), and
    /// from the episode's own containing item otherwise: a flat Latest or
    /// Upcoming row is outside every cached season, its payload still names
    /// the season it belongs to.
    pub fn play_tv_episode(&mut self, episode: EmbyItem) {
        let season_id = self.season_id_for_episode(&episode);
        if let Some(season_id) = season_id
            && self.play_autoloaded_children(
                &season_id,
                &episode,
                mbv_queue::QueueSource::Series,
                PlayOrigin::NavContext,
            )
        {
            return;
        }
        self.play_item(episode, PlayOrigin::NavContext);
    }

    /// The season that holds `episode`, resolved from the cached series
    /// detail. Season IDs are unique across one series, so the first season
    /// whose cached episodes hold the item is the only candidate. A row from a
    /// flat Latest or Upcoming list has no cached series detail behind it, so
    /// the episode's own containing item (the season) is the fallback.
    fn season_id_for_episode(&self, episode: &EmbyItem) -> Option<String> {
        let cached = self
            .series_detail_cache
            .get(&episode.series_id)
            .and_then(|detail| {
                detail
                    .episodes
                    .iter()
                    .find(|(_, episodes)| episodes.iter().any(|cached| cached.id == episode.id))
                    .map(|(season_id, _)| season_id.clone())
            });
        cached.or_else(|| (!episode.parent_id.is_empty()).then(|| episode.parent_id.clone()))
    }

    fn play_autoloaded_siblings(&mut self, lib_idx: usize, fresh: &EmbyItem) -> bool {
        let browse_parent = if self.is_feed_home_video_group_view(lib_idx) {
            self.feed_home_video_selected_parent_id(lib_idx)
        } else {
            self.libs[lib_idx]
                .nav_stack
                .last()
                .map(|l| l.parent_id.clone())
        };
        let queue_source = self.playback_queue().source().clone();
        if let Some(parent_id) = browse_parent.as_deref()
            && self.play_autoloaded_children(
                parent_id,
                fresh,
                queue_source.clone(),
                PlayOrigin::Library(lib_idx),
            )
        {
            return true;
        }
        // The browse level (a library root, a Latest list) does not hold a
        // flat row; the folder the row names as its containing item does.
        if browse_parent.as_deref() == Some(fresh.parent_id.as_str()) {
            return false;
        }
        self.play_autoloaded_containing_folder(fresh, queue_source, PlayOrigin::Library(lib_idx))
    }

    /// Queue the direct playable children of the folder `fresh` names as its
    /// containing item (`fresh.parent_id`), starting at `fresh`, under the
    /// autoload policy. This is the flat-row resolution: a Home latest row, a
    /// Shows New row, or another Latest list's row names the season or folder
    /// it sits in, so the policy fills the queue with that container instead
    /// of dropping the setting. Returns false — leaving playback to the
    /// caller — when the item names no containing item, the policy is off, the
    /// fetch fails, or `fresh` is not in the resolved list.
    pub(in crate::app) fn play_autoloaded_containing_folder(
        &mut self,
        fresh: &EmbyItem,
        queue_source: mbv_queue::QueueSource,
        origin_lib: PlayOrigin,
    ) -> bool {
        if fresh.parent_id.is_empty() {
            return false;
        }
        self.play_autoloaded_children(&fresh.parent_id, fresh, queue_source, origin_lib)
    }

    /// The queue source a flat video activation claims: an episode's queue is
    /// its series; any other video is a one-container queue.
    #[must_use]
    pub(in crate::app) fn flat_activation_queue_source(fresh: &EmbyItem) -> mbv_queue::QueueSource {
        if fresh.series_id.is_empty() {
            mbv_queue::QueueSource::Unknown
        } else {
            mbv_queue::QueueSource::Series
        }
    }

    /// Queue the playable direct children of `parent_id`, starting at `fresh`,
    /// when the autoload policy is on and `fresh` is one of them. Returns false
    /// — leaving playback to the caller — when the policy is off, the fetch
    /// fails, or `fresh` is not in the resolved list.
    fn play_autoloaded_children(
        &mut self,
        parent_id: &str,
        fresh: &EmbyItem,
        queue_source: mbv_queue::QueueSource,
        origin_lib: PlayOrigin,
    ) -> bool {
        if !self.config.lock().unwrap().autoload {
            return false;
        }
        let Some(client) = self.emby_client() else {
            self.flash("Emby is unavailable".into(), ToastSeverity::Warning);
            return false;
        };
        let client = client.lock().unwrap();
        let Ok(mut siblings) = client.get_direct_playable(parent_id) else {
            return false;
        };
        siblings.retain(|i| !i.is_folder);
        siblings.sort_by_key(|a| natural_sort_key(a.sort_key()));
        let Some(start_idx) = siblings.iter().position(|i| i.id == fresh.id) else {
            return false;
        };
        drop(client);
        // Row 5.3 (design D6): `play_items_routed` replaces the queue on the
        // Player owner; no Client-side queue write.
        self.play_items_routed(siblings, start_idx, queue_source, origin_lib);
        true
    }

    /// Candidate track sources for one album Workspace row, in resolution
    /// order (design D7, tasks 6.1–6.3). Ordinary album browsing fills
    /// `album_tracks_cache`; an artist root's Workspace rows come from the
    /// shell-owned `artist_detail_cache`, which the `ArtistIds` query populates
    /// without ever touching the album cache. `play_album_track` takes the
    /// first candidate holding the activated row's stable track ID, so a
    /// failed or truncated per-album page never hides the artist group the row
    /// actually came from. No cursor, no re-fetch, no component involvement.
    fn workspace_album_track_candidates(&self, album_id: &str) -> Vec<Vec<EmbyItem>> {
        let mut candidates = Vec::new();
        if let Some(tracks) = self.album_tracks_cache.get(album_id) {
            candidates.push(tracks.clone());
        }
        candidates.extend(
            self.artist_detail_cache
                .values()
                .filter(|entry| !entry.failed)
                .filter_map(|entry| {
                    let tracks: Vec<EmbyItem> = entry
                        .tracks
                        .iter()
                        .filter(|track| {
                            mbv_ui_model::music_artist_detail::track_matches_album(track, album_id)
                        })
                        .cloned()
                        .collect();
                    (!tracks.is_empty()).then_some(tracks)
                }),
        );
        candidates
    }

    /// The one Grouped Music tree-track activation entry point (design D6),
    /// shared by the tree's Enter chord and its track double-click. Returns
    /// false when no cached candidate holds the track: resolution failure
    /// flashes the existing library error and leaves queue and playback
    /// unchanged.
    pub fn play_grouped_track(&mut self, album_target: &str, track_id: &str) -> bool {
        let Some(action) = self.grouped_track_play_action(album_target, track_id) else {
            self.flash(
                "Library error: track is no longer available".into(),
                ToastSeverity::Error,
            );
            return false;
        };
        // The pending action is the only executable payload, so the queue
        // gate ahead of the executor cannot drift into a second playback
        // path: an empty target queue executes immediately, a populated one
        // asks before replacement and runs the stored action on confirmation.
        self.request_queue_replacement(action, ReplacementExecutor::Pending);
        true
    }

    /// Resolves one Grouped Music tree track from the settled album caches.
    /// The tree supplies only its stable album occurrence target and track ID;
    /// this shell-side resolver chooses the cached ordered queue according to
    /// the current autoload policy and returns the complete pending action.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn grouped_track_play_action(
        &self,
        album_target: &str,
        track_id: &str,
    ) -> Option<PendingQueueAction> {
        let album_id = album_target.split('\0').next().unwrap_or(album_target);
        let (mut tracks, start_idx) = self.resolve_playable_album_tracks(album_id, track_id)?;
        let autoload = self.config.lock().unwrap().autoload;
        if autoload {
            Some(PendingQueueAction::PlayItems {
                items: tracks,
                start_idx,
                source: mbv_queue::QueueSource::Album,
            })
        } else {
            Some(PendingQueueAction::PlayItems {
                items: vec![tracks.remove(start_idx)],
                start_idx: 0,
                source: mbv_queue::QueueSource::Album,
            })
        }
    }

    fn replace_and_route_album_queue(
        &mut self,
        tracks: Vec<EmbyItem>,
        start_idx: usize,
        origin_lib: PlayOrigin,
    ) -> bool {
        if self.emby_snapshot().is_none() {
            self.flash("Emby is unavailable".into(), ToastSeverity::Warning);
            return false;
        }
        // The queue replacement is deferred behind the populated-queue gate;
        // its per-site prep (Album source, rebuild, conditional save) runs in
        // `run_routed_replacement` once the user confirms.
        let action = PendingQueueAction::PlayItems {
            items: tracks,
            start_idx,
            source: mbv_queue::QueueSource::Album,
        };
        self.request_queue_replacement(
            action,
            ReplacementExecutor::Routed(RoutedReplacementPrep::Album, origin_lib),
        );
        true
    }

    pub fn play_album_track(&mut self, album_id: &str, track: &EmbyItem) -> bool {
        let Some((tracks, start_idx)) = self.resolve_playable_album_tracks(album_id, &track.id)
        else {
            return false;
        };
        self.replace_and_route_album_queue(tracks, start_idx, PlayOrigin::NavContext)
    }

    /// The shared track-resolution sequence behind both `grouped_track_play_action`
    /// and `play_album_track`: find the cached candidate list containing
    /// `track_id`, keep only playable tracks, sort them, and locate `track_id`'s
    /// resulting position.
    pub fn resolve_playable_album_tracks(
        &self,
        album_id: &str,
        track_id: &str,
    ) -> Option<(Vec<EmbyItem>, usize)> {
        let mut tracks: Vec<EmbyItem> = self
            .workspace_album_track_candidates(album_id)
            .into_iter()
            .find(|tracks| tracks.iter().any(|track| track.id == track_id))?
            .into_iter()
            .filter(is_playable)
            .collect();
        sort_audio_tracks(&mut tracks);
        let start_idx = tracks.iter().position(|track| track.id == track_id)?;
        Some((tracks, start_idx))
    }

    /// Play the complete artist Workspace sequence from its selected track.
    /// The caller has resolved this ordered sequence from the shell-owned
    /// artist-detail projection; this method deliberately reuses the existing
    /// Album queue source and routed playback executor.
    pub fn play_artist_tracks(&mut self, tracks: Vec<EmbyItem>, start_idx: usize) -> bool {
        self.play_artist_tracks_routed(tracks, start_idx, PlayOrigin::NavContext)
    }

    /// [`App::play_artist_tracks`] for an aggregate destination
    /// (`aggregate-libraries` design D7): `lib_idx` is the member library the
    /// sequence's first track's album belongs to, so the album fan-out takes
    /// that member's route, never the destination lead's.
    pub fn play_artist_tracks_in_library(
        &mut self,
        lib_idx: usize,
        tracks: Vec<EmbyItem>,
        start_idx: usize,
    ) -> bool {
        self.play_artist_tracks_routed(tracks, start_idx, PlayOrigin::Library(lib_idx))
    }

    pub(in crate::app) fn play_artist_tracks_routed(
        &mut self,
        tracks: Vec<EmbyItem>,
        start_idx: usize,
        origin_lib: PlayOrigin,
    ) -> bool {
        if tracks.is_empty() || start_idx >= tracks.len() {
            return false;
        }
        self.replace_and_route_album_queue(tracks, start_idx, origin_lib)
    }

    pub fn go_back(&mut self, lib_idx: usize) {
        // Defensive bounds check; see `move_lib_cursor_rows` in
        // `lib_cursor_actions.rs` for the stale index contract. Never
        // substitute library zero on a miss.
        if lib_idx >= self.libs.len() {
            return;
        }
        // Guard: don't pop when already at the root of a synthetic "group" view
        // (music groups: nav_stack[0]=groups, nav_stack[1]=albums; feed home
        // videos: nav_stack[0]=folders, nav_stack[1]=grouped videos) -- there is
        // no list above to go back to. Search-clearing still falls through
        // because this guard only fires when search is None.
        if self.libs[lib_idx].nav_stack.len() == 2
            && (self.is_music_group_view(lib_idx) || self.is_feed_home_video_group_view(lib_idx))
        {
            return;
        }

        // Primary pop -- scoped so the mutable borrow of libs[lib_idx] ends here.
        let did_pop = {
            let lib = &mut self.libs[lib_idx];
            if lib.nav_stack.len() > 1 {
                let child_folder_id = lib.nav_stack.last().map(|l| l.parent_id.clone());
                lib.nav_stack.pop();
                if let Some(folder_id) = child_folder_id
                    && let Some(parent) = lib.nav_stack.last_mut()
                {
                    let _ = parent
                        .items
                        .iter()
                        .position(|i| i.id == folder_id)
                        .map(|idx| parent.set_resting_cursor(idx));
                }
                true
            } else {
                false
            }
        };

        if did_pop {
            self.save_default_library_position(lib_idx);

            // Skip past the auto-pushed Season level so a single Escape
            // takes the user back to the series list.
            let exposed_seasons = self.libs[lib_idx]
                .nav_stack
                .last()
                .is_some_and(|l| l.items.first().is_some_and(|i| i.item_type == "Season"));
            if exposed_seasons && self.libs[lib_idx].nav_stack.len() > 1 {
                let child_id2 = self.libs[lib_idx]
                    .nav_stack
                    .last()
                    .map(|l| l.parent_id.clone());
                self.libs[lib_idx].nav_stack.pop();
                if let Some(fid) = child_id2
                    && let Some(parent) = self.libs[lib_idx].nav_stack.last_mut()
                {
                    let _ = parent
                        .items
                        .iter()
                        .position(|i| i.id == fid)
                        .map(|idx| parent.set_resting_cursor(idx));
                }
            }
        }
        self.save_default_library_position(lib_idx);
    }
}
