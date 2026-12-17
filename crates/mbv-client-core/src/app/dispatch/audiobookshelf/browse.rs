use crate::app::App;
use crate::app::AudiobookshelfEvent;
use crate::app::dispatch::notify::ToastSeverity;
use mbv_emby_model::{TICKS_PER_SECOND_F64, saturating_i64_from_f64};
use mbv_queue::{
    AudiobookshelfEpisodeCatalog, AudiobookshelfItem, AudiobookshelfQueueItem, QueueItem,
    ServiceKind,
};
#[cfg(test)]
use mbv_ui_model::audiobookshelf_browse::AudiobookshelfEpisodeFilter;
use mbv_ui_model::audiobookshelf_browse::PodcastDetailScope;
use mbv_ui_model::audiobookshelf_browse::books::audiobookshelf_book_queue_item_for_id;
use mbv_ui_model::context_menu::AudiobookshelfMenuTarget;

mod books;

/// The number of per-show episode fetches the podcast fan-out keeps in
/// flight at once (design D5: bounded in-flight requests; a library with
/// many shows fills in progressively).
pub(in crate::app) const MAX_PODCAST_DETAILS_IN_FLIGHT: usize = 4;

/// The shows the committed detail scope requires a per-show episode fetch for
/// (design D2 of `podcasts-grouped-tree-view`): none while every tree group is
/// closed, one show while that show's group is open, and every listed show
/// while the `Incoming` group is open — a show the catalog reports as empty
/// (`num_episodes == Some(0)`) has nothing to fetch. One resolution serves the
/// fan-out, the tab-activation refresh, and F5, so the closed-tree rule holds
/// on every path.
pub(in crate::app) fn podcast_scope_required_shows(
    state: &mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseState,
) -> Vec<String> {
    match &state.detail_scope {
        PodcastDetailScope::None => Vec::new(),
        PodcastDetailScope::Show(id) => vec![id.clone()],
        PodcastDetailScope::AllShows => state
            .shows
            .iter()
            .filter(|show| show.num_episodes != Some(0))
            .map(|show| show.library_item_id.clone())
            .collect(),
    }
}

impl App {
    /// Resolve the browse kind for Audiobookshelf library `index` from its
    /// `media_type`, once. This is the single resolution point the
    /// service-browse-dispatch spec requires: downstream renderers, input
    /// handlers, refresh, and position restore for this destination branch on
    /// the returned kind instead of re-reading `media_type` per action.
    ///
    /// `None` when the index is stale (library removed/replaced); the caller
    /// must stop the triggering operation, matching `normalize_stale_*`.
    pub fn audiobookshelf_kind_at(
        &self,
        index: usize,
    ) -> Option<mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseKind> {
        self.audiobookshelf_libraries.get(index).map(|library| {
            mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseKind::from_media_type(
                &library.media_type,
            )
        })
    }

    /// Fetches one podcast show's downloaded episodes (design D2: the
    /// per-show expanded-item fetch). The in-flight mark is inserted only
    /// after the Service setup and key resolve: an early return on missing
    /// setup must not leak the mark and blocklist the show for the session
    /// (reorganize-podcast-pill-navigation 3.3 carried obligation).
    pub(in crate::app) fn start_audiobookshelf_detail(&mut self, library_item_id: String) {
        self.start_audiobookshelf_detail_inner(library_item_id, false);
    }

