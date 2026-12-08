use super::{
    CtrlContext, DaemonEvent, DaemonOwnerContext, DaemonPlayerOwner, EmbyItem, ExecSlot,
    PlaybackQueue, PlayerCommand, PlayerOwnerState, QueueItem, QueueSlotId, RejectContext,
    abs_queue_transport_rejection, admit_queue_items, admit_queue_slots, audio_only_rejection,
    broadcast_queue_state, daemon_admits, mint_queue_lineage, named_queue, reject_command,
    reset_slot_jumps, submit_queue_slots_for_replace, subsonic_queue_transport_rejection,
    twitch_queue_transport_rejection,
};
use crate::AudiobookshelfOwnerContext;
use crate::ctrl::CtrlClientId;
use mbv_emby::EmbyClient;
use mbv_player::Player;
use mbv_queue::NamedQueueId;
use std::collections::HashSet;
use std::ops::ControlFlow;
use std::sync::Arc;

/// `CtrlCmd::UnifiedAdoptQueue`: a Client seeds a cold daemon's queue.
pub(super) fn handle_adopt_queue(
    ctx: &mut CtrlContext<'_>,
    lineage: mbv_queue::QueueLineage,
    items: Vec<QueueItem>,
    cursor: usize,
    new_source: mbv_queue::QueueSource,
) {
    let DaemonPlayerOwner {
        core: PlayerOwnerState { queue, source, .. },
        ..
    } = &mut *ctx.owner;
    // Adoption only applies to a Cold daemon — one with no queue yet.
    if !queue.is_empty() {
        tracing::warn!(name: "daemon.queue_adoption.ignored", target: "daemon", slots = queue.len(), "queue adoption ignored: daemon already has a queue");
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
            "daemon already has a queue; adoption skipped",
        );
        return;
    }
    let queue_transport = {
        let clients = ctx.ctrl_clients.lock().unwrap();
        clients.queue_transport(ctx.client_id)
    };
    if let Some(reason) = abs_queue_transport_rejection(&items, queue_transport)
        .or_else(|| twitch_queue_transport_rejection(&items, queue_transport))
        .or_else(|| subsonic_queue_transport_rejection(&items, queue_transport))
    {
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
    let (items, next_cursor) = admit_queue_items(items, Some(cursor), ctx.admission());
    ctx.player.set_initial_queue(&items, next_cursor);
    reset_slot_jumps(
        &mut ctx.owner.core.transitions,
        &mut ctx.owner.queued_transition_origin,
    );
    let mint = ctx.owner.core.queue.revision_mint();
    ctx.owner.core.queue = PlaybackQueue::from_queue_items(items, Some(next_cursor), mint);
    ctx.owner.core.source = new_source;
    // Adoption installs a new lineage.
    mint_queue_lineage(ctx.shared_queue);
    broadcast_queue_state(
        ctx.ctrl_clients,
        ctx.player,
        ctx.shared_queue,
        &ctx.owner.core.queue,
        &ctx.owner.core.source,
        &ctx.owner.core.transitions,
        None,
    );

    start_queue_enrichment(
        &ctx.owner.core.queue,
        ctx.client,
        ctx.audiobookshelf,
        ctx.merged_tx,
    );
}

pub(super) fn handle_queue_refresh(ctx: &mut CtrlContext<'_>) {
    start_queue_enrichment(
        &ctx.owner.core.queue,
        ctx.client,
        ctx.audiobookshelf,
        ctx.merged_tx,
    );
}

