use super::{
    CtrlContext, DaemonOwnerContext, DaemonPlayerOwner, PlaybackQueue, PlayerCommand,
    PlayerOwnerState, QueueSlotId, RejectContext, SharedQueueState, broadcast_queue_state,
    dispatch_slot_jump, mint_queue_lineage, named_queue, reject_command, reset_slot_jumps,
};
use mbv_queue::NamedQueueId;
use std::ops::ControlFlow;

/// The order a slot-run move produces on `queue`: `Some(order)` when the move
/// changes the order, `None` when it leaves the order as it is, and `Err` when
/// the rule refuses it whole (`mbv_queue::SlotRunError`, whose `Display` is the
/// rejection reason): a moved slot or an anchor the queue does not hold, a slot
/// named twice, or an anchor the same move also moves. The move is checked
/// whole, so nothing may move on `Err` (gui-native-drag-and-drop design D15).
pub(super) fn slot_run_order(
    queue: &PlaybackQueue,
    runs: &[mbv_ctrl::UnifiedQueueSlotRun],
) -> Result<Option<Vec<QueueSlotId>>, mbv_queue::SlotRunError> {
    let current: Vec<QueueSlotId> = queue.slots().iter().map(|slot| slot.slot_id).collect();
    let runs: Vec<mbv_queue::SlotRun> = runs
        .iter()
        .map(|run| mbv_queue::SlotRun {
            slots: run
                .slot_ids
                .iter()
                .map(|raw| QueueSlotId::from_raw(*raw))
                .collect(),
            before: run.before.map(QueueSlotId::from_raw),
        })
        .collect();
    let order = mbv_queue::apply_slot_runs(&current, &runs)?;
    Ok((order != current).then_some(order))
}

/// Tracks the current queue's start slot through a removal (gui-named-queues
/// design D4, spec `named-queues` "Each queue has a start slot"): when the
/// removed slot was the start slot, the slot now at its position becomes the
/// start slot, and `None` when no slot remains there.
/// `start_slot_removed_at` is that position, read before the removal, and is
/// `None` when the removal took another slot.
fn note_start_slot_after_removal(
    shared_queue: &SharedQueueState,
    queue: &PlaybackQueue,
    start_slot_removed_at: Option<usize>,
) {
    if let Some(index) = start_slot_removed_at {
        shared_queue.note_start_slot(
            queue,
            mbv_queue::StartSlotObservation::StartSlotRemoved { index },
        );
    }
}

/// The position `removed` occupies when it is the queue's start slot.
pub(super) fn start_slot_position(
    queue: &PlaybackQueue,
    start_slot: Option<QueueSlotId>,
    removed: QueueSlotId,
) -> Option<usize> {
    if start_slot == Some(removed) {
        queue.slot_index(removed)
    } else {
        None
    }
}

