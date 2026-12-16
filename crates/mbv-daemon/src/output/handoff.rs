//! The hand-off of active playback between the Owner's playback outputs
//! (emby-session-owner-output design D11, task 6.1; cast-owner-output design
//! D10): one sequence for every pair of outputs. A selection captures the old
//! output's active playback at the selection instant; the new output is made
//! ready first; the old output then stops; and the captured slot continues on
//! the new output at the captured position, paused when the old output was
//! paused.
//!
//! The capture is per output kind — the local run's observed slot, the Cast
//! receiver's loaded item, or the Emby Session's loaded item while its device
//! plays it — and every continuation goes through the same helpers.
//!
//! The Local output hands a run over once more, between the two hosts an mpv
//! run can occupy (change `toggle-video-in-window`, design D2): a window video
//! route switch captures the active local video and continues it on the host the
//! route now selects — the Owner's own mpv child or the Client's window.

use std::time::Instant;

use mbv_ctrl::CtrlEvent;
use mbv_queue::QueueSlotId;

use crate::CtrlSender;
use crate::DaemonLoop;
use crate::cast::PlaybackOutput;
use crate::cast::{StopScope, broadcast_output_change, queue_teardown_job, stop_active_output};
use crate::send_to;

/// What the user asked for when they picked a playback output
/// (switch-output-without-hand-off design D5). `Continue` is the hand-off the
/// prompt's continue answer asks for: the old output's active playback moves
/// to the target. `SwitchOnly` is the just-switch answer: the target becomes
/// the output and the old output stops, with nothing handed over.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SelectionIntent {
    /// Continue the old output's active playback on the target.
    Continue,
    /// Make the target the output and hand nothing off.
    SwitchOnly,
}

/// The active playback a selection captures from the old output for the
/// hand-off (design D10 step 1, row 7.1): the slot, its position, and its
/// pause state.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HandoffPlayback {
    pub(crate) slot: QueueSlotId,
    pub(crate) start_ticks: i64,
    pub(crate) paused: bool,
}

/// Captures the active playback of whichever output is current (design D10
/// step 1, row 7.1): the local run, the Cast receiver, or the Emby Session.
/// An idle output, a stopped output, and one that presents only content the
/// Owner did not load hand nothing over.
pub(crate) fn capture_handoff_for_selection(daemon: &DaemonLoop) -> Option<HandoffPlayback> {
    match &daemon.owner.output {
        PlaybackOutput::Local => capture_local_handoff(daemon),
        PlaybackOutput::Cast(_) => capture_cast_handoff(daemon),
        PlaybackOutput::EmbySession(_) => capture_emby_session_handoff(daemon),
    }
}

/// A switch hands nothing off, so the new output plays nothing: the observed
/// active slot is recorded as none and published, so no Client highlights the
/// slot that stopped (invariant 25).
pub(crate) fn clear_observed_slot_after_switch(daemon: &mut DaemonLoop) {
    daemon.owner.core.note_observed_active_slot(None);
    daemon.shared_queue.publish_observed(&daemon.owner.core);
}

/// The hand-off a selection captures for its intent
/// (switch-output-without-hand-off design D5): a `Continue` answer pins the
/// presented position to the selection instant and captures the old output's
/// active playback; a `SwitchOnly` answer captures nothing, because the switch
/// hands nothing over.
pub(crate) fn capture_handoff_for_intent(
    daemon: &mut DaemonLoop,
    intent: SelectionIntent,
) -> Option<HandoffPlayback> {
    match intent {
        SelectionIntent::Continue => {
            // One re-derivation pins the presented position to the selection
            // instant without a fresh poll (row 7.1 dispatch B), and the
            // capture reads it.
            refresh_active_output_presentation(daemon, Instant::now());
            capture_handoff_for_selection(daemon)
        }
        SelectionIntent::SwitchOnly => None,
    }
}

