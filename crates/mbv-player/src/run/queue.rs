use mbv_audiobookshelf::{AudiobookshelfError, AudiobookshelfFailureClass};

use super::active_item_state;
use super::{
    ActiveItemLifecycle, EndFileReason, ExecSlot, ExecutionSequence, IntroState,
    ItemLifecycleState, Mpv, NextUp, PlaybackEnd, PlaybackRun, PlayerEvent, PreparedSource,
    ProgressGuard, QueueItem, QueueSlotId, ReportJob, RunInit, RunLifecycle, StartupPause,
    StopReport, StopReportContext, end_file_stop_report_context,
};
use crate::{divergent_entry, prepare_source};
use mbv_ids::ItemId;
use mbv_queue::MpvUrlSource;
use std::sync::mpsc;
use std::time::{Duration, Instant};

struct InitialItemState {
    position_ticks: i64,
    osd_title: String,
    series_id: ItemId,
    season: i64,
    episode: i64,
    intro_start: i64,
    intro_end: i64,
    past: bool,
}

impl PlaybackRun {
    /// The `playback` correlation span for one active slot (design D5):
    /// `slot`, `item` and a `play_session` field left `Empty` until the Emby
    /// session id is assigned. The span is a root (`parent: None`) so a span
    /// rebuilt while the previous slot's span is still entered does not nest
    /// under it — the rendered scope is the rebuilt span alone.
    pub(crate) fn new_playback_span(slot_id: QueueSlotId, item: &QueueItem) -> tracing::Span {
        tracing::info_span!(
            target: "player",
            parent: None,
            "playback",
            slot = slot_id.raw(),
            item = %item.id(),
            play_session = tracing::field::Empty,
        )
    }

    /// (Re)create the `playback` span for the currently active slot (design
    /// D5). Called on every slot change; `play_session` stays `Empty` until a
    /// reporting assignment records it, so a stale session id is never
    /// carried into a new slot's lines.
    pub(crate) fn rebuild_playback_span(&mut self) {
        if let (Some(slot_id), Some(item)) = (self.active_slot_id(), self.active_item()) {
            self.playback_span = Self::new_playback_span(slot_id, item);
        }
    }

