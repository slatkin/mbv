use super::{
    ActiveItemLifecycle, EmbyItem, ExecSlot, ExecutionSequence, Mpv, PlaybackEnd, PlaybackOrigin,
    PlaybackRun, PlayerEvent, ProgressGuard, QueueItem, QueueSlotId, StopOutcome, StopReport,
    mpv_load_opts, mpv_title_opt, mpv_url_for_queue_item, queue_load_indices, queue_load_location,
    reassert_queue_layout, send_ep_info, spawn_progress_reporter, start_queue_playback,
};
use crate::resume::{EMBY_RESUME_RETRY_DELAYS, ResumeSeam, ResumeSource, resume_source};
use crate::run::StopAction;

impl PlaybackRun {
    pub(super) fn cmd_load_new(
        &mut self,
        url: &str,
        start_pos: f64,
        item: &EmbyItem,
        mpv: &Mpv,
        progress: &mut ProgressGuard,
    ) {
        self.cancel_pending_quit();
        // A new file is a new submission into the reused child; it receives no
        // new run identity, so its end must be able to report again even when
        // the previous run identity already ended.
        self.run_lifecycle.submission_accepted();
        self.origin = PlaybackOrigin::Standalone;
        self.close_prepared_source(PlaybackEnd::Interrupted);
        // Loading a new item should always start playing it, even if mpv
        // was left paused on the previous item (reused-window fast path).
        let _ = mpv.set_property("pause", false);

        // Stop progress reporter during transition to prevent stale reports.
        progress.stop_and_join(Self::progress_join_budget());

        // ponytail: run-side slot-id minting. PlayerCommand::LoadNew has had no
        // in-process constructor since task 1.5 dropped its wire command; the
        // variant and this dead path go together in task 5.1.
        let slot_id = QueueSlotId::from_raw(1);
        self.queue = ExecutionSequence::from_slot_items(
            vec![(slot_id, QueueItem::Emby(Box::new(item.clone())))],
            Some(slot_id),
        );
        self.current_idx = 0;
        // Rebuild the correlation span for the new slot before the reporting
        // transition, so the session assignment records into it (design D5).
        self.rebuild_playback_span();
        // The run loop's tick guard still holds the previous slot's span, so
        // the reporting transition and the loadfile lines run under the
        // rebuilt span explicitly (design D5).
        self.in_playback_span(|this| {
            if this.config.audio_pipe_path.is_some() {
                this.reporter.transition_to_deferred(
                    item,
                    this.last_valid_pos,
                    this.playback_span.clone(),
                );
                this.ext_sub_urls = vec![];
            } else {
                this.ext_sub_urls =
                    this.reporter
                        .transition_to(item, this.last_valid_pos, &this.playback_span);
            }
            *progress = spawn_progress_reporter(this.reporter.clone());

            this.load_active_item_state();
            this.pending_initial_playlist_layout = false;
            this.begin_item_lifecycle(StopAction::Deferred);
            {
                let mut st = this.status.lock().unwrap();
                st.runtime_ticks = item.runtime_ticks;
                st.position_ticks = item.playback_position_ticks;
                st.current_idx = 0;
                st.queue_len = 1;
                st.set_current_item_metadata(item);
            };

            let _ = mpv.command("script-message", &["mbv-skip-intro-dismiss"]);
            let _ = mpv.command("script-message", &["mbv-next-up-dismiss"]);

            if start_pos > 0.0 {
                let _ = mpv.set_property("start", format!("{start_pos:.0}"));
            } else {
                let _ = mpv.set_property("start", "0");
            }
            let title_opt = mpv_title_opt(&item.display_name());
            tracing::info!(name: "player.load.started", target: "player", { url.path = %mbv_core::applog::UrlPath(url), load_options = ?title_opt }, "loading media with mpv");
            if let Err(e) = mpv.command("loadfile", &[url, "replace", "-1", title_opt.as_str()]) {
                tracing::warn!(name: "player.load.failed", target: "player", error = %e, load_options = ?title_opt, "mpv loadfile failed");
            }
            send_ep_info(mpv, item);
        });
    }