/// Pins the active remote output's presented status to the selection instant
/// (design D10 step 1, row 7.1 dispatch B), so the hand-off capture reads the
/// position at the selection without a fresh poll. A local output needs no
/// re-derivation: its status is the run's own observation.
pub(crate) fn refresh_active_output_presentation(daemon: &mut DaemonLoop, now: Instant) {
    match &daemon.owner.output {
        PlaybackOutput::Local => {}
        PlaybackOutput::Cast(_) => crate::cast::refresh_presentation(daemon, now),
        PlaybackOutput::EmbySession(_) => {
            crate::emby_session::status::refresh_presentation(daemon, now);
        }
    }
}

/// Captures the Local output's active playback (design D10 step 1, row 7.1):
/// the run-observed active slot — the queue's own marker when no run
/// observation exists yet — with the presented position and pause state. A
/// slot counts as active only while the output plays or pauses it, so a
/// stopped or idle output hands nothing over.
fn capture_local_handoff(daemon: &DaemonLoop) -> Option<HandoffPlayback> {
    let (active, position_ticks, paused) = {
        let status = daemon.player.status.lock().unwrap();
        (status.active, status.position_ticks, status.paused)
    };
    if !active {
        return None;
    }
    let slot = daemon
        .owner
        .core
        .observed_active_slot()
        .or_else(|| daemon.owner.core.queue.active_slot_id())?;
    Some(HandoffPlayback {
        slot,
        start_ticks: position_ticks,
        paused,
    })
}

/// Hands `slot` over at the presented position and pause state, while the
/// output presents it as playing. An idle or stopped output hands nothing over.
fn presented_handoff(daemon: &DaemonLoop, slot: QueueSlotId) -> Option<HandoffPlayback> {
    let status = daemon.player.status.lock().unwrap();
    status.active.then(|| HandoffPlayback {
        slot,
        start_ticks: status.position_ticks,
        paused: status.paused,
    })
}

/// Captures the Cast output's active playback (design D10 step 1, row 7.1
/// dispatch B): the loaded slot with the presented position and pause state —
/// the last receiver report extrapolated, never a fresh poll. The presented
/// status is active only while the receiver plays, buffers, or pauses the
/// loaded item (design D8, row 6.1), so an idle, stopped, or foreign-playing
/// receiver hands nothing over.
fn capture_cast_handoff(daemon: &DaemonLoop) -> Option<HandoffPlayback> {
    let PlaybackOutput::Cast(cast) = &daemon.owner.output else {
        return None;
    };
    let loaded = cast.loaded.as_ref()?;
    presented_handoff(daemon, loaded.slot)
}

/// Captures the Emby Session output's active playback (design D11): the loaded
/// slot while the device plays it, with the presented position estimate and
/// pause state. A device that plays content the Owner did not load hands
/// nothing over: its playback is left running (design D11), and only the
/// loaded item is the Owner's to continue elsewhere.
fn capture_emby_session_handoff(daemon: &DaemonLoop) -> Option<HandoffPlayback> {
    let PlaybackOutput::EmbySession(session) = &daemon.owner.output else {
        return None;
    };
    let loaded = session.loaded.as_ref()?;
    if !crate::emby_session::presents_item(session.last_observation.as_ref(), &loaded.item_id) {
        return None;
    }
    presented_handoff(daemon, loaded.slot)
}

/// Stops the old output for a successful swap (design D10 step 3), scaled by
/// the selection's intent (switch-output-without-hand-off design D5;
/// keep-old-output-playing-on-switch design D1/D2/D4/D5): a `Continue` selection stops the old output — the local
/// run stops; an old receiver's
/// media stops with its stop reports, and the deliberate output change also
/// tears its app down (design D12) — on the old receiver, never the new one;
/// an old Emby Session sends its device a stop only while the device plays
/// the loaded item (design D11). A `SwitchOnly` selection *releases* the old
/// remote output: the Cast arm keeps the stop report, the Feed `Stopped`, and
/// the forgotten loaded item but queues no media stop and no app teardown,
/// and the Emby Session arm forgets the loaded item and sends no device stop
/// — the device keeps playing what it plays (design D1/D2). Local is the
/// exception: a switch away from Local still stops the local run, because the
/// Owner hosts it (design D4). Called whether or not a hand-off was captured,
/// because every swap stops or releases the old output.
pub(crate) fn stop_old_output_for_handoff(daemon: &mut DaemonLoop, intent: SelectionIntent) {
    let old_output_is_cast = matches!(&daemon.owner.output, PlaybackOutput::Cast(_));
    let scope = match intent {
        SelectionIntent::Continue => StopScope::LoadedItemOnly,
        SelectionIntent::SwitchOnly => StopScope::Release,
    };
    stop_active_output(
        &daemon.player,
        &mut daemon.owner.output,
        &daemon.owner.core.queue,
        &daemon.ctrl_clients,
        scope,
    );
    if old_output_is_cast && matches!(intent, SelectionIntent::Continue) {
        teardown_old_receiver_app(daemon);
    }
}