/// The one progress refresh behind cold adoption, a manual queue refresh
/// (`CtrlCmd::UnifiedQueueRefresh`), and Owner restore. Fetches Emby items
/// when the queue holds Emby slots and Audiobookshelf progress when it holds
/// episode or book slots, off the event-loop thread.
pub(crate) fn start_queue_enrichment(
    queue: &PlaybackQueue,
    client: &Arc<std::sync::Mutex<EmbyClient>>,
    audiobookshelf: Option<&AudiobookshelfOwnerContext>,
    merged_tx: &std::sync::mpsc::Sender<DaemonEvent>,
) {
    let adopted_slots: Vec<(QueueSlotId, String)> = queue
        .slots()
        .iter()
        .filter_map(|slot| {
            slot.item
                .as_emby()
                .map(|item| (slot.slot_id, item.id.clone()))
        })
        .collect();
    if !adopted_slots.is_empty() {
        let item_ids: Vec<String> = adopted_slots
            .iter()
            .map(|(_, item_id)| item_id.clone())
            .collect();
        let rejection_tx = merged_tx.clone();
        super::playback::spawn_item_lookup(
            client,
            merged_tx,
            item_ids,
            move |result| match result {
                Ok(items) => {
                    let items_by_id: std::collections::HashMap<String, EmbyItem> = items
                        .into_iter()
                        .map(|item| (item.id.clone(), item))
                        .collect();
                    let enriched = adopted_slots
                        .into_iter()
                        .filter_map(|(slot_id, item_id)| {
                            items_by_id
                                .get(&item_id)
                                .cloned()
                                .map(|item| (slot_id, item))
                        })
                        .collect();
                    Some(DaemonEvent::QueueEnriched(enriched))
                }
                Err(error) => {
                    tracing::warn!(name: "daemon.queue_enrichment.failed", target: "queue", error = %error, "adopted queue enrichment fetch failed");
                    // An explicit rejection is the one Emby failure the
                    // packaged owner reports and acts on (design D5a).
                    if crate::is_emby_rejection(&error) {
                        crate::send_credential_rejection(
                            &rejection_tx,
                            mbv_queue::ServiceKind::Emby,
                        );
                    }
                    None
                }
            },
        );
    }
    let Some(audiobookshelf) = audiobookshelf else {
        return;
    };
    let episode_keys: HashSet<(String, String)> = queue
        .slots()
        .iter()
        .filter_map(|slot| {
            slot.item
                .as_audiobookshelf()
                .map(|episode| (episode.library_item_id.clone(), episode.episode_id.clone()))
        })
        .collect();
    let book_ids: HashSet<String> = queue
        .slots()
        .iter()
        .filter_map(|slot| {
            slot.item
                .as_audiobookshelf_book()
                .map(|book| book.library_item_id.clone())
        })
        .collect();
    if episode_keys.is_empty() && book_ids.is_empty() {
        return;
    }
    crate::audiobookshelf::spawn_audiobookshelf_progress_refresh(
        audiobookshelf,
        episode_keys,
        book_ids,
        merged_tx,
    );
}

/// `CtrlCmd::UnifiedQueueSourceUpdate`: update only the source of the owner
/// queue if its lineage still matches.
pub(super) fn handle_queue_source_update(
    ctx: &mut CtrlContext<'_>,
    lineage: mbv_queue::QueueLineage,
    new_source: mbv_queue::QueueSource,
    cmd_lineage: mbv_queue::QueueLineage,
    named: Option<NamedQueueId>,
) {
    // A resting queue keeps its own source and has no lineage to check against
    // the current queue's (gui-named-queues design D1, D5).
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    if let Some(index) = resting {
        named_queue::set_source(ctx, index, new_source);
        return;
    }
    let except_op_client = ctx.except_op_client();
    let supports_operation = ctx
        .ctrl_clients
        .lock()
        .unwrap()
        .supports_owner_queue_source_update(ctx.client_id);
    if !supports_operation {
        reject_command(
            &ctx.rejection_context(lineage),
            "peer did not negotiate owner queue-load capability",
        );
    } else if cmd_lineage != lineage {
        reject_command(
            &RejectContext {
                reply_tx: ctx.reply_tx,
                ctrl_clients: ctx.ctrl_clients,
                client_id: ctx.client_id,
                player: ctx.player,
                queue: &ctx.owner.core.queue,
                source: &ctx.owner.core.source,
                lineage,
                start_slot: ctx.shared_queue.start_slot(),
                op: &ctx.op,
            },
            "queue source update rejected: owner queue lineage changed",
        );
    } else {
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
        *source = new_source;
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            except_op_client,
        );
    }
}