    /// Item-generic queue submission: replace the current queue with `items`
    /// and start playback from `start_idx`. Handles both Emby and Feed items
    /// through the same lifecycle — source URL and reporting branch on
    /// `QueueItem` variant; everything else is shared.
    ///
    /// `start_position_secs` is the one-time start override of a queue
    /// replacement that carries a start position (queue-handoff-and-take
    /// design D4): the start slot loads at the carried position, ungated;
    /// every later slot keeps its per-medium source.
    ///
    /// Single-item sets `PlaybackOrigin::Standalone`; multi-item sets `Queue`.
    pub(super) fn cmd_submit_queue(
        &mut self,
        items: Vec<ExecSlot>,
        start_idx: usize,
        start_position_secs: Option<f64>,
        mpv: &Mpv,
        progress: &mut ProgressGuard,
    ) {
        if self.run_lifecycle.is_active_file()
            || items
                .iter()
                .any(|slot| slot.item.needs_active_file_projection())
        {
            self.replace_with_queue_items(items, start_idx, start_position_secs, mpv, progress);
            return;
        }
        // Design D1: every Emby video start position in this queue is
        // overwritten with Emby's current value before any `start=` option is
        // baked below. ponytail: a natural mpv advance still uses this
        // load-time value; the upgrade path is fetch-and-seek on entry
        // activation.
        let slot_ids: Vec<QueueSlotId> = items.iter().map(|slot| slot.slot_id).collect();
        let items = ResumeSeam::new(
            &mut |ids| self.reporter.client.get_items_by_ids(ids),
            &EMBY_RESUME_RETRY_DELAYS,
        )
        .refresh(items.into_iter().map(|slot| slot.item).collect());
        let Some(sources) = items
            .iter()
            .map(QueueItem::mpv_url_source)
            .collect::<Option<Vec<_>>>()
        else {
            let reason = "Queue submission rejected: item has no direct mpv URL source".to_string();
            tracing::warn!(name: "player.queue_submission.rejected", target: "player", reason = %reason, "queue submission rejected");
            let _ = self.event_tx.send(PlayerEvent::CommandRejected(reason));
            return;
        };
        self.cancel_pending_quit();
        if items.is_empty() {
            return;
        }
        let start_idx = start_idx.min(items.len() - 1);
        self.close_prepared_source(PlaybackEnd::Interrupted);
        // The rebuild's own mpv surgery (the `stop`, then the no-play loads)
        // moves `playlist-count` while the run's queue copy still holds the
        // outgoing queue: the drift handler must read none of it as external
        // (design D3's load-then-play window). The gate stays armed past this
        // synchronous handler — mpv's count observations arrive on later run
        // loop iterations — and disarms when the rebuild settles: the first
        // observed count equal to the copy's length
        // (`on_playlist_count_changed`), or the start item's PlaybackRestart
        // (`on_playback_restart`). A synchronous disarm here would leave the
        // gate down exactly when the rebuild's own count events land, and the
        // drift handler would then delete the copy the plan just replaced
        // (local-daemon.log 2026-11-08T19:33:53, the GUI queue fix).
        self.pending_initial_playlist_layout = true;
        // The rebuild replaces the copy, so an earlier append's target count
        // names a queue that no longer exists.
        self.pending_append_count = None;

        // Loading new items should always start playing, even if mpv was
        // left paused on the previous item (reused-window fast path).
        let _ = mpv.set_property("pause", false);

        // Determine origin from queue size: single item = Standalone, multi = Queue.
        let origin = if items.len() == 1 {
            PlaybackOrigin::Standalone
        } else {
            PlaybackOrigin::Queue
        };

        let had_previous_queue = self.queue_len() > 0;
        let _ = mpv.command("script-message", &["mbv-skip-intro-dismiss"]);
        let _ = mpv.command("script-message", &["mbv-next-up-dismiss"]);
        // Design D3 load-then-play: stop the previous playback and clear the
        // whole playlist first — `playlist-clear` keeps the currently played
        // file, which would survive a no-play load plan as a stray entry.
        let _ = mpv.command("stop", &[]);
        for i in queue_load_indices(items.len(), start_idx) {
            let item = &items[i];
            let url = mpv_url_for_queue_item(sources[i], &self.server_url, &self.token);
            let (mode, index) = queue_load_location(i, start_idx);
            // The start slot of a replacement that carries a start position
            // loads at the carried position (queue-handoff-and-take design
            // D4), ungated; every other slot keeps its per-medium source.
            let start_source = if i == start_idx {
                start_position_secs.map_or_else(|| resume_source(item), ResumeSource::Handoff)
            } else {
                resume_source(item)
            };
            let opts = mpv_load_opts(item, start_source);
            if let Err(e) = mpv.command("loadfile", &[url.as_str(), mode, &index, &opts]) {
                tracing::warn!(name: "player.queue_load.failed", target: "player", error = %e, mode, load_options = ?opts, "mpv loadfile failed");
            }
        }
        // Design D3: every load above was no-play, so playback starts here,
        // at the fully built playlist's start slot — reassert below must now
        // observe Ok (a mismatch log means the no-play plan drifted).
        start_queue_playback(mpv, start_idx);
        reassert_queue_layout(mpv, start_idx, items.len());

        let active_item = &items[start_idx];
        if let Some(emby) = active_item.as_emby() {
            send_ep_info(mpv, emby);
        }
        self.origin = origin;
        let active_runtime = active_item.runtime_ticks();
        let active_pos = active_item.playback_position_ticks();
        let active_as_emby = active_item.as_emby().cloned();
        let active_guid = active_item.id().to_string();
        let active_title = active_item.title().to_string();
        let active_slot_id = slot_ids.get(start_idx).copied();
        self.queue = ExecutionSequence::from_slot_items(
            slot_ids.into_iter().zip(items).collect(),
            active_slot_id,
        );
        self.current_idx = start_idx;
        self.load_active_item_state();
        self.initialize_queue_start(
            had_previous_queue,
            active_as_emby.as_ref(),
            active_pos,
            start_position_secs,
            active_runtime,
            active_title,
            active_guid,
            progress,
            true,
        );

        self.in_playback_span(|this| {
            tracing::info!(name: "player.queue.submitted", target: "player", origin = ?origin, index = start_idx, item_count = this.queue_len(), "queue submitted");
        });
    }

