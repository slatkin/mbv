use super::{
    ActiveItemLifecycle, Mpv, PlaybackEnd, PlaybackOrigin, PlaybackRun, ProgressGuard, StopOutcome,
    StopReport, auto_select_tracks, mpv_load_opts, mpv_title_opt, mpv_url_for_queue_item,
    queue_load_indices, queue_load_location, reassert_queue_layout, refresh_tracks,
    reject_stale_jump, resolve_jump_target, seek_decision, send_ep_info, spawn_progress_reporter,
    start_queue_playback, volume_decision,
};
use mbv_ctrl::player::{PlayerCommand, PlayerEvent};
use mbv_emby_model::EmbyItem;
use mbv_queue::{ExecSlot, ExecutionSequence};
use mbv_queue::{QueueItem, QueueSlotId};
use std::time::Instant;

impl PlaybackRun {
    pub(crate) fn handle_command(
        &mut self,
        cmd: PlayerCommand,
        mpv: &Mpv,
        progress: &mut ProgressGuard,
    ) -> bool {
        let mut cancel_stop = false;
        match cmd {
            PlayerCommand::JumpTo {
                slot_id,
                request_id,
                generation,
                resume_ticks,
            } => {
                self.cmd_jump_to(slot_id, request_id, generation, resume_ticks, mpv, progress);
            }
            PlayerCommand::QueueAppend { items } => {
                self.cmd_append_queue(items, mpv, progress);
            }
            PlayerCommand::QueueRemove(slot_id) => {
                self.cmd_queue_remove(slot_id, mpv);
            }
            PlayerCommand::QueueMove(slot_id, to) => {
                self.cmd_queue_move(slot_id, to, mpv);
            }
            PlayerCommand::QueueReorder(order) => {
                self.cmd_queue_reorder(&order, mpv);
            }
            PlayerCommand::SetAudio(id) => {
                if id > 0 {
                    let _ = mpv.set_property("aid", id);
                } else {
                    let _ = mpv.set_property("aid", "no".to_string());
                }
                self.status.lock().unwrap().audio_id = id;
                refresh_tracks(mpv, &self.status);
            }
            PlayerCommand::SetSub(id) => {
                if id == 0 {
                    let _ = mpv.set_property("sid", "no".to_string());
                } else {
                    let _ = mpv.set_property("sid", id);
                }
                refresh_tracks(mpv, &self.status);
                self.status.lock().unwrap().sub_id = id;
            }
            PlayerCommand::SetSubtitlePrefs {
                mode,
                subtitle_lang,
                audio_lang,
            } => {
                {
                    let mut p = self.subtitle_prefs.lock().unwrap();
                    p.mode = mode;
                    p.subtitle_lang = subtitle_lang;
                    p.audio_lang = audio_lang;
                };
                let prefs = self.subtitle_prefs.lock().unwrap().clone();
                auto_select_tracks(mpv, &self.status, &prefs);
            }
            PlayerCommand::SetMute(m) => {
                let _ = mpv.set_property("mute", m);
                self.status.lock().unwrap().muted = m;
            }
            PlayerCommand::LoadNew {
                url,
                start_pos,
                item,
            } => {
                self.cmd_load_new(&url, start_pos, &item, mpv, progress);
                cancel_stop = true;
            }
            PlayerCommand::SubmitQueue {
                items,
                start_idx,
                start_position_secs,
            } => {
                if !items.is_empty() {
                    self.run_identity = self.status.lock().unwrap().sequence_generation;
                    // The accepted submission carries the fresh identity:
                    // nothing rules its end out of reporting again.
                    self.run_lifecycle.submission_accepted();
                }
                self.cmd_submit_queue(items, start_idx, start_position_secs, mpv, progress);
                cancel_stop = true;
            }
            command => self.handle_simple_command(command, mpv),
        }
        cancel_stop
    }

    fn handle_simple_command(&mut self, cmd: PlayerCommand, mpv: &Mpv) {
        match cmd {
            PlayerCommand::NextUpShow {
                item_id,
                show_title,
                ep_title,
                artist,
            } => {
                send_next_up_message(mpv, &item_id, &show_title, &ep_title, &artist);
            }
            PlayerCommand::TogglePause => {
                let paused = self.status.lock().unwrap().paused;
                let _ = mpv.set_property("pause", !paused);
            }
            command @ (PlayerCommand::NextUpDismiss | PlayerCommand::SkipIntroDismiss) => {
                let message = if matches!(command, PlayerCommand::NextUpDismiss) {
                    "mbv-next-up-dismiss"
                } else {
                    "mbv-skip-intro-dismiss"
                };
                let _ = mpv.command("script-message", &[message]);
            }
            PlayerCommand::SetVolume(volume) => {
                let vol_max = self.status.lock().unwrap().volume_max;
                let (volume, raw) = volume_decision(volume, vol_max);
                let _ = mpv.set_property("volume", mbv_emby_model::i64_to_f64_saturating(raw));
                self.status.lock().unwrap().volume = volume;
                let _ = mpv.command("show-text", &[&format!("Volume: {volume}%"), "1500"]);
            }
            command @ (PlayerCommand::Seek(secs) | PlayerCommand::SeekAbsolute(secs)) => {
                let absolute = matches!(command, PlayerCommand::SeekAbsolute(_));
                let (mode, seconds) = seek_decision(secs, absolute);
                let _ = mpv.command("seek", &[&seconds, mode]);
                self.last_seek_at = Some(Instant::now());
            }
            command => {
                tracing::error!(name: "player.command.unhandled", target: "player", command = ?command, "unhandled player command");
            }
        }
    }
}

/// Sends the next-up overlay script message and logs its outcome.
fn send_next_up_message(mpv: &Mpv, item_id: &str, show_title: &str, ep_title: &str, artist: &str) {
    tracing::warn!(name: "player.next_up.message_sent", target: "player", item = %item_id, show_title = %show_title, episode_title = %ep_title, "sending next-up script message");
    let result = mpv.command(
        "script-message",
        &["mbv-next-up", item_id, show_title, ep_title, artist],
    );
    tracing::warn!(name: "player.next_up.message_result", target: "player", result = ?result, "next-up script message result");
}

mod load;
mod queue;
