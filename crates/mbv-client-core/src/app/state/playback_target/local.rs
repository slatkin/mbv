use super::{IDLE_VOLUME_MAX, LocalPlaybackTarget};
use crate::app::{App, QueueLink, QueueTarget};
use mbv_ctrl::player::PlayerCommand;
use mbv_remote_player::QueueOp;
use mbv_ui_model::indicators::{IndicatorData, IndicatorFlags, short_resolution_label};
use mbv_ui_model::ui_util::take_chars;

impl LocalPlaybackTarget {
    /// Play/pause on the shown entry's owner. While the local Owner plays
    /// nothing and a local Named queue is shown, Play asks the Owner to play
    /// that queue instead: the queue starts at its own start slot, whichever
    /// of the Owner's queues holds the panel (design D2, D4, D7 of
    /// `gui-named-queues`).
    ///
    /// A transport action shows no toast: the playback itself is the feedback.
    pub(in crate::app) fn toggle_play_pause(app: &mut App) {
        if let Some(queue) = app.shown_queue_play_request() {
            app.queue_op(
                QueueTarget {
                    link: QueueLink::Local,
                    queue: Some(queue),
                },
                QueueOp::PlayQueue { slot: None },
            );
            return;
        }
        let paused = !app.shown_playback_status().paused;
        let _ = app.shown_queue_owner_player().set_paused(paused);
    }

    pub(in crate::app) fn stop(app: &mut App) {
        app.shown_queue_owner_player().stop();
    }

    pub(in crate::app) fn seek_relative(app: &mut App, delta: f64) {
        let _ = app
            .shown_queue_owner_player()
            .send_command(PlayerCommand::Seek(delta));
    }

    pub(in crate::app) fn jump_track(app: &mut App, step: i64) {
        let player = app.shown_queue_owner_player();
        if step >= 0 {
            let _ = player.next();
        } else {
            let _ = player.previous();
        }
    }

    pub(in crate::app) fn toggle_command_mute(app: &mut App) {
        app.mute_on = !app.mute_on;
        // A mute the user asks for is theirs: it answers no window video route
        // switch, so the adoption an armed switch holds ends here (invariant 42).
        app.disarm_handoff_mute_adoption();
        app.push_mute_to_owner(app.shown_queue_owner_player());
        app.save_prefs();
    }

    pub(in crate::app) fn cycle_audio(app: &mut App) {
        let (tracks, current_id) = {
            let s = app.shown_playback_status();
            (s.audio_tracks.clone(), s.audio_id)
        };
        if tracks.is_empty() {
            return;
        }
        let mut entries: Vec<i64> = vec![0];
        entries.extend(tracks.iter().map(|(id, _)| *id));
        let cur = entries.iter().position(|&id| id == current_id).unwrap_or(0);
        let next = (cur + 1) % entries.len();
        let next_id = entries[next];
        if next_id == 0 {
            app.pre_mute_volume = Some(app.ui_volume);
            let _ = app
                .shown_queue_owner_player()
                .send_command(PlayerCommand::SetVolume(0));
            app.ui_volume = 0;
        } else if current_id == 0
            && let Some(v) = app.pre_mute_volume.take()
        {
            let _ = app
                .shown_queue_owner_player()
                .send_command(PlayerCommand::SetVolume(i64::from(v)));
            app.ui_volume = v;
        }
        let _ = app
            .shown_queue_owner_player()
            .send_command(PlayerCommand::SetAudio(next_id));
    }

