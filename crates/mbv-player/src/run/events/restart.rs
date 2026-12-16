use super::super::{
    Arc, Duration, HandoffOverrides, Instant, Mpv, Mutex, Ordering, PlaybackOrigin, PlaybackRun,
    PlayerEvent, PlayerStatus, QueueItem, QueueSlotId, StopReport, auto_select_tracks,
    mpv_position_ticks, refresh_tracks, send_ep_info, set_track_property,
};

impl PlaybackRun {
    pub(crate) fn settle_idle_jump_on_restart(
        &mut self,
        position_ticks: i64,
    ) -> Option<(QueueSlotId, Option<crate::transition::Transition>)> {
        let (slot_id, transition) = self.run_lifecycle.jump_settled_on_restart()?;
        let Some(index) = self.queue.slot_index(slot_id) else {
            self.run_lifecycle.disarm_jump();
            return None;
        };
        if !self.set_active_index(index) {
            return None;
        }
        self.load_active_item_state();
        self.last_valid_pos = position_ticks;
        self.report_active_item();
        self.mark_reported(StopReport::NotSent);
        {
            let item = self.active_item();
            let mut status = self.status.lock().unwrap();
            status.active = true;
            status.position_ticks = self.last_valid_pos;
            status.runtime_ticks = item.map_or(0, QueueItem::runtime_ticks);
            if let Some(emby) = item.and_then(QueueItem::as_emby) {
                status.set_current_item_metadata(emby);
            } else if let Some(item) = item {
                status.title = item.title().to_string();
                status.art_item_id = item.id().to_string();
            }
        }
        self.observe_reporting(true);
        Some((slot_id, transition))
    }

    /// Start the window in which the run's own track selection does not exist
    /// yet: the next file load re-selects, so until it does, the ids the status
    /// still holds belong to the item that is going away and no reader may take
    /// them for this run's observation (invariant 44). Every path that starts a
    /// different item clears both flags together, because only
    /// `init_tracks_once` sets the observation back.
    pub(crate) fn await_track_selection(&mut self) {
        self.tracks_initialized = false;
        self.run_observed.store(false, Ordering::Relaxed);
    }

    fn init_tracks_once(&mut self, mpv: &Mpv) {
        for url in &self.ext_sub_urls {
            if let Err(e) = mpv.command("sub-add", &[url.as_str()]) {
                tracing::warn!(name: "player.subtitle.add_failed", target: "player", { url.path = %mbv_core::applog::UrlPath(url), error = ?e }, "failed to add external subtitle");
            }
        }
        if let Some(overrides) = self
            .handoff_overrides
            .take()
            .filter(HandoffOverrides::names_tracks)
        {
            apply_handoff_tracks(mpv, &self.status, &overrides);
        } else {
            let prefs = self.subtitle_prefs.lock().unwrap().clone();
            auto_select_tracks(mpv, &self.status, &prefs);
        }
        self.tracks_initialized = true;
        self.run_observed.store(true, Ordering::Relaxed);
        self.apply_forced_resume(mpv);
        if let Some(item) = self.active_item().cloned()
            && let Some(emby) = item.as_emby()
        {
            send_ep_info(mpv, emby);
        }
        if self.config.use_mpv_config {
            let _ = mpv.command("show-text", &[&self.osd_title, "3000"]);
        }
    }

    /// A re-visited playlist entry only honors its baked `start=` option the
    /// first time it ever loads; mpv reopens it from scratch on a later
    /// `playlist-pos` jump, discarding whatever was watched in this session.
    /// `ForcedJump::resume_ticks` (armed by the `JumpTo` handler from the canonical
    /// queue's current position) repairs that with an explicit seek now that
    /// the entry is actually loaded and seekable.
    fn apply_forced_resume(&mut self, mpv: &Mpv) {
        let Some(ticks) = self.run_lifecycle.take_resume_ticks() else {
            return;
        };
        let seconds = mbv_emby_model::ticks_to_seconds(ticks);
        if let Err(e) = mpv.command("seek", &[&seconds.to_string(), "absolute"]) {
            tracing::warn!(name: "player.resume_seek.failed", target: "player", position_seconds = seconds, error = %e, "resume seek failed");
            return;
        }
        // Arms the same seek-settle guard below, so this restart
        // (still reporting position 0, since status hasn't caught
        // up to the seek yet) does not report progress to Emby
        // before the seek actually lands.
        self.last_seek_at = Some(Instant::now());
    }