    /// Run `f` under the active slot's `playback` span (design D5). After a
    /// mid-tick `rebuild_playback_span`, the run loop's tick guard still holds
    /// the previous slot's span, so operations that report or load for the
    /// new slot enter the rebuilt span explicitly; the event's rendered scope
    /// is the rebuilt span alone (it is a root span).
    pub(crate) fn in_playback_span<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let span = self.playback_span.clone();
        let _guard = span.enter();
        f(self)
    }

    pub(crate) fn queue_len(&self) -> usize {
        self.queue.slots().len()
    }

    pub(crate) fn slot_id_at(&self, idx: usize) -> Option<QueueSlotId> {
        self.queue.slots().get(idx).map(|slot| slot.slot_id)
    }

    pub(crate) fn item_at(&self, idx: usize) -> Option<&QueueItem> {
        self.queue.slots().get(idx).map(|slot| &slot.item)
    }

    pub(crate) fn active_item(&self) -> Option<&QueueItem> {
        self.queue.active_slot().map(|slot| &slot.item)
    }

    pub(crate) fn active_slot_id(&self) -> Option<QueueSlotId> {
        self.queue.active_slot_id()
    }

    fn report_stopped_for_current_context(&self) -> bool {
        match *self.shutdown_report_timeout.lock().unwrap() {
            Some(timeout) => self
                .reporter
                .report_stopped_for_shutdown(self.last_valid_pos, timeout),
            _ => self.reporter.report_stopped(self.last_valid_pos),
        }
    }

    /// True once `Player::stop_for_shutdown` has armed a deadline — a real
    /// quit (app close or daemon teardown), as opposed to an ordinary track
    /// transition. Gates whether `report_stop_now_or_background` can afford
    /// to fire the stop report on a background thread: mid-playback there's
    /// no rush, but once the process is on its way out a detached thread
    /// might never get to run before exit.
    fn is_quit_shutdown(&self) -> bool {
        self.shutdown_report_timeout.lock().unwrap().is_some()
    }

    /// Reports the current item as stopped either synchronously (real quit,
    /// where the report must complete before the process exits) or on a
    /// background thread (ordinary stop, kept off the critical path so the
    /// UI/mpv can proceed immediately). Callers must still guard with
    /// `self.is_unreported()` before calling this.
    pub(crate) fn report_stop_now_or_background(&mut self, progress: &mut ProgressGuard) {
        let _ = progress.stop_tx.send(());
        if self.is_quit_shutdown() {
            let _ = self.report_stopped_for_current_context();
            self.mark_reported(StopReport::Sent);
        } else {
            let handle = progress.handle.take();
            let budget = Self::progress_join_budget();
            let stopped = self.reporter.stopped_report_data(self.last_valid_pos);
            let _ = self
                .reporter
                .job_tx
                .send(ReportJob::ProgressJoinThenStopped {
                    handle,
                    budget,
                    stopped,
                });
            // Fire-and-forget: the report is already on the worker's queue.
            self.mark_reported(StopReport::Sent);
        }
    }

    pub(crate) fn report_stopped_for_end_file(&self, reason: EndFileReason) -> bool {
        match end_file_stop_report_context(reason) {
            StopReportContext::Ordinary => self.reporter.report_stopped(self.last_valid_pos),
            StopReportContext::ShutdownAware => self.report_stopped_for_current_context(),
        }
    }

    /// Budget for `ProgressGuard::stop_and_join` during ordinary track
    /// transitions. There is no time pressure, so a generous fixed budget
    /// just guards against a truly stuck thread without adding latency to
    /// the common fast case.
    pub(crate) fn progress_join_budget() -> Duration {
        Duration::from_secs(30)
    }

    /// Clears any pending-quit state so a `LoadNew`/`SubmitQueue` command
    /// that arrives while a quit is in flight fully cancels it — not just
    /// `quit_at`, but also the shutdown-scoped report context set by
    /// `Player::stop_for_shutdown`. Without resetting
    /// `shutdown_report_timeout` here too, a cancelled quit would leave it
    /// `Some` for the rest of this `PlaybackRun`'s lifetime (nothing
    /// else clears it once set), so every subsequent track transition
    /// would silently keep using the shutdown report behavior from
    /// `report_stopped_for_current_context` instead of the ordinary one —
    /// no crash, just quietly degraded reliability for the rest of the
    /// session.
    pub(crate) fn cancel_pending_quit(&mut self) {
        self.quit_at = None;
        self.stop_slot = None;
        self.stop_runtime = None;
        *self.shutdown_report_timeout.lock().unwrap() = None;
    }

    pub(crate) fn sync_status_position(&self) {
        let mut s = self.status.lock().unwrap();
        s.current_idx = self.current_idx;
        s.queue_len = self.queue_len();
    }

    /// Pins the stopping occurrence's runtime for the final stop report. The
    /// queue item's own runtime wins; an item without one (the server omitted
    /// `RunTimeTicks`) falls back to the mpv-adopted status runtime, so the
    /// near-end mark-played check still sees a real duration.
    pub(crate) fn pin_stop_runtime(&mut self) {
        self.stop_runtime = self
            .active_item()
            .map(QueueItem::runtime_ticks)
            .filter(|ticks| *ticks > 0)
            .or_else(|| {
                let runtime = self.status.lock().unwrap().runtime_ticks;
                (runtime > 0).then_some(runtime)
            });
    }

    pub(crate) fn observe_reporting(&mut self, force_sync: bool) {
        let (active, paused, position_ticks) = {
            let status = self.status.lock().unwrap();
            (status.active, status.paused, status.position_ticks)
        };
        let now = Instant::now();
        self.active_lifecycle.observe(now, active && !paused);
        self.active_lifecycle.sync(position_ticks, now, force_sync);
    }

    pub(crate) fn set_active_index(&mut self, idx: usize) -> bool {
        let Some(slot_id) = self.slot_id_at(idx) else {
            return false;
        };
        if !self.queue.set_active_slot(slot_id) {
            return false;
        }
        self.current_idx = idx;
        self.rebuild_playback_span();
        self.sync_status_position();
        true
    }

    /// mpv's current entry, when it is not the one the run believes in — the
    /// only evidence that mpv navigated itself, since nothing asked it to.
    /// `None` for an active-file projection run: it keeps one entry in
    /// mpv's playlist, so `playlist-pos` never names the run's ordinal.
    /// mpv's raw `playlist-pos`, alongside the entry it names when that is
    /// not the run's active one — see `divergent_entry`. Returning the raw
    /// position too lets a caller log it without a second IPC round-trip.
    pub(crate) fn mpv_divergent_entry(&self, mpv: &Mpv) -> (i64, Option<usize>) {
        let pos = mpv.get_property::<i64>("playlist-pos").unwrap_or(-1);
        if self.run_lifecycle.is_active_file() {
            return (pos, None);
        }
        (
            pos,
            divergent_entry(pos, self.current_idx, self.queue_len()),
        )
    }

    /// Report the outgoing item stopped, then adopt the entry mpv moved to on
    /// its own — folded into one step so a caller can't tell Emby "stopped"
    /// without a completed adoption to back it up. Announces the observation
    /// only when adoption succeeds.
    pub(crate) fn report_stopped_and_adopt_mpv_entry(
        &mut self,
        abandoned_slot: Option<QueueSlotId>,
        abandoned_pos: i64,
        index: usize,
        mpv_pos_ticks: i64,
    ) -> bool {
        let _ = self.reporter.report_stopped(abandoned_pos);
        self.mark_reported(StopReport::Sent);
        if !self.adopt_mpv_entry(index, mpv_pos_ticks) {
            return false;
        }
        self.announce_adopted_entry(abandoned_slot, abandoned_pos);
        true
    }

    /// Adopt an entry mpv moved to on its own as the active one, bringing the
    /// run's per-item state with it and re-pointing Emby reporting at the item
    /// actually playing, so the reported identity follows playback rather than
    /// the ordinal the run asked for. `mpv_pos_ticks` is mpv's position in the
    /// adopted entry (it is already playing, so the item's stored resume
    /// would misreport progress).
    fn adopt_mpv_entry(&mut self, index: usize, mpv_pos_ticks: i64) -> bool {
        if !self.set_active_index(index) {
            return false;
        }
        self.load_active_item_state();
        if mpv_pos_ticks > 0 {
            self.last_valid_pos = mpv_pos_ticks;
        }
        let Some(item) = self.active_item().cloned() else {
            return true;
        };
        {
            let mut s = self.status.lock().unwrap();
            s.position_ticks = mpv_pos_ticks.max(0);
            s.runtime_ticks = item.runtime_ticks();
            s.current_idx = self.current_idx;
            s.queue_len = self.queue_len();
            if let Some(emby) = item.as_emby() {
                s.set_current_item_metadata(emby);
            } else {
                s.title = item.title().to_string();
                s.art_item_id = item.id().to_string();
            }
        }
        self.report_active_item();
        // Tracks and next-up belong to the entry that just started.
        self.await_track_selection();
        // Any resume re-seek was armed for whatever entry a forced jump asked
        // for; mpv adopted a *different* entry here (that's what this path is
        // for), so the armed value belongs to nothing about to restart and
        // must not be misapplied to this one.
        self.run_lifecycle.disarm_jump();
        self.queue_next_up.reset();
        true
    }

    /// Announce an entry the run adopted because mpv moved to it on its own:
    /// the abandoned slot completed without finishing, and the adopted slot is
    /// the observation (no request identity — nothing asked for the move).
    fn announce_adopted_entry(&mut self, abandoned_slot: Option<QueueSlotId>, abandoned_pos: i64) {
        if let Some(slot_id) = abandoned_slot {
            let _ = self.event_tx.send(PlayerEvent::TrackCompleted {
                slot_id,
                run_identity: self.run_identity,
                position_ticks: abandoned_pos,
                played: false,
                consume: false,
            });
        }
        if let Some(slot_id) = self.active_slot_id() {
            let _ = self.event_tx.send(PlayerEvent::TrackChanged {
                slot_id,
                transition: None,
            });
        }
    }

    /// Report the active slot's item as started on Emby — or clear the Emby
    /// session for a non-Emby item — the same switch a track transition makes,
    /// so reporting identity always names the item playback is on.
    pub(crate) fn report_active_item(&mut self) {
        self.in_playback_span(|this| {
            if let Some(QueueItem::Emby(emby)) = this.active_item().cloned() {
                let (urls, ok) = this.reporter.start_item(&emby, &this.playback_span);
                this.ext_sub_urls = urls;
                if !ok {
                    tracing::warn!(name: "player.report_start.failed", target: "player", phase = "adopted_item", item = %emby.id, "start report failed for adopted item");
                }
            } else {
                this.ext_sub_urls = vec![];
                this.reporter.clear_session();
            }
        });
    }

    pub(crate) fn prepare_item(
        &mut self,
        item: &QueueItem,
    ) -> Result<PreparedSource, AudiobookshelfError> {
        // A new Audiobookshelf source opens a server session during preparation.
        // Finalize the current lifecycle first so normal transitions cannot
        // overlap the outgoing and incoming sessions.
        self.close_prepared_source(PlaybackEnd::Interrupted);
        prepare_source(item, &self.server_url, &self.token, &self.contexts)
    }

    pub(crate) fn install_active_projection(
        &mut self,
        mpv: &Mpv,
        mut prepared: PreparedSource,
        item: &QueueItem,
    ) -> Result<(), AudiobookshelfError> {
        let _ = mpv.command("playlist-clear", &[]);
        // One continuous timeline across the book's audio files, so chapter
        // rows can issue absolute seeks against the whole book. mpv merges the
        // playlisted files into a single edl:// entry only while this property
        // is set, so it is reset to no for every non-book load below.
        let _ = mpv.set_property(
            "merge-files",
            if prepared.merged_timeline {
                "yes"
            } else {
                "no"
            }
            .to_string(),
        );
        let options = prepared.mpv_load_options(item);
        if mpv
            .command(
                "loadfile",
                &[prepared.url.as_str(), "replace", "-1", options.as_str()],
            )
            .is_err()
        {
            self.close_prepared_source(PlaybackEnd::Interrupted);
            prepared.close(0.0);
            self.status.lock().unwrap().active = false;
            return Err(AudiobookshelfError::from_class(
                AudiobookshelfFailureClass::Unavailable,
            ));
        }
        if prepared.merged_timeline {
            let extra_options = prepared.extra_source_options();
            for source in &prepared.book_extra_sources {
                if mpv
                    .command(
                        "loadfile",
                        &[
                            source.url.as_str(),
                            "append-play",
                            "-1",
                            extra_options.as_str(),
                        ],
                    )
                    .is_err()
                {
                    self.close_prepared_source(PlaybackEnd::Interrupted);
                    prepared.close(0.0);
                    self.status.lock().unwrap().active = false;
                    return Err(AudiobookshelfError::from_class(
                        AudiobookshelfFailureClass::Unavailable,
                    ));
                }
            }
            // Resume position is an absolute seek on the merged timeline, so
            // it is unambiguous across file boundaries.
            if prepared.start_seconds > 0.0 {
                let _ = mpv.command("seek", &[&prepared.start_seconds.to_string(), "absolute"]);
            }
        }
        self.close_prepared_source(PlaybackEnd::Interrupted);
        let prepared_lifecycle = prepared.take_lifecycle();
        self.prepared_source = Some(prepared);
        self.active_lifecycle = ActiveItemLifecycle::for_item(
            item,
            prepared_lifecycle,
            self.contexts.subsonic.lock().unwrap().as_ref(),
        );
        self.accept_replacement();
        self.pending_initial_playlist_layout = false;
        Ok(())
    }

    pub(crate) fn select_active_slot(
        &mut self,
        slot_id: QueueSlotId,
        mpv: &Mpv,
    ) -> Result<(), AudiobookshelfError> {
        self.select_active_slot_with_resume(slot_id, None, mpv)
    }

    pub(crate) fn prepare_active_slot_with_resume(
        &mut self,
        slot_id: QueueSlotId,
        resume_ticks: Option<i64>,
    ) -> Result<(QueueItem, PreparedSource), AudiobookshelfError> {
        let item = self
            .queue
            .slot(slot_id)
            .map(|slot| slot.item.clone())
            .ok_or_else(|| AudiobookshelfError::from_class(AudiobookshelfFailureClass::Protocol))?;
        let mut prepared = self.prepare_item(&item)?;
        prepared.override_jump_resume(&item, resume_ticks);
        Ok((item, prepared))
    }

    pub(crate) fn select_active_slot_with_resume(
        &mut self,
        slot_id: QueueSlotId,
        resume_ticks: Option<i64>,
        mpv: &Mpv,
    ) -> Result<(), AudiobookshelfError> {
        let (item, prepared) = self.prepare_active_slot_with_resume(slot_id, resume_ticks)?;
        self.install_active_projection(mpv, prepared, &item)?;
        let _ = self.queue.set_active_slot(slot_id);
        self.rebuild_playback_span();
        // Resolve the just-selected slot to this run's mpv-local coordinate
        // (command target -> ordinal is the permitted direction, design D2);
        // never recompute the coordinate from the observed active slot.
        self.current_idx = self.queue.slot_index(slot_id).unwrap_or(self.current_idx);
        self.sync_status_position();
        self.load_active_item_state();
        Ok(())
    }

    pub(crate) fn close_prepared_source(&mut self, end: PlaybackEnd) {
        self.close_prepared_source_at(self.last_valid_pos, end);
    }

    /// Close the active item's provider lifecycle at `position_ticks`. `end`
    /// says why playback ended: only an end of file makes a Subsonic track a
    /// completed occurrence (design D11) — every interrupted close says so
    /// here rather than relying on a remembered reason.
    pub(crate) fn close_prepared_source_at(&mut self, position_ticks: i64, end: PlaybackEnd) {
        self.active_lifecycle.close(position_ticks, end);
        self.active_lifecycle = ActiveItemLifecycle::None;
        if let Some(mut prepared) = self.prepared_source.take() {
            prepared.close(mbv_emby_model::ticks_to_seconds(position_ticks));
        }
    }

    pub(super) fn reset_next_up_state(&mut self) {
        self.next_up.reset();
        self.queue_next_up.reset();
        self.next_up_jump = false;
    }

    pub(crate) fn load_active_item_state(&mut self) {
        let state = active_item_state(self.active_item());
        self.osd_title = state.osd_title;
        self.last_valid_pos = state.last_valid_pos;
        self.series_id = state.series_id;
        self.season = state.season;
        self.episode = state.episode;
        self.intro_start = 0;
        self.intro_end = 0;
        self.intro_state = state.intro_state;
    }

    /// Construct a `PlaybackRun` from the Player owner's canonical slots.
    pub(crate) fn new_from_slot_items(items: Vec<ExecSlot>, init: RunInit) -> Self {
        let active_slot_id = items.get(init.start_idx).map(|slot| slot.slot_id);
        let queue = ExecutionSequence::from_slot_items(
            items
                .into_iter()
                .map(|slot| (slot.slot_id, slot.item))
                .collect(),
            active_slot_id,
        );
        Self::init_from_queue(
            queue,
            init,
            Vec::new(), // no external subtitles for feed items
        )
    }

    fn init_from_queue(queue: ExecutionSequence, init: RunInit, ext_sub_urls: Vec<String>) -> Self {
        let RunInit {
            start_idx,
            origin,
            reporter,
            config,
            startup_pause_for_pipe,
            status,
            event_tx,
            subtitle_prefs,
            shutdown_report_timeout,
            server_url,
            token,
            contexts,
            prepared_source,
            handoff_overrides,
            run_observed,
        } = init;
        let start_idx = start_idx.min(queue.slots().len().saturating_sub(1));
        let initial_item = queue
            .active_slot()
            .map(|slot| slot.item.clone())
            .expect("PlaybackRun::new requires at least one item");

        let InitialItemState {
            position_ticks: initial_pos,
            osd_title,
            series_id,
            season,
            episode,
            intro_start,
            intro_end,
            past,
        } = initial_item_state(&initial_item);

        tracing::info!(name: "player.playback.initialized", target: "player", origin = ?origin, index = start_idx, position_seconds = initial_pos / mbv_emby_model::TICKS_PER_SECOND, "playback initialized");
        let run_identity = status.lock().unwrap().sequence_generation;
        // In the struct literal `queue` moves first; derive the projection
        // fact before that.
        let run_lifecycle = RunLifecycle::for_queue(&queue);
        let mut prepared_source = prepared_source;
        let active_lifecycle = ActiveItemLifecycle::for_item(
            &initial_item,
            prepared_source
                .as_mut()
                .and_then(PreparedSource::take_lifecycle),
            contexts.subsonic.lock().unwrap().as_ref(),
        );
        let mut run = PlaybackRun {
            origin,
            run_identity,
            config,
            reporter,
            playback_span: tracing::Span::none(),
            event_tx,
            status,
            subtitle_prefs,
            server_url,
            token,
            queue,
            contexts,
            run_lifecycle,
            prepared_source,
            handoff_overrides,
            run_observed,
            active_lifecycle,
            ext_sub_urls,
            current_idx: start_idx,
            stop_slot: None,
            stop_runtime: None,
            quit_at: None,
            last_seek_at: None,
            last_valid_pos: initial_pos,
            tracks_initialized: false,
            item_lifecycle: ItemLifecycleState::new(),
            pending_initial_playlist_layout: start_idx > 0,
            pending_append_count: None,
            mark_played_id: None,
            last_mouse_osd: None,
            series_id,
            season,
            episode,
            next_up: NextUp::Idle,
            queue_next_up: NextUp::Idle,
            next_up_jump: false,
            stopped_near_end: false,
            shutdown_report_timeout,
            startup_pause: StartupPause::new(startup_pause_for_pipe),
            intro_start,
            intro_end,
            intro_state: IntroState::new(past),
            osd_title,
        };
        run.rebuild_playback_span();
        // The initial Emby session was resolved before the run existed
        // (`make_reporter`), and no deferred start can be in flight for a
        // freshly built reporter, so the span adopts the id it already holds.
        let initial_session = run
            .reporter
            .ids
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .2
            .clone();
        crate::report_worker::record_play_session(&run.playback_span, &initial_session);
        run
    }
}