    /// The absolute counterpart of [`LocalPlaybackTarget::adjust_volume`]
    /// (design D5 of `local-audio-output`): set the shown Player owner's
    /// volume to `percent`. Like `adjust_volume`, an active Player owner gets
    /// a `SetVolume` clamped to the shown status's `0..=volume_max`, and an
    /// idle one only updates `ui_volume`, clamped to `0..=IDLE_VOLUME_MAX`.
    pub(in crate::app) fn set_volume(app: &mut App, percent: i64) {
        let st = app.shown_playback_status();
        if st.active {
            // `volume_max` can exceed `u8`'s range; the command carries a
            // `u8`, so the clamp stops at 255 rather than wrapping to u8::MAX.
            let volume_max = st.volume_max.min(i64::from(u8::MAX));
            let volume = u8::try_from(percent.clamp(0, volume_max)).unwrap_or(u8::MAX);
            let _ = app
                .shown_queue_owner_player()
                .send_command(PlayerCommand::SetVolume(i64::from(volume)));
            app.ui_volume = volume;
        } else {
            app.ui_volume =
                u8::try_from(percent.clamp(0, IDLE_VOLUME_MAX)).expect("clamped volume fits in u8");
        }
        app.save_prefs();
    }

    pub(in crate::app) fn adjust_volume(app: &mut App, delta: i64) {
        let st = app.shown_playback_status();
        if st.active {
            let v = u8::try_from((st.volume + delta).clamp(0, st.volume_max)).unwrap_or(u8::MAX);
            let _ = app
                .shown_queue_owner_player()
                .send_command(PlayerCommand::SetVolume(i64::from(v)));
            app.ui_volume = v;
        } else {
            app.ui_volume =
                u8::try_from((i64::from(app.ui_volume) + delta).clamp(0, IDLE_VOLUME_MAX))
                    .expect("clamped volume fits in u8");
        }
        app.save_prefs();
    }

    pub(in crate::app) fn cycle_sub(app: &mut App) {
        let (active, tracks, current_id) = {
            let s = app.shown_playback_status();
            (s.active, s.sub_tracks.clone(), s.sub_id)
        };
        if !active {
            app.cycle_subtitle_mode();
            return;
        }
        if tracks.is_empty() {
            return;
        }
        let mut entries: Vec<i64> = vec![0];
        entries.extend(tracks.iter().map(|(id, _, _)| *id));
        let next_id = App::next_subtitle_entry(&entries, current_id);
        let _ = app
            .shown_queue_owner_player()
            .send_command(PlayerCommand::SetSub(next_id));
        app.save_prefs();
    }

    /// The volume level the Speaker dropdown paints and steps from.
    ///
    /// This is the shown Player owner's reported volume while it is active and
    /// the stored preference while it is not, and it ignores the mute: the
    /// dropdown carries the mute in its own row, and its Left and Right steps
    /// stay the ones the volume keys take (spec `local-audio-output` "The
    /// dropdown controls the player volume and mute"). A muted owner therefore
    /// paints its level, where [`LocalPlaybackTarget::displayed_volume`] reads
    /// 0 so the status indicator agrees with the mute it shows.
    #[must_use]
    pub fn volume_level(app: &App) -> i64 {
        let s = app.shown_playback_status();
        if s.active {
            s.volume
        } else {
            i64::from(app.ui_volume)
        }
    }

    #[must_use]
    pub fn displayed_volume(app: &App) -> i64 {
        let s = app.shown_playback_status();
        if s.active {
            if s.muted { 0 } else { s.volume }
        } else if app.mute_on {
            // Idle mute (`m` key or persisted pref): read 0 so the volume
            // indicator agrees with the mute pill instead of showing the
            // pre-mute level.
            0
        } else {
            i64::from(app.ui_volume)
        }
    }

    #[must_use]
    pub fn displayed_mute(app: &App) -> bool {
        app.mute_on
    }