/// `CtrlCmd::UnifiedQueueRemoveSlot`: remove the slot identified by
/// `slot_id`, handing off playback when it was the active slot.
pub(super) fn handle_queue_remove_slot(
    ctx: &mut CtrlContext<'_>,
    lineage: mbv_queue::QueueLineage,
    slot_id: u64,
    named: Option<NamedQueueId>,
) {
    // A resting queue's removal applies in the store, with no playhead to hand
    // off (gui-named-queues design D5).
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    if let Some(index) = resting {
        named_queue::remove_slot(ctx, index, slot_id);
        return;
    }
    let except_op_client = ctx.except_op_client();
    let DaemonPlayerOwner {
        core:
            PlayerOwnerState {
                queue,
                source,
                transitions,
                ..
            },
        queued_transition_origin,
        ..
    } = &mut *ctx.owner;
    let sid = QueueSlotId::from_raw(slot_id);
    let start_slot_removed_at = start_slot_position(queue, ctx.shared_queue.start_slot(), sid);
    if queue.slot(sid).is_none() {
        reject_command(
            &RejectContext {
                reply_tx: ctx.reply_tx,
                ctrl_clients: ctx.ctrl_clients,
                client_id: ctx.client_id,
                player: ctx.player,
                queue: &*queue,
                source: &*source,
                lineage,
                start_slot: ctx.shared_queue.start_slot(),
                op: &ctx.op,
            },
            "slot not found; remove skipped",
        );
    } else if queue.active_slot_id() == Some(sid) {
        queue.remove_active_slot_confirmed(sid);
        note_start_slot_after_removal(ctx.shared_queue, queue, start_slot_removed_at);
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            except_op_client,
        );
        if queue.is_empty() {
            // Clear the player's queue and stop.
            ctx.player.advance_sequence_generation();
            ctx.player.send_command(PlayerCommand::SubmitQueue {
                items: Vec::new(),
                start_idx: 0,
                start_position_secs: None,
            });
            ctx.player.stop();
            reset_slot_jumps(transitions, queued_transition_origin);
        } else {
            // Removing the playing slot forces a track change that
            // carries no awaited transition identity, so anything in
            // flight can never settle: interrupt it deliberately.
            reset_slot_jumps(transitions, queued_transition_origin);
            ctx.player.send_command(PlayerCommand::QueueRemove(sid));
        }
    } else {
        queue.remove_slot(sid);
        note_start_slot_after_removal(ctx.shared_queue, queue, start_slot_removed_at);
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            except_op_client,
        );
        ctx.player.send_command(PlayerCommand::QueueRemove(sid));
    }
}

/// `CtrlCmd::UnifiedQueueRemoveSlots`: remove every listed slot as one queue
/// edit, so a client that selected a range never observes the queue shrinking
/// one row per round trip.
pub(super) fn handle_queue_remove_slots(
    ctx: &mut CtrlContext<'_>,
    slot_ids: Vec<u64>,
    named: Option<NamedQueueId>,
) {
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    if let Some(index) = resting {
        named_queue::remove_slots(ctx, index, slot_ids);
        return;
    }
    let except_op_client = ctx.except_op_client();
    let DaemonPlayerOwner {
        core:
            PlayerOwnerState {
                queue,
                source,
                transitions,
                ..
            },
        queued_transition_origin,
        ..
    } = &mut *ctx.owner;
    // One canonical revision and one published snapshot for the whole
    // edit: a client that selected a range must never observe the
    // queue shrinking one row per round trip.
    let mut removed = Vec::new();
    let mut removed_active = false;
    for slot_id in slot_ids {
        let sid = QueueSlotId::from_raw(slot_id);
        if queue.slot(sid).is_none() {
            continue;
        }
        let start_slot_removed_at = start_slot_position(queue, ctx.shared_queue.start_slot(), sid);
        if queue.active_slot_id() == Some(sid) {
            queue.remove_active_slot_confirmed(sid);
            removed_active = true;
        } else {
            queue.remove_slot(sid);
        }
        note_start_slot_after_removal(ctx.shared_queue, queue, start_slot_removed_at);
        removed.push(sid);
    }
    if removed.is_empty() {
        return;
    }
    broadcast_queue_state(
        ctx.ctrl_clients,
        ctx.player,
        ctx.shared_queue,
        queue,
        source,
        transitions,
        except_op_client,
    );
    if removed_active {
        // Removing the playing slot forces a track change that carries
        // no awaited transition identity, so anything in flight can
        // never settle: interrupt it deliberately (same as the
        // single-slot arm).
        reset_slot_jumps(transitions, queued_transition_origin);
    }
    if queue.is_empty() {
        ctx.player.advance_sequence_generation();
        ctx.player.send_command(PlayerCommand::SubmitQueue {
            items: Vec::new(),
            start_idx: 0,
            start_position_secs: None,
        });
        ctx.player.stop();
        reset_slot_jumps(transitions, queued_transition_origin);
    } else {
        // The player run keeps its own queue copy; its per-slot edits
        // are not published, so one command per removed slot is fine
        // and lets it resolve the active-slot hand-off itself.
        for sid in &removed {
            ctx.player.send_command(PlayerCommand::QueueRemove(*sid));
        }
    }
}