    fn settle_seek_osd(&mut self, mpv: &Mpv, event_name: &'static str) -> &'static str {
        if self.origin == PlaybackOrigin::Standalone {
            self.next_up.reset();
            self.show_seek_osd(mpv);
            return "Seek";
        }
        self.show_seek_osd(mpv);
        event_name
    }

    fn show_seek_osd(&mut self, mpv: &Mpv) {
        if self.last_seek_at.take().is_none() || !self.config.use_mpv_config {
            return;
        }
        let _ = mpv.command("show-text", &[&self.osd_title, "2000"]);
    }

    fn report_restart_progress(&mut self, event_name: &str) {
        let seek_settled = self
            .last_seek_at
            .is_none_or(|t| t.elapsed() > Duration::from_millis(500));
        if self.quit_at.is_some() || !seek_settled {
            return;
        }
        self.last_seek_at = None;
        if self.origin == PlaybackOrigin::Standalone {
            self.reporter.report_progress(event_name);
        } else if !self.reporter.is_audio.load(Ordering::Relaxed) {
            self.reporter.report_progress("TimeUpdate");
        }
    }

    pub(crate) fn on_playback_restart(&mut self, mpv: &Mpv) {
        // The "has playback begun" boundary (#941); see `RunLifecycle`.
        self.run_lifecycle.playback_started();
        // The submit-time start report fires here, on the first actual
        // playback: a run that never plays reports no session start, so no
        // start+stop pair churns the server-side session (its stop report
        // still goes out, closing out the ids the submit resolved). The
        // reporter skips the call once any start went out -- including one an
        // advance path (`start_item`/`transition_to`) already issued -- so
        // calling it on every restart never duplicates the report.
        if let Some(item) = self.active_item().and_then(QueueItem::as_emby) {
            self.reporter.report_start_when_playing(item);
        }
        let settled_idle_jump = self.settle_idle_jump_on_restart(mpv_position_ticks(mpv));
        let was_seek = self.last_seek_at.is_some();
        // `PlaybackRestart` is the concrete mpv-owned event used by mbvd as
        // its output-started boundary. It says nothing about downstream pipe
        // buffers or actual audibility.
        let _ = self.event_tx.send(PlayerEvent::OutputStarted);
        self.pending_initial_playlist_layout = false;
        {
            let h: i64 = mpv.get_property("video-params/h").unwrap_or(0);
            let is_img: bool = mpv
                .get_property("current-tracks/video/image")
                .unwrap_or(false);
            let codec: String = mpv.get_property("audio-codec-name").unwrap_or_default();
            let mut st = self.status.lock().unwrap();
            st.video_height = h;
            st.audio_codec = codec.to_lowercase();
            st.video_is_image = is_img;
        };
        if self.startup_pause.is_holding() {
            self.startup_pause.clear();
            tracing::info!(name: "player.audio_pipe.startup_gate_cleared", target: "player", "startup gate cleared on playback restart");
            let _ = mpv.set_property("pause", false);
        }
        let mut event_name = "TimeUpdate";
        if self.tracks_initialized {
            event_name = self.settle_seek_osd(mpv, event_name);
        } else {
            self.init_tracks_once(mpv);
        }
        self.report_restart_progress(event_name);
        if was_seek {
            self.observe_reporting(true);
        }
        if let Some((slot_id, transition)) = settled_idle_jump {
            self.emit_track_changed(slot_id, transition);
        }
    }
}

/// Applies the track selection an outgoing run handed over, in place of
/// `auto_select_tracks` (change `toggle-video-in-window`, design D3): the run
/// keeps the audio and subtitle track the previous host was playing, with
/// `sid` `0` meaning subtitles explicitly off.
fn apply_handoff_tracks(
    mpv: &Mpv,
    status: &Arc<Mutex<PlayerStatus>>,
    overrides: &HandoffOverrides,
) {
    if let Some(id) = overrides.audio_id {
        set_track_property(mpv, "aid", id);
        status.lock().unwrap().audio_id = id;
    }
    if let Some(id) = overrides.sub_id {
        set_track_property(mpv, "sid", id);
        status.lock().unwrap().sub_id = id;
    }
    refresh_tracks(mpv, status);
}