/// Installs the replacement queue on the owner core (design D2): the queue
/// is rebuilt from the admitted slots with the start slot active, the new
/// source is recorded, the shared lineage is minted, and any in-flight slot
/// jump is reset. A swap installs a Named queue's own slots through it
/// (`gui-named-queues` design D2), so the resting queue's slot identities
/// survive becoming current.
pub(super) fn install_replaced_queue(
    ctx: &mut CtrlContext<'_>,
    slots: Vec<(QueueSlotId, QueueItem)>,
    next_cursor: usize,
    new_source: mbv_queue::QueueSource,
) {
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
    let active_slot = slots.get(next_cursor).map(|(slot_id, _)| *slot_id);
    let mint = queue.revision_mint();
    *queue = PlaybackQueue::from_slot_items(slots, active_slot, mint);
    *source = new_source;
    mint_queue_lineage(ctx.shared_queue);
    reset_slot_jumps(transitions, queued_transition_origin);
}

/// The admitted slots of a replacement, the cursor they start at, and the
/// credential set the edit stages.
type AdmittedReplacement = (
    Vec<(QueueSlotId, QueueItem)>,
    usize,
    crate::QueueCredentials,
);

fn prepare_replacement_slots(
    ctx: &CtrlContext<'_>,
    items: Vec<QueueItem>,
    slots: Vec<mbv_ctrl::UnifiedQueueSlot>,
    start_idx: Option<usize>,
    credentials: &[mbv_ctrl::QueueCredential],
) -> Result<AdmittedReplacement, crate::DaemonLibError> {
    let submitted_slots: Vec<(QueueSlotId, QueueItem)> = if slots.is_empty() {
        items
            .into_iter()
            .enumerate()
            .map(|(index, item)| (QueueSlotId::from_raw((index + 1) as u64), item))
            .collect()
    } else {
        slots
            .into_iter()
            .map(|slot| (QueueSlotId::from_raw(slot.slot_id), slot.item))
            .collect()
    };
    let submitted_items: Vec<QueueItem> = submitted_slots
        .iter()
        .map(|(_, item)| item.clone())
        .collect();
    let queue_transport = {
        let clients = ctx.ctrl_clients.lock().unwrap();
        clients.queue_transport(ctx.client_id)
    };
    if let Some(reason) = abs_queue_transport_rejection(&submitted_items, queue_transport)
        .or_else(|| twitch_queue_transport_rejection(&submitted_items, queue_transport))
        .or_else(|| subsonic_queue_transport_rejection(&submitted_items, queue_transport))
    {
        return Err(crate::DaemonLibError::queue_setup(reason));
    }
    // A replacement installs the credentials it carries and drops every held
    // one (design D3 steps 2 and 3).
    let candidate = crate::candidate_credentials(
        ctx.role,
        &ctx.owner.queue_credentials,
        credentials,
        crate::CredentialEdit::Replace,
    )
    .map_err(crate::DaemonLibError::queue_setup)?;
    if let Some(reason) = crate::missing_credential_reason(ctx.role, &candidate, &submitted_items) {
        return Err(crate::DaemonLibError::queue_setup(reason));
    }
    let (slots, next_cursor) =
        admit_queue_slots(submitted_slots, start_idx, ctx.admission_for(&candidate));
    if slots.is_empty() {
        return Err(crate::DaemonLibError::queue_setup(
            "Playback owner rejected the queue replacement",
        ));
    }
    let admitted_items: Vec<QueueItem> = slots.iter().map(|(_, item)| item.clone()).collect();
    if let Some(reason) = audio_only_rejection(ctx.audio_only, &admitted_items) {
        return Err(crate::DaemonLibError::queue_setup(reason));
    }
    Ok((slots, next_cursor, candidate))
}