    /// The status-bar indicator's data for the shown player, or `None` while
    /// nothing plays.
    ///
    /// # Panics
    ///
    /// Panics when the shown video height cannot widen into a `u64`, which the
    /// nonnegative clamp rules out.
    #[must_use]
    pub fn indicator_data(app: &App) -> Option<IndicatorData> {
        let pst = app.shown_playback_status();
        if !pst.active {
            return None;
        }
        let video_is_image = pst.video_is_image;
        let res_h = pst.video_height;
        let is_audio_only = video_is_image || res_h == 0;
        let res_str = if video_is_image || res_h == 0 {
            if pst.audio_codec.is_empty() {
                "--".to_string()
            } else {
                pst.audio_codec.to_uppercase()
            }
        } else {
            short_resolution_label(
                u64::try_from(res_h.max(0)).expect("nonnegative resolution height"),
            )
            .to_string()
        };
        let res_dim = res_str == "--";
        let raw_lang = pst.audio_lang.to_lowercase();
        let (audio_label, audio_dim): (String, bool) = if raw_lang.is_empty() {
            ("x".into(), true)
        } else {
            (take_chars(&raw_lang, 2), false)
        };
        let sub_id = pst.sub_id;
        let raw_sub_lang = pst.sub_lang.to_lowercase();
        drop(pst);
        let sub_on = sub_id != 0;
        let sub_label = if sub_on && !raw_sub_lang.is_empty() {
            take_chars(&raw_sub_lang, 3)
        } else {
            "CC".into()
        };
        Some(IndicatorData {
            res_label: res_str,
            audio_label,
            sub_label,
            flags: IndicatorFlags {
                res_dim,
                audio_dim,
                audio_only: is_audio_only,
                sub_on,
            },
        })
    }
}

impl App {
    /// Push the Client's own mute at `player`, the owner `Player` the caller
    /// resolved: the one place a Client sends `SetMute` carrying `mute_on`.
    ///
    /// Every path that carries the GUI's mute names its owner through this
    /// method — the post-play pushes and [`App::reconcile_owner_mute`] alike —
    /// so the GUI's mute has one sender and one value (invariant 42). The
    /// callers still differ in *which* owner they mean: a post-play site names
    /// the owner that starts playing, and the reconcile names the active link.
    pub(in crate::app) fn push_mute_to_owner(&self, player: &mbv_player::PlayerProxy) {
        let _ = player.send_command(PlayerCommand::SetMute(self.mute_on));
    }

    /// Push `mute_on` at the shown Player owner when its own report disagrees,
    /// once per run generation. Returns whether a command was sent.
    ///
    /// The post-play `SetMute` cannot carry the user's mute alone: a queue
    /// replacement that cold-starts the owner stops and joins the old run, so
    /// the command races the teardown and is dropped, and playback comes up
    /// audible while the GUI still shows muted (user-reported: an accidental
    /// `m` left the GUI muted, and a stop-then-play silenced nothing). Repeating
    /// the push on the owner's own report closes that race. The generation in
    /// the memo keeps it to one push per run, so a report that still shows the
    /// old state never becomes a per-snapshot command storm, and a user who
    /// mutes or unmutes later moves `mute_on` first, so the next report agrees
    /// and sends nothing.
    pub(in crate::app) fn reconcile_owner_mute(
        &mut self,
        link: QueueLink,
        status: &mbv_ctrl::player::PlayerStatus,
    ) -> bool {
        if link != self.active_queue_link() || !status.active {
            return false;
        }
        // A window video route switch handed this Client's run to the other
        // host, and the replacement carries the mute the outgoing run had. The
        // Client takes that run's own report as its value and pushes nothing:
        // `mute_on` can predate the mute the switch preserved, so pushing it
        // would undo the mute the switch has to keep (spec `window-video-route`,
        // invariant 42). The report of a later generation is the replacement's,
        // so the adoption ends there.
        if let Some(from) = self.window_video.mute_adoption {
            if status.sequence_generation != from {
                self.window_video.mute_adoption = None;
            }
            if status.muted != self.mute_on {
                self.mute_on = status.muted;
                self.save_prefs();
            }
            return false;
        }
        let wanted = self.mute_on;
        if status.muted == wanted {
            self.mute_reconcile = None;
            return false;
        }
        let generation = status.sequence_generation;
        if self.mute_reconcile == Some((generation, wanted)) {
            return false;
        }
        self.mute_reconcile = Some((generation, wanted));
        self.push_mute_to_owner(self.queue_owner_player(link));
        true
    }
}

#[cfg(test)]
mod tests;