/// Queues the app teardown on the old receiver when it was the output
/// (design D12): only a deliberate `Continue` output change tears the app
/// down — a `SwitchOnly` release leaves the receiver app running (design
/// D1). The worker's FIFO order runs it behind any media stop queued first.
fn teardown_old_receiver_app(daemon: &DaemonLoop) {
    if let PlaybackOutput::Cast(old) = &daemon.owner.output {
        queue_teardown_job(old);
    }
}

/// The remote→Local hand-off (design D10 steps 3-5, row 7.1 dispatch B, design
/// D11): the remote output's presented playback is captured, the old output
/// stops — a receiver's media-stop job first, then its app teardown (design
/// D12: only a deliberate output change tears the app down; a user Stop never
/// does), or the Emby Session's device stop when it plays the loaded item — the
/// output swaps to Local and broadcasts, and a captured slot continues on a
/// fresh local run at the captured position, paused when the old output was
/// paused (row 7.2). The stop reports go out before the local run starts
/// (design D9).
///
/// `intent` is the user's answer to the output prompt (switch-output-without-
/// hand-off design D5): a `Continue` answer captures the remote playback and
/// continues it locally, while a `SwitchOnly` answer captures nothing, so no
/// local run starts and the remote output is released — the device keeps
/// playing what it plays (keep-old-output-playing-on-switch design D1/D4).
/// Either way the swap stops or releases the old output, and a switch clears
/// and publishes the observed slot, so no Client highlights the slot that
/// stopped (invariant 25).
pub(crate) fn hand_remote_output_back_to_local(
    daemon: &mut DaemonLoop,
    reply_tx: &CtrlSender,
    intent: SelectionIntent,
) {
    let handoff = capture_handoff_for_intent(daemon, intent);
    stop_old_output_for_handoff(daemon, intent);
    // A stop makes every awaited transition identity unobservable (the same
    // rule the ctrl stop applies), so the fresh run starts with a clear gate.
    crate::core::reset_slot_jumps(
        &mut daemon.owner.core.transitions,
        &mut daemon.owner.queued_transition_origin,
    );
    daemon.owner.output = PlaybackOutput::Local;
    broadcast_output_change(daemon);
    if let Some(handoff) = handoff {
        continue_slot_on_local(daemon, handoff, reply_tx);
    } else if matches!(intent, SelectionIntent::SwitchOnly) {
        clear_observed_slot_after_switch(daemon);
    }
}

/// Continues a handed-off slot on a fresh local run (design D10 step 5, row
/// 7.1 dispatch B; row 7.2). A local cold start takes no start position of
/// its own: the resume position is the slot item's recorded progress
/// (`resume_ticks_for_slot` reads it at dispatch), so the captured remote
/// position is recorded on the slot first and the cold start resumes from
/// it — the same position path a stopped local run leaves behind. A local
/// cold start also cannot begin paused, so the run starts and an explicit
/// pause follows it; the run serves the pause after its initial load, so
/// the loaded item starts paused. A slot edited out of the queue continues
/// nothing; a submission the player refuses is reported to the selecting
/// Client.
fn continue_slot_on_local(
    daemon: &mut DaemonLoop,
    handoff: HandoffPlayback,
    reply_tx: &CtrlSender,
) {
    if continue_slot_on_fresh_run(daemon, handoff, None, None, 100) == Err(ContinueError::Rejected)
    {
        send_to(
            reply_tx,
            &CtrlEvent::CommandRejected(
                "starting local playback for the handed-off slot failed".to_string(),
            ),
        );
    }
}