/// `CtrlCmd::UnifiedQueueShuffle`: reorder the whole queue once at random,
/// with the active slot first, and publish the new order as one snapshot. The
/// permutation comes from the Owner's own rng (queue-content-shuffle design
/// D1), so a test seeds `owner.rng` and drives this dispatch path
/// deterministically.
pub(crate) fn handle_queue_shuffle(ctx: &mut CtrlContext<'_>, named: Option<NamedQueueId>) {
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    if let Some(index) = resting {
        named_queue::shuffle(ctx, index);
        return;
    }
    let except_op_client = ctx.except_op_client();
    let DaemonPlayerOwner {
        core:
            PlayerOwnerState {
                queue,
                source,
                transitions,
                ..
            },
        output,
        rng,
        ..
    } = &mut *ctx.owner;
    // The canonical active slot doubles as the last resolved-play anchor
    // while nothing plays (owner restore of a persisted queue and a stopped
    // playback both leave it set), so the shuffle pins it first only when
    // the output presents that queue slot. `active` alone is not enough: a
    // remote output that plays foreign content — media the Owner did not
    // load — presents `active` while the loaded queue slot is not what
    // plays, and pinning the stale anchor first would freeze it at the head
    // of a shuffle that owns every slot (spec scenario "Shuffle with nothing
    // playing"; PR #957 review).
    let pin_active_first =
        ctx.player.status.lock().unwrap().active && output.presents_active_queue_slot(queue);
    let order = queue.shuffled_slot_order(rng, pin_active_first);
    // An order that matches the current one edits nothing: the one-slot queue
    // and a random draw that reproduces the order change nothing, so there is
    // no revision, no client snapshot, and no player reorder (spec scenario
    // "Queue with one slot"; PR #957 review).
    if queue
        .slots()
        .iter()
        .map(|slot| slot.slot_id)
        .eq(order.iter().copied())
    {
        return;
    }
    if matches!(
        queue.reorder_slots(&order),
        mbv_queue::QueueMutationResult::Applied(())
    ) {
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            except_op_client,
        );
        // One command carries the whole new order (queue-content-shuffle
        // task 3.3): the run drains its command channel per tick, so a
        // move list could leave an mpv EndFile processed against a
        // partially applied order. The run applies the order inside one
        // handler, active slot first, so its `current_idx` ends at 0.
        ctx.player.send_command(PlayerCommand::QueueReorder(order));
    }
}

/// `CtrlCmd::UnifiedQueueMoveSlot`: move the slot identified by `slot_id` to
/// `to_index`.
pub(super) fn handle_queue_move_slot(
    ctx: &mut CtrlContext<'_>,
    lineage: mbv_queue::QueueLineage,
    slot_id: u64,
    to_index: usize,
    named: Option<NamedQueueId>,
) {
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    if let Some(index) = resting {
        named_queue::move_slot(ctx, index, slot_id, to_index);
        return;
    }
    let except_op_client = ctx.except_op_client();
    let DaemonPlayerOwner {
        core:
            PlayerOwnerState {
                queue,
                source,
                transitions,
                ..
            },
        ..
    } = &mut *ctx.owner;
    let sid = QueueSlotId::from_raw(slot_id);
    if queue.slot(sid).is_none() {
        reject_command(
            &RejectContext {
                reply_tx: ctx.reply_tx,
                ctrl_clients: ctx.ctrl_clients,
                client_id: ctx.client_id,
                player: ctx.player,
                queue: &*queue,
                source: &*source,
                lineage,
                start_slot: ctx.shared_queue.start_slot(),
                op: &ctx.op,
            },
            "slot not found; move skipped",
        );
    } else {
        queue.move_slot(sid, to_index);
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            except_op_client,
        );
        ctx.player
            .send_command(PlayerCommand::QueueMove(sid, to_index));
    }
}