    fn initialize_queue_start(
        &mut self,
        had_previous_queue: bool,
        active_as_emby: Option<&EmbyItem>,
        active_pos: i64,
        start_position_secs: Option<f64>,
        active_runtime: i64,
        active_title: String,
        active_guid: String,
        progress: &mut ProgressGuard,
        join_progress: bool,
    ) {
        let action = if had_previous_queue {
            let _ = self.reporter.report_stopped(self.last_valid_pos);
            StopAction::ReportedNow(StopReport::Sent)
        } else {
            StopAction::NothingPlaying
        };
        self.begin_item_lifecycle(action);
        // The submitted queue's start item opens its own provider lifecycle
        // (design D11). The active-file projection installs it with the
        // projection itself, so only the playlist one needs it here.
        if !self.run_lifecycle.is_active_file()
            && let Some(item) = self.active_item().cloned()
        {
            self.active_lifecycle = ActiveItemLifecycle::for_item(
                &item,
                None,
                self.contexts.subsonic.lock().unwrap().as_ref(),
            );
        }
        // New queue: rebuild the playback correlation span for the incoming
        // slot; the outgoing session's stop report above already ran under the
        // previous span (design D5).
        self.rebuild_playback_span();
        // No gate disarm here: the rebuild's count observations have not
        // arrived yet (see the arming comment in `cmd_submit_queue`).
        if join_progress {
            progress.stop_and_join(Self::progress_join_budget());
        }
        if let Some(emby) = active_as_emby {
            self.in_playback_span(|this| {
                let (urls, ok) = this.reporter.start_item(emby, &this.playback_span);
                this.ext_sub_urls = urls;
                if !ok {
                    tracing::warn!(name: "player.report_start.failed", target: "player", phase = "submitted_queue", item = %emby.id, "start report failed for submitted queue item");
                }
            });
        } else {
            self.ext_sub_urls = vec![];
            self.reporter.clear_session();
        }
        *progress = spawn_progress_reporter(self.reporter.clone());
        let mut status = self.status.lock().unwrap();
        // A replacement that carries a start position seeds its carried
        // position, not the item's stored ticks (queue-handoff-and-take
        // review P2): the take at 3600s must not briefly report the stored 0.
        status.position_ticks =
            start_position_secs.map_or(active_pos, mbv_emby_model::seconds_to_ticks);
        status.runtime_ticks = active_runtime;
        status.current_idx = self.current_idx;
        status.queue_len = self.queue_len();
        if let Some(emby) = active_as_emby {
            status.set_current_item_metadata(emby);
        } else {
            status.title = active_title;
            status.art_item_id = active_guid;
        }
    }