/// Why a handed-off slot did not continue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContinueError {
    /// The slot was edited out of the queue, so there is nothing to start.
    SlotMissing,
    /// The player refused the submission.
    Rejected,
}

/// Starts a fresh local run for a handed-off slot and applies the queue
/// bookkeeping and pause state that both hand-offs share. The captured position
/// is recorded on the slot first, because the run's resume position reads the
/// item's own progress.
fn continue_slot_on_fresh_run(
    daemon: &mut DaemonLoop,
    handoff: HandoffPlayback,
    start_position_secs: Option<f64>,
    overrides: Option<mbv_player::HandoffOverrides>,
    volume: u8,
) -> Result<(), ContinueError> {
    let Some(slot) = daemon.owner.core.queue.slot(handoff.slot) else {
        tracing::warn!(
            name: "daemon.handoff.slot_missing",
            target: "daemon",
            slot = ?handoff.slot,
            "the handed-off slot is absent; nothing was started"
        );
        return Err(ContinueError::SlotMissing);
    };
    let played = slot.local_progress().played;
    let _ = daemon
        .owner
        .core
        .queue
        .apply_progress(handoff.slot, handoff.start_ticks, played);
    let Some(start_idx) = daemon.owner.core.queue.slot_index(handoff.slot) else {
        return Err(ContinueError::SlotMissing);
    };
    tracing::info!(
        name: "daemon.handoff.local_start",
        target: "daemon",
        slot = ?handoff.slot,
        position_ticks = handoff.start_ticks,
        paused = handoff.paused,
        "the handed-off slot continues on a fresh local run"
    );
    if !crate::core::submit_queue_slots_for_replace(
        &daemon.player,
        daemon.owner.core.queue.slot_pairs(),
        start_idx,
        start_position_secs,
        overrides,
        volume,
        &daemon.client,
    ) {
        tracing::warn!(
            name: "daemon.handoff.local_start.rejected",
            target: "daemon",
            slot = ?handoff.slot,
            "the local cold-start submission was rejected"
        );
        return Err(ContinueError::Rejected);
    }
    // The queue's own active marker follows the handed-off slot and the old
    // output's observation is dropped — the fresh run's own observation
    // becomes playback truth (the same bookkeeping the cold-start slot jump
    // applies).
    let _ = daemon.owner.core.queue.set_active_slot(handoff.slot);
    daemon.owner.core.note_observed_active_slot(None);
    daemon.shared_queue.publish_observed(&daemon.owner.core);
    crate::broadcast_queue_state(
        &daemon.ctrl_clients,
        &daemon.player,
        &daemon.shared_queue,
        &daemon.owner.core.queue,
        &daemon.owner.core.source,
        &daemon.owner.core.transitions,
        None,
    );
    if handoff.paused {
        // A local cold start cannot begin paused (row 7.2): the run starts
        // and the pause follows it.
        daemon.player.set_paused(true);
    }
    daemon.owner.pending_window_handoff = Some(PendingWindowHandoff {
        generation: daemon.player.status.lock().unwrap().sequence_generation,
        slot: handoff.slot,
        overrides,
        paused: handoff.paused,
    });
    Ok(())
}

/// The hand-off a submitted run has not applied yet (change
/// `toggle-video-in-window`, review finding 1): the one-shot track overrides and
/// the pause the run was started with.
///
/// A submission seeds the playback status before its run reports anything, and
/// that seed carries the previous run's track ids and `paused = false`. A second
/// switch inside that window must therefore carry this record rather than the
/// seed, so the tracks and the pause of a run that has not begun playing still
/// survive the switch. The position needs no record: the submission already
/// recorded it on the slot, which is what a run that has reported no position
/// hands over.
///
/// The record describes one slot and one run generation, and applies to neither
/// once the queue moved on: a run that advanced or jumped to another slot
/// reports nothing of its own yet, and this record would then give that new item
/// the tracks and the pause of the item that went away.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PendingWindowHandoff {
    /// The run generation the submission established: a later submission
    /// replaces the run, and the record with it.
    pub(crate) generation: u64,
    /// The slot the submission started: the record applies to that slot only,
    /// so an in-run advance or jump leaves nothing to carry.
    pub(crate) slot: QueueSlotId,
    /// The track overrides the run was started with.
    pub(crate) overrides: Option<mbv_player::HandoffOverrides>,
    /// Whether the run was told to pause once it starts.
    pub(crate) paused: bool,
}