/// Install the credential set a queue edit staged, and record the Service
/// runtimes the event loop must then install or drop (design D3 step 5). A kind
/// whose last slot the edit did not bring loses its credential at once.
fn install_candidate_credentials(ctx: &mut CtrlContext<'_>, candidate: crate::QueueCredentials) {
    if ctx.role != crate::DaemonRole::Packaged {
        return;
    }
    let DaemonPlayerOwner {
        core: PlayerOwnerState { queue, .. },
        queue_credentials,
        service_runtimes,
        ..
    } = &mut *ctx.owner;
    for kind in queue_credentials.adopt(candidate) {
        service_runtimes.mark(kind);
    }
    crate::prune_credentials_to_queue(queue, queue_credentials, service_runtimes);
}

/// `CtrlCmd::UnifiedQueueReplace`: replace the entire queue with item-generic
/// slots and optionally begin playback from `start_idx`. `start_position_secs`
/// is the start slot's one-time override (queue-handoff-and-take design D4):
/// the start slot loads at the carried position, ungated by the one-percent
/// rule, on every output branch, and every later start keeps its per-medium
/// source. Meaningful only with `start_idx`.
pub(super) fn handle_queue_replace(
    ctx: &mut CtrlContext<'_>,
    lineage: mbv_queue::QueueLineage,
    items: Vec<QueueItem>,
    slots: Vec<mbv_ctrl::UnifiedQueueSlot>,
    start_idx: Option<usize>,
    start_position_secs: Option<f64>,
    new_source: mbv_queue::QueueSource,
    named: Option<NamedQueueId>,
    credentials: &[mbv_ctrl::QueueCredential],
) {
    // A replace that names a resting queue swaps that queue in and installs the
    // command's slots in place of its own (gui-named-queues design D2), so the
    // replace never lands on a queue the Client did not name.
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    let (slots, next_cursor, candidate) =
        match prepare_replacement_slots(ctx, items, slots, start_idx, credentials) {
            Ok(admitted) => admitted,
            Err(reason) => {
                reject_command(&ctx.rejection_context(lineage), &reason.to_string());
                return;
            }
        };
    let except_op_client = ctx.except_op_client();
    // Nothing changes before every admission above passed, so a rejected replace
    // leaves the current queue on its playhead.
    if let Some(index) = resting {
        named_queue::replace_with_resting(ctx, index);
    }
    install_replaced_queue(ctx, slots, next_cursor, new_source);
    install_candidate_credentials(ctx, candidate);
    if resting.is_some() {
        named_queue::finish_swap(ctx);
    } else {
        // A replace of the current queue starts where it put the playhead
        // (invariant 36): the installed queue's active slot becomes its start
        // slot. Without it the start slot kept naming a pre-replace slot, and a
        // replacement that keeps the incoming slot identities left a Play with
        // no items starting the wrong one inside the settle window.
        let start_slot = ctx.owner.core.queue.active_slot_id();
        ctx.shared_queue.note_start_slot(
            &ctx.owner.core.queue,
            mbv_queue::StartSlotObservation::Installed { start_slot },
        );
    }
    // The start waits for the Service runtimes the edit staged (design D3
    // step 5): the loop installs them, then starts the queue, so a first
    // credential of a kind plays on its first run.
    ctx.owner.pending_replace_start = Some(crate::core::PendingReplaceStart {
        except_op_client,
        next_cursor,
        start_position_secs,
        op: ctx.op.get(),
    });
}