fn initial_item_state(item: &QueueItem) -> InitialItemState {
    match item {
        QueueItem::Emby(emby) => {
            let position_ticks = if emby.is_audio() {
                0
            } else {
                emby.playback_position_ticks
            };
            let intro_start = 0;
            let intro_end = 0;
            let past = intro_end > 0 && position_ticks >= intro_end;
            let series_id = if emby.item_type == "Episode" {
                ItemId::new(emby.series_id.clone())
            } else {
                ItemId::empty()
            };
            InitialItemState {
                position_ticks,
                osd_title: emby.display_name(),
                series_id,
                season: emby.parent_index_number,
                episode: emby.index_number,
                intro_start,
                intro_end,
                past,
            }
        }
        QueueItem::Feed(entry) => {
            let runtime = i64::try_from(entry.duration_ticks.unwrap_or(0)).unwrap_or(i64::MAX);
            InitialItemState {
                position_ticks: if mbv_emby_model::should_resume(entry.position_ticks, runtime) {
                    entry.position_ticks
                } else {
                    0
                },
                osd_title: entry.title.clone(),
                series_id: ItemId::empty(),
                season: 0,
                episode: 0,
                intro_start: 0,
                intro_end: 0,
                past: false,
            }
        }
        // A Twitch item keeps no playback state: it starts at the beginning
        // and carries only its URL-derived OSD title. A Subsonic track keeps no
        // position either, and carries its own title.
        QueueItem::Twitch(item) => InitialItemState {
            position_ticks: 0,
            osd_title: item.title.clone(),
            series_id: ItemId::empty(),
            season: 0,
            episode: 0,
            intro_start: 0,
            intro_end: 0,
            past: false,
        },
        // A Subsonic track keeps no position either, and carries its own title.
        QueueItem::Subsonic(item) => InitialItemState {
            position_ticks: 0,
            osd_title: item.title.clone(),
            series_id: ItemId::empty(),
            season: 0,
            episode: 0,
            intro_start: 0,
            intro_end: 0,
            past: false,
        },
        // A Filesystem track keeps no playback state either: it starts at its
        // beginning and carries its own title (`add-filesystem-service`
        // design D5).
        QueueItem::Filesystem(item) => InitialItemState {
            position_ticks: 0,
            osd_title: item.title.clone(),
            series_id: ItemId::empty(),
            season: 0,
            episode: 0,
            intro_start: 0,
            intro_end: 0,
            past: false,
        },
        QueueItem::Audiobookshelf(item) => {
            let runtime = i64::try_from(item.duration().unwrap_or(0)).unwrap_or(i64::MAX);
            let position_ticks = item.playback_position_ticks();
            InitialItemState {
                position_ticks: if mbv_emby_model::should_resume(position_ticks, runtime) {
                    position_ticks
                } else {
                    0
                },
                osd_title: item.title().to_owned(),
                series_id: ItemId::empty(),
                season: 0,
                episode: 0,
                intro_start: 0,
                intro_end: 0,
                past: false,
            }
        }
    }
}