    fn replace_with_queue_items(
        &mut self,
        items: Vec<ExecSlot>,
        start_idx: usize,
        start_position_secs: Option<f64>,
        mpv: &Mpv,
        progress: &mut ProgressGuard,
    ) {
        self.cancel_pending_quit();
        if items.is_empty() {
            self.close_prepared_source(PlaybackEnd::Interrupted);
            let _ = mpv.command("playlist-clear", &[]);
            self.queue.clear();
            self.current_idx = 0;
            self.sync_status_position();
            return;
        }
        // The replacement (its success and its failure arms alike) is a new
        // submission into the reused child: its identity may end
        // again even if the previous submission already did.
        self.run_lifecycle.submission_accepted();
        let start_idx = start_idx.min(items.len() - 1);
        let active_item = items[start_idx].item.clone();
        let mut prepared = match self.prepare_item(&active_item) {
            Ok(prepared) => prepared,
            Err(error) => {
                tracing::warn!(name: "player.active_file.prepare_failed", target: "player", error = %error, "active-file replacement preparation failed");
                self.accept_stopped_replacement(
                    items,
                    start_idx,
                    &active_item,
                    mpv,
                    progress,
                    format!("failed to prepare media: {error}"),
                );
                return;
            }
        };
        // A queue replacement that carries a start position starts its start
        // slot at the carried position (queue-handoff-and-take design D4),
        // replacing what the opened session baked in — no one-percent gate.
        if let Some(secs) = start_position_secs {
            prepared.override_start_seconds(secs);
        }

        let had_previous_queue = self.queue_len() > 0;
        progress.stop_and_join(Self::progress_join_budget());
        let active_slot_id = items.get(start_idx).map(|slot| slot.slot_id);
        self.queue = ExecutionSequence::from_slot_items(
            items
                .into_iter()
                .map(|slot| (slot.slot_id, slot.item))
                .collect(),
            active_slot_id,
        );
        self.current_idx = start_idx;
        self.run_lifecycle.enter_active_file();
        // New active slot: rebuild the correlation span before the projection
        // install, so its failure lines carry the incoming slot (design D5).
        self.rebuild_playback_span();
        let installed = self.in_playback_span(|this| {
            if let Err(error) = this.install_active_projection(mpv, prepared, &active_item) {
                tracing::warn!(name: "player.active_file.replacement_failed", target: "player", error = %error, "active-file replacement failed");
                this.accept_stopped_replacement(
                    Vec::new(),
                    start_idx,
                    &active_item,
                    mpv,
                    progress,
                    format!("failed to load media: {error}"),
                );
                false
            } else {
                true
            }
        });
        if !installed {
            return;
        }
        // Loading new items should always start playing, even if mpv was
        // left paused on the previous item (reused-run fast path).
        let _ = mpv.set_property("pause", false);
        self.origin = if self.queue_len() == 1 {
            PlaybackOrigin::Standalone
        } else {
            PlaybackOrigin::Queue
        };
        self.load_active_item_state();
        self.initialize_queue_start(
            had_previous_queue,
            active_item.as_emby(),
            active_item.playback_position_ticks(),
            start_position_secs,
            active_item.runtime_ticks(),
            active_item.title().to_string(),
            active_item.id().to_string(),
            progress,
            false,
        );
        self.status.lock().unwrap().active = true;
    }

    fn accept_stopped_replacement(
        &mut self,
        items: Vec<ExecSlot>,
        start_idx: usize,
        active_item: &QueueItem,
        mpv: &Mpv,
        progress: &mut ProgressGuard,
        error: String,
    ) {
        self.park_for_failed_load(mpv, progress);

        if !items.is_empty() {
            let active_slot_id = items.get(start_idx).map(|slot| slot.slot_id);
            self.queue = ExecutionSequence::from_slot_items(
                items
                    .into_iter()
                    .map(|slot| (slot.slot_id, slot.item))
                    .collect(),
                active_slot_id,
            );
        }
        self.current_idx = start_idx;
        self.run_lifecycle.enter_active_file();
        self.origin = if self.queue_len() == 1 {
            PlaybackOrigin::Standalone
        } else {
            PlaybackOrigin::Queue
        };
        self.load_active_item_state();
        self.pending_initial_playlist_layout = false;

        let position_ticks = active_item.playback_position_ticks();
        let mut status = self.status.lock().unwrap();
        status.position_ticks = position_ticks;
        status.last_valid_pos = position_ticks;
        status.runtime_ticks = active_item.runtime_ticks();
        status.current_idx = start_idx;
        status.queue_len = self.queue_len();
        if let Some(emby) = active_item.as_emby() {
            status.set_current_item_metadata(emby);
        } else {
            status.clear_current_item_metadata();
            status.title = active_item.title().to_string();
            status.art_item_id = active_item.id().to_string();
        }
        drop(status);

        self.end_run(StopOutcome {
            slot_id: self.active_slot_id(),
            position_ticks,
            played: false,
            consume: false,
            error: Some(error),
        });
    }
}