/// Starts the queue [`install_replaced_queue`] just installed on the output that
/// plays it (design D2): the Cast receiver and the Emby Session load only the
/// start slot, and the local run takes the whole queue from it.
pub(super) fn start_replaced_queue(
    ctx: &mut CtrlContext<'_>,
    except_op_client: Option<CtrlClientId>,
    next_cursor: usize,
    start_position_secs: Option<f64>,
) {
    // A new queue invalidates the previous playback observation (design
    // D2): clear it on both the shared snapshot and the owner core so
    // Next/Previous fall back to the new queue's active slot until the
    // first TrackChanged observation arrives. Momentary `None` is
    // correct — the observed slot follows playback, not the replace.
    // The shared clear happens with the reset so the publish is
    // already coherent; the owner-core clear happens before that
    // publish too, so both copies of the observation are gone by the
    // time a client can read the new snapshot.
    // `send_command` alone only reaches an already-running mpv
    // thread; on a freshly started daemon no thread exists yet, so
    // route through `submit_queue_slots`, which cold-starts one when
    // needed (as `play_resolved_items` does).
    if matches!(ctx.owner.output, crate::cast::PlaybackOutput::Cast(_)) {
        // The receiver is the output (design D4): the queue is installed
        // above, and only the slot at the start index is resolved and loaded
        // on the receiver — the local run is never started. The replace
        // registers as the in-flight transition under an owner-minted
        // identity, so a confirming receiver status settles it and a resolve
        // failure expires and reports it to the replacing Client.
        let Some(start_slot) = ctx.owner.core.queue.active_slot_id() else {
            tracing::warn!(name: "daemon.cast_queue_replace.no_start_slot", target: "daemon", "the replaced queue has no start slot; nothing was loaded");
            return;
        };
        let (request_id, generation) = ctx.owner.core.transitions.mint_local_id();
        let transition =
            mbv_player::transition::Transition::new(request_id, generation, start_slot);
        match ctx.owner.core.transitions.accept(transition) {
            mbv_player::transition::DispatchDecision::DispatchNow(t) => {
                let resume_ticks = mbv_player::resume_ticks_for_replace_start(
                    &ctx.owner.core.queue,
                    start_slot,
                    start_position_secs,
                )
                .unwrap_or(0);
                crate::cast::dispatch_cast_load(
                    &mut DaemonOwnerContext {
                        player: ctx.player,
                        client: ctx.client,
                        owner: &mut *ctx.owner,
                        shared_queue: ctx.shared_queue,
                        ctrl_clients: ctx.ctrl_clients,
                        merged_tx: ctx.merged_tx,
                        audiobookshelf: ctx.audiobookshelf,
                        subsonic: ctx.subsonic,
                    },
                    t,
                    resume_ticks,
                    Some(ctx.client_id),
                );
            }
            // Nothing can be in flight here: the replacement reset the
            // transitions above.
            mbv_player::transition::DispatchDecision::Queued { .. } => {
                tracing::warn!(name: "daemon.cast_queue_replace.no_start_slot", target: "daemon", "the replaced queue's transition was queued behind another; nothing was loaded");
            }
        }
        // The replacement installs a new lineage before the observation
        // clear, mirroring the local path below and
        // `play_resolved_items`'s Cast branch.
        // Publish the cleared observation so the shared snapshot and the
        // broadcast below agree (the local path publishes after its cold start).
        ctx.owner.core.note_observed_active_slot(None);
        ctx.shared_queue.publish_observed(&ctx.owner.core);
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            &ctx.owner.core.queue,
            &ctx.owner.core.source,
            &ctx.owner.core.transitions,
            except_op_client,
        );
        return;
    }
    if matches!(
        ctx.owner.output,
        crate::cast::PlaybackOutput::EmbySession(_)
    ) {
        replace_on_emby_session(ctx, except_op_client, start_position_secs);
        return;
    }
    submit_queue_slots_for_replace(
        ctx.player,
        ctx.owner.core.queue.slot_pairs(),
        next_cursor,
        start_position_secs,
        ctx.client,
    );
    // The replacement installs a new lineage before the observation clear.
    ctx.owner.core.note_observed_active_slot(None);
    ctx.shared_queue.publish_observed(&ctx.owner.core);
    // Publish after the submit, not before: the snapshot resolves its
    // active slot from the queue marker only while the player reports
    // active, and a cold-start submit is what flips that flag and seeds
    // the start item. Broadcasting first handed clients a new queue
    // with no active slot, so their now-playing projection fell back to
    // a stale `current_idx` and showed the queue's first row until the
    // next broadcast — the wrong-track flash this change removes.
    // Reborrowing `ctx.owner.core` here (rather than the handler's earlier
    // destructured fields) is what lets the publish follow the submit.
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