/// The pending hand-off that still belongs to the live run, or `None` when the
/// status reports another run generation, or the run plays another slot than the
/// one the record was made for.
fn pending_handoff(daemon: &DaemonLoop, slot: QueueSlotId) -> Option<PendingWindowHandoff> {
    let generation = daemon.player.status.lock().unwrap().sequence_generation;
    daemon
        .owner
        .pending_window_handoff
        .filter(|handoff| handoff.generation == generation && handoff.slot == slot)
}

/// The active local video a route switch moves to the other playback host
/// (change `toggle-video-in-window`, design D2): the presentation the new host
/// resumes from, and the one-shot hand-off overrides and volume the fresh run
/// starts with, so the track selection, mute, and volume survive the host swap.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LocalVideoHandoff {
    pub(crate) playback: HandoffPlayback,
    pub(crate) overrides: mbv_player::HandoffOverrides,
    pub(crate) volume: u8,
}

/// Hands the active local video run to the host `in_window` selects, and leaves
/// the route to the switching Client (change `toggle-video-in-window`, design
/// D2).
///
/// The route update is also the eligibility test: the registry records a route
/// only for a local Controller that advertised `window-video-route`, and takes
/// it away only from its holder, so a peer whose switch the registry did not
/// follow changes no route and interrupts no playback.
///
/// Playback is interrupted only for an active non-audio slot the Owner plays on
/// the Local output while the requested host differs from the one the run plays
/// on. The captured run then stops, and the same slot continues on a fresh run
/// at the captured position — paused when it was paused — with the captured
/// track selection, mute, and volume. A stopped or audio-only run, a remote
/// output, and a switch to the host the run already plays on all change the
/// route and nothing else.
pub(crate) fn hand_off_window_video_route(
    daemon: &mut DaemonLoop,
    client_id: crate::CtrlClientId,
    in_window: bool,
) {
    let eligible = {
        let mut clients = daemon.ctrl_clients.lock().unwrap();
        let holds = |clients: &crate::ctrl::CtrlClients| {
            clients
                .window_video_route
                .as_ref()
                .is_some_and(|route| route.holds(client_id))
        };
        let followed = if in_window {
            clients.set_window_video_route(client_id);
            holds(&clients)
        } else {
            let held = holds(&clients);
            clients.clear_window_video_route(client_id);
            held
        };
        crate::window_video::sync_player_route(&clients, &daemon.player);
        followed
    };
    if !eligible {
        return;
    }
    let Some(handoff) = local_video_handoff(daemon, in_window) else {
        return;
    };
    // The old run stops before the new host starts, so the window's core or the
    // external `mpv` child has exited by the time the fresh run asks for its
    // own (design D2, risks). A stop makes every awaited transition identity
    // unobservable (the same rule the ctrl stop applies), so the fresh run
    // starts with a clear gate.
    daemon.player.stop();
    crate::core::reset_slot_jumps(
        &mut daemon.owner.core.transitions,
        &mut daemon.owner.queued_transition_origin,
    );
    // The captured position is also passed as the start position, so the run
    // resumes exactly where the old host stopped even below the position the
    // item's progress would resume from — unless the item always starts from
    // the beginning: a live stream cannot seek to the elapsed time the old host
    // had played (review finding 3).
    let start_position_secs = handoff_start_position_secs(daemon, handoff.playback);
    if continue_slot_on_fresh_run(
        daemon,
        handoff.playback,
        start_position_secs,
        Some(handoff.overrides),
        handoff.volume,
    )
    .is_err()
    {
        tracing::warn!(
            name: "daemon.handoff.window_video_route.rejected",
            target: "daemon",
            slot = ?handoff.playback.slot,
            in_window,
            "the handed-off slot did not start on the other host"
        );
    }
}