pub(crate) fn reject_stale_jump(event_tx: &mpsc::Sender<PlayerEvent>, slot_id: QueueSlotId) {
    let reason = format!("Playback selection rejected: stale slot {slot_id:?}");
    tracing::debug!(name: "player.jump.stale_slot_rejected", target: "player", slot = ?slot_id, "jump rejected because slot is absent");
    let _ = event_tx.send(PlayerEvent::CommandRejected(reason));
}

/// Constructs the mpv loadfile URL for a direct mpv URL source.
pub(crate) fn mpv_url_for_queue_item(
    source: MpvUrlSource<'_>,
    server_url: &str,
    token: &str,
) -> String {
    match source {
        MpvUrlSource::Emby(emby) => {
            let ep = if emby.is_audio() { "Audio" } else { "Videos" };
            format!(
                "{}/{}/{}/stream?static=true&api_key={}",
                server_url, ep, emby.id, token
            )
        }
        MpvUrlSource::Feed(entry) => entry.primary_source().unwrap_or("").to_string(),
        // mpv's built-in yt-dlp hook resolves the Twitch URL (design D3): the
        // URL goes to mpv unchanged.
        MpvUrlSource::Twitch(item) => item.url.clone(),
    }
}

impl Drop for PlaybackRun {
    fn drop(&mut self) {
        // This is the last-resort path for delayed quit, FIFO shutdown, and
        // panic unwinding. Keep the owner-known position for the lifecycle's
        // own Drop instead of falling back to zero.
        self.close_prepared_source(PlaybackEnd::Interrupted);
    }
}

#[cfg(test)]
mod tests;