/// Begins playback on an Emby Session output after a queue replacement
/// (emby-session-owner-output design D7): only the start slot's item is
/// admitted and loaded onto the Session — never the whole queue — and the
/// replace registers the in-flight transition under an owner-minted
/// identity, so an observation that shows the loaded item settles it and a
/// rejected item expires and reports it to the replacing Client. The local
/// run is never started.
fn replace_on_emby_session(
    ctx: &mut CtrlContext<'_>,
    except_op_client: Option<CtrlClientId>,
    start_position_secs: Option<f64>,
) {
    let Some(start_slot) = ctx.owner.core.queue.active_slot_id() else {
        tracing::warn!(name: "daemon.emby_session_queue_replace.no_start_slot", target: "daemon", "the replaced queue has no start slot; nothing was loaded");
        return;
    };
    let (request_id, generation) = ctx.owner.core.transitions.mint_local_id();
    let transition = mbv_player::transition::Transition::new(request_id, generation, start_slot);
    let resume_ticks = mbv_player::resume_ticks_for_replace_start(
        &ctx.owner.core.queue,
        start_slot,
        start_position_secs,
    )
    .unwrap_or(0);
    crate::emby_session::dispatch_accepted(
        &mut DaemonOwnerContext {
            player: ctx.player,
            client: ctx.client,
            owner: &mut *ctx.owner,
            shared_queue: ctx.shared_queue,
            ctrl_clients: ctx.ctrl_clients,
            merged_tx: ctx.merged_tx,
            audiobookshelf: ctx.audiobookshelf,
            subsonic: ctx.subsonic,
        },
        transition,
        resume_ticks,
        Some(ctx.client_id),
    );
    // The replacement installs a new lineage before the observation clear,
    // mirroring the local path and `play_resolved_items`'s remote branches.
    // Publish the cleared observation so the shared snapshot and the
    // broadcast below agree (the local path publishes after its cold start).
    ctx.owner.core.note_observed_active_slot(None);
    ctx.shared_queue.publish_observed(&ctx.owner.core);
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

fn append_index(
    ctx: &CtrlContext<'_>,
    lineage: mbv_queue::QueueLineage,
    before: Option<u64>,
) -> Option<usize> {
    before.map_or_else(
        || Some(ctx.owner.core.queue.len()),
        |raw_slot_id| {
            let slot_id = QueueSlotId::from_raw(raw_slot_id);
            ctx.owner.core.queue.slot_index(slot_id).or_else(|| {
                reject_command(
                    &ctx.rejection_context(lineage),
                    "slot not found; append anchor is stale",
                );
                None
            })
        },
    )
}

fn forward_queue_append(player: &Player, items: Vec<ExecSlot>, before: Option<u64>, index: usize) {
    let inserted_slot_ids: Vec<_> = items.iter().map(|slot| slot.slot_id).collect();
    player.send_command(PlayerCommand::QueueAppend { items });
    if before.is_some() {
        for (offset, slot_id) in inserted_slot_ids.into_iter().enumerate() {
            player.send_command(PlayerCommand::QueueMove(slot_id, index + offset));
        }
    }
}

/// `CtrlCmd::UnifiedQueueAppend`: append item-generic values to the tail of
/// the queue.
/// Admit a queue-append's items against the transport, daemon, and audio-only
/// gates. `None` means a gate rejected the append, and the rejection was sent.
/// The accepted items come with the credential set the edit stages (design D3
/// steps 3 and 4).
fn admit_append_items(
    ctx: &CtrlContext<'_>,
    mut items: Vec<QueueItem>,
    lineage: mbv_queue::QueueLineage,
    credentials: &[mbv_ctrl::QueueCredential],
) -> Option<(Vec<QueueItem>, crate::QueueCredentials)> {
    let reject = |reason: &str| reject_command(&ctx.rejection_context(lineage), reason);
    let queue_transport = {
        let clients = ctx.ctrl_clients.lock().unwrap();
        clients.queue_transport(ctx.client_id)
    };
    if let Some(reason) = abs_queue_transport_rejection(&items, queue_transport)
        .or_else(|| twitch_queue_transport_rejection(&items, queue_transport))
        .or_else(|| subsonic_queue_transport_rejection(&items, queue_transport))
    {
        reject(&reason);
        return None;
    }
    // An append merges its credentials into the set the queue holds: the same
    // account refreshes the secret, and another account rejects the whole edit
    // (design D2, D3 step 3).
    let candidate = match crate::candidate_credentials(
        ctx.role,
        &ctx.owner.queue_credentials,
        credentials,
        crate::CredentialEdit::Append,
    ) {
        Ok(candidate) => candidate,
        Err(reason) => {
            reject(&reason);
            return None;
        }
    };
    if let Some(reason) = crate::missing_credential_reason(ctx.role, &candidate, &items) {
        reject(&reason);
        return None;
    }
    items.retain(|item| daemon_admits(item, ctx.admission_for(&candidate)));
    if items.is_empty() {
        reject("Playback owner rejected the queue append");
        return None;
    }
    // Audio-only admission: reject if any appended item is non-audio.
    if let Some(reason) = audio_only_rejection(ctx.audio_only, &items) {
        reject(&reason);
        return None;
    }
    Some((items, candidate))
}

pub(super) fn handle_queue_append(
    ctx: &mut CtrlContext<'_>,
    lineage: mbv_queue::QueueLineage,
    items: Vec<QueueItem>,
    before: Option<u64>,
    named: Option<NamedQueueId>,
    credentials: &[mbv_ctrl::QueueCredential],
) {
    // An append to a resting queue is admitted on the same terms as one to the
    // current queue and lands in the store, with no output projection
    // (gui-named-queues design D5).
    let ControlFlow::Continue(resting) = named_queue::edit_target(ctx, named) else {
        return;
    };
    if let Some(index) = resting {
        if let Some((items, _candidate)) = admit_append_items(ctx, items, lineage, credentials) {
            named_queue::append(ctx, index, items, before);
        }
        return;
    }
    let except_op_client = ctx.except_op_client();
    if items.is_empty() {
        return;
    }
    let Some(index) = append_index(ctx, lineage, before) else {
        return;
    };
    let Some((items, candidate)) = admit_append_items(ctx, items, lineage, credentials) else {
        return;
    };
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
    // Allocate the owner slot ids once, in the daemon's canonical
    // queue, and hand the same ids to the Playback run.
    let items_for_player: Vec<ExecSlot> = items
        .into_iter()
        .enumerate()
        .map(|(offset, item)| {
            let slot_id = queue.insert(index + offset, item.clone());
            ExecSlot { slot_id, item }
        })
        .collect();
    broadcast_queue_state(
        ctx.ctrl_clients,
        ctx.player,
        ctx.shared_queue,
        queue,
        source,
        transitions,
        except_op_client,
    );
    // Append to the player's queue rather than replacing the whole queue.
    // A following move keeps the run's order aligned with canonical inserts.
    forward_queue_append(ctx.player, items_for_player, before, index);
    install_candidate_credentials(ctx, candidate);
}