/// `CtrlCmd::UnifiedQueueMoveSlots`: move each run's slots, in the order the
/// run lists them, directly before the run's anchor, or to the tail when it
/// names none, as one edit (gui-native-drag-and-drop design D15). One snapshot
/// and one `QueueReorder` carry the result, so no output observes a
/// half-applied order.
pub(super) fn handle_queue_move_slots(
    ctx: &mut CtrlContext<'_>,
    lineage: mbv_queue::QueueLineage,
    runs: &[mbv_ctrl::UnifiedQueueSlotRun],
    named: Option<NamedQueueId>,
) {
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    if let Some(index) = resting {
        named_queue::move_slots(ctx, index, runs);
        return;
    }
    let except_op_client = ctx.except_op_client();
    let DaemonPlayerOwner {
        core:
            PlayerOwnerState {
                queue,
                source,
                transitions,
                ..
            },
        ..
    } = &mut *ctx.owner;
    let order = match slot_run_order(queue, runs) {
        Ok(Some(order)) => order,
        // An order that matches the current one edits nothing, so there is
        // no revision, no client snapshot, and no player reorder (spec
        // scenario "A slot-run move is one queue edit"; the dispatcher's own
        // answer still reports the unchanged queue).
        Ok(None) => return,
        // The move is refused whole: one bad slot leaves every run where it
        // was (spec scenario "A moved slot is gone"). The reason names the
        // rule's own refusal, so a duplicate or a moved anchor does not read
        // as a missing slot.
        Err(error) => {
            let reason = error.to_string();
            reject_command(
                &RejectContext {
                    reply_tx: ctx.reply_tx,
                    ctrl_clients: ctx.ctrl_clients,
                    client_id: ctx.client_id,
                    player: ctx.player,
                    queue: &*queue,
                    source: &*source,
                    lineage,
                    start_slot: ctx.shared_queue.start_slot(),
                    op: &ctx.op,
                },
                &reason,
            );
            return;
        }
    };
    if matches!(
        queue.reorder_slots(&order),
        mbv_queue::QueueMutationResult::Applied(())
    ) {
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            except_op_client,
        );
        // One command carries the whole new order, exactly as shuffle's does:
        // the run applies it inside one handler and keeps its `current_idx` on
        // the playing slot, so a moved active slot keeps playing (spec
        // scenario "The active slot moves").
        ctx.player.send_command(PlayerCommand::QueueReorder(order));
    }
}

/// `CtrlCmd::UnifiedQueuePlaySlot`: begin playback of an existing slot
/// identified by `slot_id`.
pub(super) fn handle_queue_play_slot(
    ctx: &mut CtrlContext<'_>,
    lineage: mbv_queue::QueueLineage,
    slot_id: u64,
    named: Option<NamedQueueId>,
) {
    // Playing a row of a resting queue swaps that queue in and starts the row
    // (gui-named-queues design D2): the swap parks the queue that was current,
    // so the row that plays is the one the Client named.
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    if let Some(index) = resting {
        named_queue::play_resting(ctx, index, QueueSlotId::from_raw(slot_id));
        return;
    }
    let except_op_client = ctx.except_op_client();
    let sid = QueueSlotId::from_raw(slot_id);
    // No client request id on this command, so the owner mints
    // one to correlate the settling observation.
    if ctx.owner.core.queue.slot(sid).is_none() {
        reject_command(
            &ctx.rejection_context(lineage),
            "slot not found; play skipped",
        );
        return;
    }
    let (request_id, generation) = ctx.owner.core.transitions.mint_local_id();
    // `dispatch_slot_jump` publishes the snapshot after
    // accepting, so the pending slot reaches Clients.
    dispatch_slot_jump(
        &mut DaemonOwnerContext {
            player: ctx.player,
            client: ctx.client,
            owner: &mut *ctx.owner,
            shared_queue: ctx.shared_queue,
            ctrl_clients: ctx.ctrl_clients,
            merged_tx: ctx.merged_tx,
            audiobookshelf: ctx.audiobookshelf,
            subsonic: ctx.subsonic,
            filesystem_share: ctx.filesystem_share.as_deref_mut(),
        },
        super::super::core::JumpOrigin::Ctrl(ctx.client_id),
        mbv_player::transition::Transition::new(request_id, generation, sid),
        except_op_client,
    );
}