    /// The one-shot destination Latest shelf fetch for `library_id` (design
    /// D12, row 10.1, spec `destination-latest-modes`, "Destination Latest
    /// lists load lazily"): the fetch runs once per session while that
    /// library's Latest pill is selected — from the TUI's projection pass and
    /// from the GUI's frame path — so both Clients' App data hold the same
    /// shelf. The request set is the single-flight guard, so a repeated pass
    /// loads nothing and returns `false`; `true` means this call started the
    /// fetch.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn ensure_audiobookshelf_latest_shelf(&mut self, library_id: &str) -> bool {
        if !self
            .audiobookshelf_shelf_requested
            .insert(library_id.to_string())
        {
            return false;
        }
        crate::app::dispatch::session::service_startup::start_audiobookshelf_shelves(
            self.config.lock().unwrap().clone(),
            self.audiobookshelf_runtime.generation(),
            library_id.to_string(),
            self.channels.lib_tx.clone(),
        );
        true
    }

    /// `force` (design D2 refresh) issues a fresh request even when the show
    /// already has a cached entry or an in-flight fetch: the old episodes stay
    /// published until the fresh result replaces them, and the new serial
    /// supersedes the previous in-flight mark.
    fn start_audiobookshelf_detail_inner(&mut self, library_item_id: String, force: bool) {
        let Some(index) = self.tab.library_index(ServiceKind::Audiobookshelf) else {
            return;
        };
        let config_snapshot = self.config.lock().unwrap().clone();
        let Some((setup, key)) =
            crate::app::dispatch::session::service_startup::audiobookshelf_setup_and_key(
                &config_snapshot,
            )
        else {
            return;
        };
        let Some(state) = self.audiobookshelf_browse.get_mut(index) else {
            return;
        };
        // A show whose fetch failed is not re-requested on the ordinary lazy
        // path: the failure mark keeps a repaint from re-issuing it forever. A
        // reopen or a refresh clears the mark (or forces the request) and
        // retries.
        if !force
            && (state.detail_cache.contains_key(&library_item_id)
                || state.detail_loading_ids.contains_key(&library_item_id)
                || state.detail_failed_ids.contains(&library_item_id))
        {
            return;
        }
        state.next_detail_request += 1;
        let request = state.next_detail_request;
        state
            .detail_loading_ids
            .insert(library_item_id.clone(), request);
        let generation = self.audiobookshelf_runtime.generation();
        let tx = self.channels.lib_tx.clone();
        std::thread::spawn(move || {
            let result = mbv_audiobookshelf::AudiobookshelfClient::new(&setup.server_url).and_then(
                |client| {
                    client.podcast_detail_bounded(
                        &key,
                        &library_item_id,
                        mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND,
                    )
                },
            );
            let _ = tx.send(crate::app::state::events::LibEvent::Audiobookshelf(
                AudiobookshelfEvent::DetailFetched {
                    generation,
                    request,
                    library_item_id,
                    result,
                },
            ));
        });
    }

    /// Fetches the selected book's chapters/audio-files detail keyed by
    /// `library_item_id`.
    pub fn start_audiobookshelf_book_detail(&mut self, library_item_id: String) {
        self.start_audiobookshelf_book_detail_inner(library_item_id, false);
    }

    /// `force` (design D2 refresh) re-requests even a cached or in-flight
    /// book: the old detail stays published until the fresh result replaces
    /// it, and the new serial supersedes the previous in-flight mark.
    fn start_audiobookshelf_book_detail_inner(&mut self, library_item_id: String, force: bool) {
        let Some(index) = self.tab.library_index(ServiceKind::Audiobookshelf) else {
            return;
        };
        let Some(state) = self.audiobookshelf_book_browse.get_mut(index) else {
            return;
        };
        if !force
            && (state.detail_cache.contains_key(&library_item_id)
                || state.detail_loading_ids.contains_key(&library_item_id))
        {
            state.detail_loading = state
                .selected_id
                .as_ref()
                .is_some_and(|id| state.detail_loading_ids.contains_key(id));
            return;
        }
        state.next_detail_request += 1;
        let request = state.next_detail_request;
        state
            .detail_loading_ids
            .insert(library_item_id.clone(), request);
        state.detail_loading = true;
        let config_snapshot = self.config.lock().unwrap().clone();
        let Some((setup, key)) =
            crate::app::dispatch::session::service_startup::audiobookshelf_setup_and_key(
                &config_snapshot,
            )
        else {
            return;
        };
        let generation = self.audiobookshelf_runtime.generation();
        let tx = self.channels.lib_tx.clone();
        std::thread::spawn(move || {
            let result = mbv_audiobookshelf::AudiobookshelfClient::new(&setup.server_url).and_then(
                |client| {
                    client.book_detail_bounded(
                        &key,
                        &library_item_id,
                        mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND,
                    )
                },
            );
            let _ = tx.send(crate::app::state::events::LibEvent::Audiobookshelf(
                AudiobookshelfEvent::BookDetailLoaded {
                    generation,
                    request,
                    library_item_id,
                    result,
                },
            ));
        });
    }

    /// The lazy episode fan-out (design D5, task 3.3; design D2 of
    /// `podcasts-grouped-tree-view`): the committed detail scope decides the
    /// required shows — a closed tree needs none, a show group needs that
    /// show, and the `Incoming` group needs every listed non-empty show.
    /// Shows already cached, in flight, or failed are skipped, so each show is
    /// fetched at most once per session and re-arming after an arrival is
    /// idempotent; the in-flight cap bounds the batch. Only the active tab's
    /// library fans out: an inactive tab has no viewed group to load for.
    pub fn start_audiobookshelf_podcast_fan_out(&mut self, index: usize) {
        if self.tab.library_index(ServiceKind::Audiobookshelf) != Some(index) {
            return;
        }
        let Some(state) = self.audiobookshelf_browse.get(index) else {
            return;
        };
        let required = podcast_scope_required_shows(state);
        for id in required {
            let in_flight = self.audiobookshelf_browse[index].detail_loading_ids.len();
            if in_flight >= MAX_PODCAST_DETAILS_IN_FLIGHT {
                break;
            }
            // A refresh (design D2) forces a fresh request for each required
            // show even though its old episodes stay published; the ordinary
            // lazy path skips cached and in-flight shows.
            if self.audiobookshelf_browse[index].needs_detail_refresh(&id) {
                self.audiobookshelf_browse[index].retire_detail_refresh(&id);
                self.start_audiobookshelf_detail_inner(id, true);
            } else {
                self.start_audiobookshelf_detail(id);
            }
        }
    }

    /// A state-pill scope commit or a state-scoped list interaction (design
    /// D5): the required shows are every listed show; arm the bounded
    /// fan-out.
    pub fn commit_audiobookshelf_podcast_state_scope(&mut self) {
        let Some(index) = self.tab.library_index(ServiceKind::Audiobookshelf) else {
            return;
        };
        if let Some(state) = self.audiobookshelf_browse.get_mut(index) {
            state.detail_scope = PodcastDetailScope::AllShows;
        }
        self.start_audiobookshelf_podcast_fan_out(index);
    }

    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn audiobookshelf_refresh(&mut self, podcast_latest_selected: bool) {
        let Some(index) = self.tab.library_index(ServiceKind::Audiobookshelf) else {
            return;
        };
        // Coalesce a duplicate F5 while a replacement batch is already
        // collecting (design D2): the pending batch already refreshes this
        // destination.
        if self
            .audiobookshelf_browse
            .get(index)
            .is_some_and(|state| state.replacement.is_some())
        {
            return;
        }
        let (library_id, generation, request) = {
            let Some(state) = self.audiobookshelf_browse.get_mut(index) else {
                return;
            };
            state.error = None;
            let request = state.begin_catalog_replacement();
            // The committed scope bounds the episode refetch (design D2/D5):
            // a closed tree re-requests nothing, a show group refetches that
            // show, and the `Incoming` group the non-empty listed shows. Their
            // old episodes stay published until each fresh result lands.
            let required = podcast_scope_required_shows(state);
            state.begin_detail_refresh(required);
            (
                state.library.id.clone(),
                self.audiobookshelf_runtime.generation(),
                request,
            )
        };
        // Request the staged replacement from page 0; the published catalog
        // keeps serving the UI until the completed replacement commits.
        crate::app::dispatch::session::service_startup::start_audiobookshelf_shows(
            self.config.lock().unwrap().clone(),
            generation,
            request,
            library_id.clone(),
            0,
            self.channels.lib_tx.clone(),
        );
        // Destination Latest is lazy (spec `destination-latest-modes`,
        // "Destination Latest lists load lazily"): the full Latest shelf is
        // fetched only while the podcast Latest pill is selected.
        if podcast_latest_selected {
            crate::app::dispatch::session::service_startup::start_audiobookshelf_shelves(
                self.config.lock().unwrap().clone(),
                generation,
                library_id,
                self.channels.lib_tx.clone(),
            );
        }
        // The bounded fan-out consumes the armed refresh marks, re-requesting
        // the required shows while their old episodes stay published.
        self.start_audiobookshelf_podcast_fan_out(index);
    }

    pub(crate) fn select_audiobookshelf_show(&mut self, cursor: usize) {
        let Some(index) = self.tab.library_index(ServiceKind::Audiobookshelf) else {
            return;
        };
        let selected_id = {
            let Some(state) = self.audiobookshelf_browse.get_mut(index) else {
                return;
            };
            if state.shows.is_empty() {
                return;
            }
            state.select(cursor.min(state.shows.len() - 1));
            state.selected_id.clone()
        };
        if let Some(id) = selected_id {
            self.start_audiobookshelf_detail(id);
        }
    }

    pub fn select_audiobookshelf_show_target(&mut self, target: &str) {
        let Some(index) = self.tab.library_index(ServiceKind::Audiobookshelf) else {
            return;
        };
        let Some(cursor) = self.audiobookshelf_browse.get(index).and_then(|state| {
            state
                .shows
                .iter()
                .position(|show| show.library_item_id == target)
        }) else {
            return;
        };
        // The resolved show pill scopes the fan-out (design D5): only that
        // show's episodes are required while it is active.
        if let Some(state) = self.audiobookshelf_browse.get_mut(index) {
            state.detail_scope = PodcastDetailScope::Show(target.to_string());
        }
        self.select_audiobookshelf_show(cursor);
    }

    /// Resolve the downloaded episode at `episode_index` at the Audiobookshelf
    /// playback boundary. Queue submission remains the responsibility of the
    /// later action stage; browse state never sees credentials or playback
    /// state. Read-only resolver seam for the pre-U5 App-level tests; the
    /// shell play/enqueue path threads the component-resolved episode index
    /// and filter directly (task 5.3d.11 U5). The episode filter is
    /// component-owned (split-browse-state-interaction-fields task 3.2), so
    /// this seam resolves against the unfiltered (`All`) view.
    #[cfg(test)]
    pub(in crate::app) fn activate_audiobookshelf_episode(
        &mut self,
        audiobookshelf_library_index: usize,
        episode_index: usize,
    ) -> Option<QueueItem> {
        self.selected_audiobookshelf_queue_item(
            audiobookshelf_library_index,
            episode_index,
            AudiobookshelfEpisodeFilter::All,
        )
    }

    /// Resolve the episode at `episode_index` for enqueue without mutating any
    /// queue or opening a playback lifecycle (see `activate_audiobookshelf_episode`).
    #[cfg(test)]
    pub(in crate::app) fn enqueue_audiobookshelf_episode(
        &mut self,
        audiobookshelf_library_index: usize,
        episode_index: usize,
    ) -> Option<QueueItem> {
        self.selected_audiobookshelf_queue_item(
            audiobookshelf_library_index,
            episode_index,
            AudiobookshelfEpisodeFilter::All,
        )
    }

    /// Ordinary play for the downloaded episode at `episode_index`. The shell
    /// resolves the target from the mounted component's selection (task
    /// 5.3d.11 U5); the App only supplies the provider-native snapshot, while
    /// canonical queue ownership and the eligible Player boundary remain here
    /// with the other ordinary actions.
    pub fn play_selected_audiobookshelf_episode_target(
        &mut self,
        index: usize,
        target: &mbv_ui_msg::PodcastEpisodeTarget,
    ) {
        let Some(item) = self.selected_audiobookshelf_queue_item_target(index, target) else {
            return;
        };
        if !self.player.can_admit_audiobookshelf() {
            self.flash(
                "Audiobookshelf playback owner is unavailable".into(),
                ToastSeverity::Error,
            );
            return;
        }
        self.submit_queue_item(item, true, None);
    }

    /// Ordinary play for the downloaded episode at `episode_index`. The shell
    /// resolves the target from the mounted component's selection (task
    #[cfg(test)]
    fn selected_audiobookshelf_queue_item(
        &self,
        audiobookshelf_library_index: usize,
        episode_index: usize,
        filter: AudiobookshelfEpisodeFilter,
    ) -> Option<QueueItem> {
        let state = self
            .audiobookshelf_browse
            .get(audiobookshelf_library_index)?;
        let episode = state
            .visible_episodes(filter)
            .get(episode_index)?
            .to_owned();
        self.selected_audiobookshelf_queue_item_target(
            audiobookshelf_library_index,
            &mbv_ui_msg::PodcastEpisodeTarget::new(
                episode.library_item_id.clone(),
                episode.episode_id.clone(),
            ),
        )
    }

    /// Map context-menu targets to queue items for the current
    /// Audiobookshelf tab (standard-media-context-menus design D4): episodes
    /// resolve through `selected_audiobookshelf_queue_item_target`, books
    /// through the id-taking book resolver. A target that no longer resolves
    /// is skipped.
    pub(in crate::app) fn audiobookshelf_menu_targets_queue_items(
        &self,
        targets: &[AudiobookshelfMenuTarget],
    ) -> Vec<QueueItem> {
        targets
            .iter()
            .filter_map(|target| self.audiobookshelf_menu_target_queue_item(target))
            .collect()
    }

    /// One menu target's queue item (standard-media-context-menus design D4):
    /// the active Audiobookshelf library first, because its cache is the one
    /// the destination menu painted, then every other library. The fallback is
    /// what resolves a Home `Recently added` row: the tab is Home there, so a
    /// tab-gated lookup found nothing and every Play, Shuffle, and Enqueue
    /// entry on that row did nothing.
    fn audiobookshelf_menu_target_queue_item(
        &self,
        target: &AudiobookshelfMenuTarget,
    ) -> Option<QueueItem> {
        let active = self.tab.library_index(ServiceKind::Audiobookshelf);
        active
            .into_iter()
            .chain((0..self.audiobookshelf_libraries.len()).filter(|index| Some(*index) != active))
            .find_map(|index| match target {
                AudiobookshelfMenuTarget::Episode {
                    library_item_id,
                    episode_id,
                } => self.selected_audiobookshelf_queue_item_target(
                    index,
                    &mbv_ui_msg::PodcastEpisodeTarget::new(
                        library_item_id.clone(),
                        episode_id.clone(),
                    ),
                ),
                AudiobookshelfMenuTarget::Book { library_item_id } => {
                    let state = self.audiobookshelf_book_browse.get(index)?;
                    audiobookshelf_book_queue_item_for_id(state, library_item_id)
                }
            })
    }

    pub fn selected_audiobookshelf_queue_item_target(
        &self,
        audiobookshelf_library_index: usize,
        target: &mbv_ui_msg::PodcastEpisodeTarget,
    ) -> Option<QueueItem> {
        if target.library_item_id().trim().is_empty() || target.episode_id().trim().is_empty() {
            return None;
        }
        let library_id = &self
            .audiobookshelf_libraries
            .get(audiobookshelf_library_index)?
            .id;
        let state = self
            .audiobookshelf_browse
            .get(audiobookshelf_library_index)?;
        let resume = state.episode_resume(target.library_item_id(), target.episode_id());
        if let Some(catalog) = self
            .audiobookshelf_shelf_cache
            .get(library_id)
            .and_then(|items| {
                items.iter().find(|catalog| {
                    catalog.library_item_id == target.library_item_id()
                        && catalog.episode_id == target.episode_id()
                })
            })
            .cloned()
        {
            return Some(QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(
                AudiobookshelfQueueItem::from_catalog(catalog, resume),
            )));
        }
        // The episode is resolved by its own `(library_item_id, episode_id)`
        // identity from the per-show cache, never from the tab's current
        // selection: selection is pill/episode identity now, and the queue
        // item's parent-show metadata follows the episode (design D6).
        let episode = state.episode_by_identity(target.library_item_id(), target.episode_id())?;
        if episode.library_item_id.trim().is_empty() || episode.episode_id.trim().is_empty() {
            return None;
        }
        let show = state
            .shows
            .iter()
            .find(|show| show.library_item_id == episode.library_item_id);
        let catalog = AudiobookshelfEpisodeCatalog {
            library_item_id: episode.library_item_id.clone(),
            episode_id: episode.episode_id.clone(),
            title: episode.title.clone(),
            show_title: show.map(|show| show.title.clone()),
            author: show.and_then(|show| show.author.clone()),
            description: None,
            duration_ticks: episode.duration_seconds.and_then(seconds_to_ticks_u64),
            pub_date_secs: episode.published_at,
            cover_path: show.and_then(|show| show.cover_path.clone()),
        };

        Some(QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(
            AudiobookshelfQueueItem::from_catalog(catalog, resume),
        )))
    }
}

#[must_use]
pub(crate) fn seconds_to_ticks(seconds: f64) -> i64 {
    seconds_to_ticks_u64(seconds)
        .and_then(|ticks| i64::try_from(ticks).ok())
        .unwrap_or(0)
}
#[must_use]
pub fn seconds_to_ticks_u64(seconds: f64) -> Option<u64> {
    (seconds.is_finite() && seconds >= 0.0).then(|| {
        let ticks = saturating_i64_from_f64((seconds * TICKS_PER_SECOND_F64).round());
        u64::try_from(ticks).unwrap_or(0)
    })
}