/// The start position a window route switch passes to the fresh run: the
/// captured position, and none for an item that always starts from the
/// beginning (change `toggle-video-in-window`, review finding 3). A slot that
/// left the queue by now gets the captured position, and the submission then
/// reports the slot missing.
pub(crate) fn handoff_start_position_secs(
    daemon: &DaemonLoop,
    playback: HandoffPlayback,
) -> Option<f64> {
    let live = daemon
        .owner
        .core
        .queue
        .slot(playback.slot)
        .is_some_and(|slot| mbv_player::starts_from_beginning(&slot.item));
    (!live).then(|| mbv_emby_model::ticks_to_seconds(playback.start_ticks))
}

/// The active local video a switch hands to the other host, or `None` when the
/// switch must not interrupt playback (design D2): the output is Local, the run
/// is active, the active slot is not audio (which also excludes audio played
/// with `show_audio_window`), and the run does not already play on the
/// requested host.
pub(crate) fn local_video_handoff(
    daemon: &DaemonLoop,
    in_window: bool,
) -> Option<LocalVideoHandoff> {
    if !matches!(daemon.owner.output, PlaybackOutput::Local) {
        return None;
    }
    if daemon.player.current_run_is_window_host() == in_window {
        return None;
    }
    let playback = capture_local_handoff(daemon)?;
    if daemon.owner.core.queue.slot(playback.slot)?.item.is_audio() {
        return None;
    }
    let (audio_id, sub_id, muted, volume) = {
        let status = daemon.player.status.lock().unwrap();
        (status.audio_id, status.sub_id, status.muted, status.volume)
    };
    // A run that has not begun playing reports the submission's seed, not its
    // own tracks, pause, or position, so the switch carries what the hand-off
    // that started the run asked for instead (review finding 1). Mute is the
    // presented one either way: it is the `mpv` instance's own state.
    let observed = daemon.player.run_observed();
    let pending = pending_handoff(daemon, playback.slot);
    let pending_tracks = pending.and_then(|handoff| handoff.overrides);
    let (audio_id, sub_id) = if observed {
        // `0` is no audio track and no subtitle track; subtitles explicitly off
        // is `Some(0)` on the wire, so the audio id is the one that maps to
        // `None`.
        ((audio_id > 0).then_some(audio_id), Some(sub_id))
    } else {
        (
            pending_tracks.and_then(|tracks| tracks.audio_id),
            pending_tracks.and_then(|tracks| tracks.sub_id),
        )
    };
    Some(LocalVideoHandoff {
        playback: if observed {
            playback
        } else {
            unplayed_playback(
                daemon,
                playback,
                pending.is_some_and(|handoff| handoff.paused),
            )
        },
        overrides: mbv_player::HandoffOverrides {
            audio_id,
            sub_id,
            muted,
        },
        volume: initial_volume(volume),
    })
}

/// The playback an unobserved run hands over (review finding 1): nothing has
/// played yet, so the pause is the one the pending hand-off asked for and the
/// position is the slot's own stored progress — the newest authority while the
/// run has reported none.
fn unplayed_playback(
    daemon: &DaemonLoop,
    playback: HandoffPlayback,
    paused: bool,
) -> HandoffPlayback {
    HandoffPlayback {
        slot: playback.slot,
        start_ticks: daemon
            .owner
            .core
            .queue
            .slot(playback.slot)
            .map_or(playback.start_ticks, |slot| {
                slot.item.playback_position_ticks()
            }),
        paused,
    }
}

/// The perceptual volume a fresh run's `init_volume` takes: the presented
/// 0–`volume_max` value, held to the `u8` range the run start carries.
fn initial_volume(volume: i64) -> u8 {
    u8::try_from(volume.clamp(0, i64::from(u8::MAX))).unwrap_or(u8::MAX)
}