/// Applies provider-qualified progress to every matching slot of the current
/// queue and of each resting Named queue. Only the slot a playback run holds is
/// left out: its progress belongs to that run. While nothing plays, the active
/// slot is an ordinary row and takes the update.
pub(super) fn handle_queue_apply_progress(
    ctx: &mut CtrlContext<'_>,
    updates: &[mbv_ctrl::ProgressUpdate],
) {
    let queue = &ctx.owner.core.queue;
    let playing = ctx.player.status.lock().unwrap().active
        && ctx.owner.output.presents_active_queue_slot(queue);
    let session_slot = queue.active_slot_id().filter(|_| playing);
    if apply_updates(&mut ctx.owner.core.queue, updates, session_slot) {
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            &ctx.owner.core.queue,
            &ctx.owner.core.source,
            &ctx.owner.core.transitions,
            Some(ctx.client_id),
        );
    }
    named_queue::apply_progress(ctx, updates);
}

/// Writes `updates` into every slot of `queue` that holds the same content, or
/// an Emby child of the marked folder, `skip` excepted. Returns whether any
/// slot matched.
pub(super) fn apply_updates(
    queue: &mut PlaybackQueue,
    updates: &[mbv_ctrl::ProgressUpdate],
    skip: Option<QueueSlotId>,
) -> bool {
    let mut applied = false;
    for update in updates {
        let matching_slots: Vec<_> = queue
            .slots()
            .iter()
            .filter(|slot| {
                Some(slot.slot_id) != skip
                    && (slot.item.content_id() == update.content_id
                        || is_emby_child(&slot.item, &update.content_id))
            })
            .map(|slot| slot.slot_id)
            .collect();
        for slot_id in matching_slots {
            let _ = queue.apply_progress(slot_id, update.position_ticks, update.finished);
            applied = true;
        }
    }
    applied
}

/// Whether `item` is an Emby item under the folder `folder` names: a mark on a
/// series or a season is one update with the folder's id, and the server marks
/// every episode under it.
fn is_emby_child(item: &mbv_queue::QueueItem, folder: &mbv_queue::QueueItemContentId) -> bool {
    let mbv_queue::QueueItemContentId::Emby(folder) = folder else {
        return false;
    };
    !folder.is_empty()
        && item
            .as_emby()
            .is_some_and(|emby| emby.series_id == *folder || emby.parent_id == *folder)
}

/// `CtrlCmd::UnifiedQueueClear`: clear all slots and stop playback.
pub(super) fn handle_queue_clear(ctx: &mut CtrlContext<'_>, named: Option<NamedQueueId>) {
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    if let Some(index) = resting {
        named_queue::clear(ctx, index);
        return;
    }
    let except_op_client = ctx.except_op_client();
    // Clearing removes every slot, the start slot among them: the removal rule
    // leaves the queue with none (gui-named-queues design D4).
    let start_slot_removed_at = named_queue::clear_noting_start_slot(
        &mut ctx.owner.core.queue,
        ctx.shared_queue.start_slot(),
    );
    note_start_slot_after_removal(
        ctx.shared_queue,
        &ctx.owner.core.queue,
        start_slot_removed_at,
    );
    ctx.owner.core.source = mbv_queue::QueueSource::Unknown;
    mint_queue_lineage(ctx.shared_queue);
    ctx.player.advance_sequence_generation();
    ctx.player.send_command(PlayerCommand::SubmitQueue {
        items: Vec::new(),
        start_idx: 0,
        start_position_secs: None,
    });
    ctx.player.stop();
    reset_slot_jumps(
        &mut ctx.owner.core.transitions,
        &mut ctx.owner.queued_transition_origin,
    );
    broadcast_queue_state(
        ctx.ctrl_clients,
        ctx.player,
        ctx.shared_queue,
        &ctx.owner.core.queue,
        &ctx.owner.core.source,
        &ctx.owner.core.transitions,
        except_op_client,
    );
}
