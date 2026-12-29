use super::core::DaemonEvent;
use super::{
    AuthorityHolder, ClientRegistry, CtrlClientId, CtrlSender, CtrlTransport, DaemonOwnerContext,
    DaemonPlayerOwner, SharedQueueState, audio_only_rejection, dispatch_slot_jump,
    reset_slot_jumps, send_to, submit_queue_slots_for_replace,
};
use mbv_ctrl::player::PlayerCommand;
use mbv_ctrl::{
    CtrlCmd, CtrlEvent, PlaybackGeneration, PlaybackRequestId, QueueOpId, QueueOpOutcome,
};
use mbv_emby::EmbyClient;
use mbv_emby_model::EmbyItem;
use mbv_player::{Player, PlayerOwnerState};
use mbv_queue::ExecSlot;
use mbv_queue::QueueSlotId;
use mbv_queue::{PlaybackQueue, QueueItem};
use std::sync::{Arc, Mutex, mpsc};

use super::control_queue::{
    DaemonAdmission, OwnerServices, abs_queue_transport_rejection, admit_queue_items,
    admit_queue_slots, broadcast_queue_state, daemon_admits, filesystem_queue_transport_rejection,
    missing_service_reason, project_queue_state, subsonic_queue_transport_rejection,
    twitch_queue_transport_rejection, unified_queue_state_for_peer,
};
use crate::window_video::WindowVideoCoreOutcome;

mod named_queue;
mod playback;
mod queue_edit;
mod queue_setup;

/// Whether the Emby service is configured: the client holds a token. The one
/// predicate every queue-entry admission site reads (emby-session-owner-output
/// design D7): the ctrl dispatcher derives it per command, and the queue-end
/// adoption reads it at its lookup result. Derived per use instead of stored:
/// only the event-loop thread mutates the client token, so the value is
/// stable for the duration of one dispatched command.
pub(crate) fn has_emby(client: &Arc<Mutex<EmbyClient>>) -> bool {
    !client.lock().unwrap().token.is_empty()
}

pub(crate) fn intent_span(
    client_id: CtrlClientId,
    request_id: PlaybackRequestId,
    generation: PlaybackGeneration,
) -> tracing::Span {
    tracing::info_span!(
        target: "ctrl",
        "ctrl.intent",
        client = %client_id,
        request = %request_id,
        generation = generation,
    )
}

pub(crate) use playback::play_resolved_items;
pub(crate) use queue_setup::start_queue_enrichment;

/// Mints the next queue lineage into `SharedQueueState.lineage`, the single
/// source of truth for queue lineage (needed by other threads that seed
/// newly-connecting ctrl clients off `SharedQueueState`), and returns it.
fn mint_queue_lineage(shared_queue: &SharedQueueState) -> mbv_queue::QueueLineage {
    let mut lineage = shared_queue.lineage.lock().unwrap();
    lineage.0 = lineage
        .0
        .checked_add(1)
        .expect("owner queue lineage exhausted");
    *lineage
}

/// Everything a dispatched ctrl command needs. The event loop (and tests)
/// build one per command and pass it whole to `handle_ctrl_for_role`; the
/// per-command-family handlers below take `&mut CtrlContext`, so no handler
/// repeats a long positional parameter list.
pub(super) struct CtrlContext<'a> {
    pub(super) reply_tx: &'a CtrlSender,
    pub(super) client_id: CtrlClientId,
    pub(super) client: &'a Arc<Mutex<EmbyClient>>,
    pub(super) player: &'a Player,
    pub(super) audio_only: bool,
    pub(super) owner: &'a mut DaemonPlayerOwner,
    pub(super) shared_queue: &'a SharedQueueState,
    pub(super) ctrl_clients: &'a ClientRegistry,
    pub(super) audiobookshelf: Option<&'a crate::AudiobookshelfOwnerContext>,
    /// Owner-local Subsonic state (add-subsonic-service design D10). It gates
    /// item admission only; `None` still leaves the `subsonic-queue`
    /// capability advertised.
    pub(super) subsonic: Option<&'a crate::SubsonicOwnerContext>,
    /// The Snapclient supervisor the Local role hosts (add-snapcast-service
    /// design D12); `None` on the packaged role and in direct-caller tests
    /// that never send `ApplySnapclientSetup`.
    pub(super) snapclient: Option<&'a dyn crate::snapclient::SnapclientControl>,
    pub(super) merged_tx: &'a mpsc::Sender<DaemonEvent>,
    pub(super) owner_settings: super::OwnerSettingsReader,
    pub(super) role: crate::DaemonRole,
    pub(super) op: std::cell::Cell<Option<QueueOpId>>,
}

impl CtrlContext<'_> {
    /// Whether the Emby service is configured.
    pub(crate) fn has_emby(&self) -> bool {
        crate::control::has_emby(self.client)
    }

    /// Every input `daemon_admits` reads for this command of the current queue
    /// (add-subsonic-service design D10): the audio-only rule, the Service
    /// capabilities the Owner holds, and this machine's own label.
    pub(super) fn admission(&self) -> DaemonAdmission {
        self.admission_for(&self.owner.queue_credentials)
    }

    /// Every input `daemon_admits` reads, with the Audiobookshelf and Subsonic
    /// capabilities taken from `credentials`. Both roles read Emby from the
    /// Emby runtime they hold: the Local role the one it installed, the
    /// packaged role the one its stored setup loads (design D4 of
    /// `mbvd-emby-stored-setup`). The queue credentials the edit stages feed
    /// only the other two kinds (design D4 of `mbvd-queue-credentials`). The
    /// machine label is this process's own, so a Filesystem track whose origin
    /// names it plays from disk and one from another machine needs its share
    /// (design D6 of `add-filesystem-service`).
    pub(super) fn admission_for(&self, credentials: &crate::QueueCredentials) -> DaemonAdmission {
        DaemonAdmission {
            audio_only: self.audio_only,
            this_machine: mbv_filesystem::this_machine(),
            services: match self.role {
                crate::DaemonRole::Local => OwnerServices {
                    emby: self.has_emby(),
                    audiobookshelf: self.audiobookshelf.is_some(),
                    subsonic: self.subsonic.is_some(),
                },
                crate::DaemonRole::Packaged => OwnerServices {
                    emby: self.has_emby(),
                    audiobookshelf: credentials.holds(mbv_queue::ServiceKind::Audiobookshelf),
                    subsonic: credentials.holds(mbv_queue::ServiceKind::Subsonic),
                },
            },
        }
    }

    /// Rejection context valid before any handler has taken mutable borrows
    /// of the owner's queue — used by the dispatcher's role gate. Handlers
    /// that reject mid-arm build a `RejectContext` literal instead, because
    /// their outstanding mutable borrows of the owner's queue would conflict
    /// with a whole-context shared borrow here.
    fn rejection_context(&self, lineage: mbv_queue::QueueLineage) -> RejectContext<'_> {
        RejectContext {
            reply_tx: self.reply_tx,
            ctrl_clients: self.ctrl_clients,
            client_id: self.client_id,
            player: self.player,
            queue: &self.owner.core.queue,
            source: &self.owner.core.source,
            lineage,
            start_slot: self.shared_queue.start_slot(),
            op: &self.op,
        }
    }

    pub(super) fn except_op_client(&self) -> Option<CtrlClientId> {
        self.op.get().map(|_| self.client_id)
    }
}

/// The reply and queue snapshot a command rejection needs. Passed whole to
/// `reject_command`; `queue`/`source` are borrowed per rejection because the
/// caller may hold mutable borrows of the owner's queue at that point, so
/// this struct cannot be pre-built from `CtrlContext`.
struct RejectContext<'a> {
    reply_tx: &'a CtrlSender,
    ctrl_clients: &'a ClientRegistry,
    client_id: CtrlClientId,
    player: &'a Player,
    queue: &'a PlaybackQueue,
    source: &'a mbv_queue::QueueSource,
    lineage: mbv_queue::QueueLineage,
    start_slot: Option<QueueSlotId>,
    op: &'a std::cell::Cell<Option<QueueOpId>>,
}

/// Sends a command rejection to the requesting client and re-publishes the
/// current queue snapshot so the rejected client's projection resyncs.
fn reject_command(ctx: &RejectContext<'_>, reason: &str) {
    let RejectContext {
        reply_tx,
        ctrl_clients,
        client_id,
        player,
        queue,
        source,
        lineage,
        start_slot,
        op,
    } = *ctx;
    if let Some(op) = op.take() {
        send_to(
            reply_tx,
            &CtrlEvent::QueueOpResult {
                op,
                outcome: QueueOpOutcome::Rejected(reason.to_string()),
            },
        );
        return;
    }
    send_to(reply_tx, &CtrlEvent::CommandRejected(reason.to_string()));
    let status = player.status.lock().unwrap().clone();
    let queue_transport = {
        let clients = ctrl_clients.lock().unwrap();
        clients.queue_transport(client_id)
    };
    send_to(
        reply_tx,
        &unified_queue_state_for_peer(
            None,
            &status,
            queue,
            source,
            lineage,
            queue.active_slot_id(),
            start_slot,
            None,
            None,
            queue_transport,
        ),
    );
}

/// Sends the rejection reply for a command whose owner-role gate
/// (`CtrlCmd::requires_owner`) failed. Reply shape/event and reason text are
/// kept per-command, matching what each arm sent before the gate moved here.
/// Matches `OwnerGateRejection` exhaustively: its variants are exactly the
/// gated commands, so there is no wildcard/unreachable arm to fall into.
fn send_role_gate_rejection(rejection: &mbv_ctrl::OwnerGateRejection, ctx: &RejectContext<'_>) {
    match rejection {
        mbv_ctrl::OwnerGateRejection::AdoptQueue => {
            reject_command(ctx, "Stay-alive owner queues cannot be adopted by Clients");
        }
        mbv_ctrl::OwnerGateRejection::QueueSourceUpdate => reject_command(
            ctx,
            "queue source updates are supported only by the Stay-alive owner",
        ),
        mbv_ctrl::OwnerGateRejection::NamedQueues => reject_command(
            ctx,
            "named queues are supported only by the Stay-alive owner",
        ),
        mbv_ctrl::OwnerGateRejection::SnapclientSetup => reject_command(
            ctx,
            "the Snapclient host is supported only by the Stay-alive owner",
        ),
        mbv_ctrl::OwnerGateRejection::WindowVideoRoute => reject_command(
            ctx,
            "the window video route is supported only by the Stay-alive owner",
        ),
        mbv_ctrl::OwnerGateRejection::SingleGuiWindow => reject_command(
            ctx,
            "a single GUI window is supported only by the Stay-alive owner",
        ),
        mbv_ctrl::OwnerGateRejection::OutputDevices => reject_command(
            ctx,
            "output devices are supported only by the Stay-alive owner",
        ),
    }
}

/// `RequestShutdown` pre-handling: validates the request, persists the queue,
/// and hands broadcast authority back to ctrl when a remote owner shuts down.
/// Returns `false` when the request was rejected; the caller then sends no
/// further reply.
fn prepare_shutdown(ctx: &CtrlContext<'_>) -> bool {
    tracing::info!(name: "daemon.shutdown_request.received", target: "daemon", client = %ctx.client_id, "shutdown request received");
    if (ctx.owner_settings)().stay_alive {
        tracing::info!(name: "daemon.shutdown_request.rejected", target: "daemon", "shutdown request rejected: daemon is in stay-alive mode");
        send_to(
            ctx.reply_tx,
            &CtrlEvent::ShutdownRejected {
                reason: "daemon is in stay-alive mode".to_string(),
            },
        );
        return false;
    }
    let is_local = ctx
        .ctrl_clients
        .lock()
        .unwrap()
        .is_local_client(ctx.client_id);
    if !is_local {
        send_to(
            ctx.reply_tx,
            &CtrlEvent::ShutdownRejected {
                reason: "lifecycle requests require local transport".to_string(),
            },
        );
        return false;
    }

    let player_status = ctx.player.status.lock().unwrap().clone();
    let queue_state = shutdown_queue_state(ctx, &player_status);
    if !persist_shutdown_queue(ctx, &queue_state) {
        return false;
    }

    let mut clients = ctx.ctrl_clients.lock().unwrap();
    if clients.authority == AuthorityHolder::EmbyRemote {
        clients.authority = AuthorityHolder::Ctrl;
    }
    true
}

/// The queue state a coordinated shutdown persists: the projected state, or a
/// previously persisted non-empty queue when a remote owner has nothing loaded.
fn shutdown_queue_state(
    ctx: &CtrlContext<'_>,
    player_status: &mbv_ctrl::player::PlayerStatus,
) -> mbv_queue::QueueState {
    let queue_state =
        project_queue_state(&ctx.owner.core.queue, &ctx.owner.core.source, player_status);

    if ctx.role != crate::DaemonRole::Local
        && queue_state.items.is_empty()
        && let Some(existing) = mbv_config::load_queue_state()
        && !existing.items.is_empty()
    {
        return existing;
    }
    queue_state
}

/// Persists the shutdown queue, rejecting the request when the save fails.
fn persist_shutdown_queue(ctx: &CtrlContext<'_>, queue_state: &mbv_queue::QueueState) -> bool {
    if let Err(e) = mbv_config::save_queue_state(queue_state) {
        tracing::error!(name: "daemon.shutdown_queue_persist.failed", target: "daemon", error = %e, "coordinated shutdown rejected: queue persistence failed");
        send_to(
            ctx.reply_tx,
            &CtrlEvent::ShutdownRejected {
                reason: format!("queue persistence failed: {e}"),
            },
        );
        return false;
    }
    true
}

/// `CtrlCmd::Stop`: stop playback and interrupt any in-flight or queued slot
/// jump — a stop makes every awaited transition identity unobservable. Shared
/// verbatim by the `Stop` command and `PlaybackIntentAction::Stop`.
fn handle_stop(ctx: &mut CtrlContext<'_>) {
    tracing::info!(name: "daemon.ctrl_stop.received", target: "daemon", client = %ctx.client_id, "ctrl stop received");
    // The active output's media stops (design D4, row 5.3): the local run on
    // Local, the receiver media and its loaded record on Cast. An explicit
    // stop acts on whatever output plays, foreign content included.
    crate::cast::stop_active_output(
        ctx.player,
        &mut ctx.owner.output,
        &ctx.owner.core.queue,
        ctx.ctrl_clients,
        crate::cast::StopScope::Everything,
    );
    let DaemonPlayerOwner {
        core: PlayerOwnerState { transitions, .. },
        queued_transition_origin,
        ..
    } = &mut *ctx.owner;
    reset_slot_jumps(transitions, queued_transition_origin);
}

pub(super) fn handle_ctrl_for_role(cmd: CtrlCmd, mut ctx: CtrlContext<'_>) {
    ctx.op.set(queue_op_id(&cmd));
    // `SharedQueueState.lineage` is the single source of truth (other
    // threads read it for cold ctrl-client snapshots); this is a
    // function-local snapshot so hot-path comparisons below don't
    // re-lock per read; `mint_queue_lineage` below writes the new value
    // straight to `shared_queue.lineage` for the next command's read.
    let queue_lineage = *ctx.shared_queue.lineage.lock().unwrap();
    match cmd.requires_owner() {
        mbv_ctrl::OwnerGate::OwnerOnly(rejection) if ctx.role != crate::DaemonRole::Local => {
            send_role_gate_rejection(&rejection, &ctx.rejection_context(queue_lineage));
            return;
        }
        mbv_ctrl::OwnerGate::NonOwnerOnly(rejection) if ctx.role == crate::DaemonRole::Local => {
            send_role_gate_rejection(&rejection, &ctx.rejection_context(queue_lineage));
            return;
        }
        _ => {}
    }
    if matches!(cmd, CtrlCmd::RequestShutdown) && !prepare_shutdown(&ctx) {
        return;
    }

    dispatch_ctrl_command(cmd, &mut ctx, queue_lineage);
    // A packaged replacement starts only after the event loop installed the
    // Service runtimes its credentials staged (design D3 step 5 of
    // `mbvd-queue-credentials`), so the loop finishes that command instead.
    if ctx.role == crate::DaemonRole::Packaged && ctx.owner.pending_replace_start.is_some() {
        return;
    }
    finish_queue_command(&mut ctx);
}

/// Finishes a dispatched queue command: run the start the handler deferred, then
/// answer the queue op the command carried. The answer comes second because it
/// carries the state the start left. The event loop finishes a packaged command
/// through this function once it installed the runtimes the edit staged.
pub(super) fn finish_queue_command(ctx: &mut CtrlContext<'_>) {
    let pending = ctx.owner.pending_replace_start.take();
    if let Some(pending) = pending {
        queue_setup::start_replaced_queue(
            ctx,
            pending.except_op_client,
            pending.next_cursor,
            pending.start_position_secs,
        );
    }
    // The packaged path builds a fresh context for the start, so the op it
    // answers comes from the pending start instead of this command's cell.
    let op = ctx
        .op
        .take()
        .or_else(|| pending.and_then(|pending| pending.op));
    if let Some(op) = op {
        answer_queue_op(ctx, op);
    }
}

fn queue_op_id(cmd: &CtrlCmd) -> Option<QueueOpId> {
    match cmd {
        CtrlCmd::UnifiedQueueReplace { op, .. }
        | CtrlCmd::UnifiedQueueAppend { op, .. }
        | CtrlCmd::UnifiedQueueRemoveSlot { op, .. }
        | CtrlCmd::UnifiedQueueRemoveSlots { op, .. }
        | CtrlCmd::UnifiedQueueMoveSlot { op, .. }
        | CtrlCmd::UnifiedQueueMoveSlots { op, .. }
        | CtrlCmd::UnifiedQueueShuffle { op, .. }
        | CtrlCmd::UnifiedQueuePlaySlot { op, .. }
        | CtrlCmd::UnifiedQueueSourceUpdate { op, .. } => *op,
        CtrlCmd::UnifiedQueueClearOp { op, .. }
        | CtrlCmd::UnifiedQueueRefresh { op }
        | CtrlCmd::UnifiedQueueApplyProgress { op, .. }
        // A Named-queue command always carries an `op`, and its handler
        // answers it with the queue the command made, renamed, closed, or
        // edited (gui-named-queues design D3, D5) — so the answer is not the
        // current queue's state the way an edit's answer is.
        | CtrlCmd::NamedQueueCreate { op }
        | CtrlCmd::NamedQueueRename { op, .. }
        | CtrlCmd::NamedQueueClose { op, .. }
        | CtrlCmd::NamedQueuePlay { op, .. } => Some(*op),
        _ => None,
    }
}

fn answer_queue_op(ctx: &CtrlContext<'_>, op: QueueOpId) {
    let status = ctx.player.status.lock().unwrap().clone();
    let (in_flight, queued_latest) = ctx.owner.core.transitions.summaries();
    let queue_transport = {
        let clients = ctx.ctrl_clients.lock().unwrap();
        clients.queue_transport(ctx.client_id)
    };
    let event = unified_queue_state_for_peer(
        None,
        &status,
        &ctx.owner.core.queue,
        &ctx.owner.core.source,
        *ctx.shared_queue.lineage.lock().unwrap(),
        *ctx.shared_queue.observed_active_slot.lock().unwrap(),
        ctx.shared_queue.start_slot(),
        in_flight,
        queued_latest,
        queue_transport,
    );
    // The projection always builds a queue state. A different event is a
    // projection bug: report the op as rejected instead of killing the
    // daemon. The edit above has already applied by the time this reply
    // is built, so the reason text reports the defect; it is not a
    // refusal of the op, and a client that resends on it would
    // double-apply.
    let CtrlEvent::UnifiedQueueState(state) = event else {
        tracing::error!(
            name = "daemon.queue_op.projection_mismatch",
            target = "daemon",
            "queue projection returned a non-queue event"
        );
        send_to(
            ctx.reply_tx,
            &CtrlEvent::QueueOpResult {
                op,
                outcome: QueueOpOutcome::Rejected(
                    "queue projection returned no queue state".to_string(),
                ),
            },
        );
        return;
    };
    send_to(
        ctx.reply_tx,
        &CtrlEvent::QueueOpResult {
            op,
            outcome: QueueOpOutcome::Applied(Box::new(state)),
        },
    );
}

fn dispatch_ctrl_command(
    cmd: CtrlCmd,
    ctx: &mut CtrlContext<'_>,
    queue_lineage: mbv_queue::QueueLineage,
) {
    match cmd {
        CtrlCmd::Hello(_) => log_unexpected_hello_after_negotiation(),
        CtrlCmd::UnifiedAdoptQueue {
            items,
            cursor,
            source: new_source,
        } => queue_setup::handle_adopt_queue(ctx, queue_lineage, items, cursor, new_source),
        CtrlCmd::PlayerCmd(pc) => route_player_command(ctx, pc),
        CtrlCmd::Stop => handle_stop(ctx),
        CtrlCmd::PlaybackIntent(intent) => playback::handle_playback_intent(ctx, intent),
        CtrlCmd::RequestShutdown => {
            send_to(ctx.reply_tx, &CtrlEvent::ShutdownAccepted);
            let _ = ctx.merged_tx.send(DaemonEvent::Shutdown);
        }
        // `ApplyServiceSetup` runs on the packaged daemon's owner-admin
        // path. `ReportPinnedWindow` is recorded by the event loop before
        // this dispatcher (`control_events::handle_ctrl_event`, add-gui-pin-window
        // D12); a direct caller has no registry to record it in, so it is a no-op here.
        CtrlCmd::ApplyServiceSetup { .. } | CtrlCmd::ReportPinnedWindow { .. } => {}
        // A follow report changes which Player owner this Owner publishes
        // from, not its queue, and only a local connection may send one: the
        // event loop hands it to the Owner's follow hook (design D3, D5).
        CtrlCmd::FollowRemoteOwner { .. } => log_follow_outside_loop(),
        // The Local Owner's host sits on the event loop, so the two commands
        // are checked against the peer's `output-devices` capability here and
        // handed to the loop as one event (output-priority design D1, D6).
        CtrlCmd::ChooseOutputDevice { sink_name } => {
            crate::output_devices_control::choose_output_device(ctx, sink_name);
        }
        CtrlCmd::ApplyOutputPriority => {
            crate::output_devices_control::apply_output_priority(ctx);
        }
        CtrlCmd::ApplySnapclientSetup { revision } => {
            crate::snapclient::handle_apply_snapclient_setup(ctx, revision);
        }
        // The event loop consumes these before this dispatcher (task 3.5,
        // cast-owner-output task 3.2); each helper says why it is a no-op here.
        CtrlCmd::RunOwnerAction(_) => log_owner_action_outside_loop(),
        CtrlCmd::SelectPlaybackOutput(_) | CtrlCmd::SwitchPlaybackOutput(_) => {
            log_output_selection_outside_loop();
        }
        CtrlCmd::WindowVideoRouteSwitch { .. } => log_window_video_route_switch_outside_loop(),
        // The window video route (add-gui-inline-video design D5, D6): the
        // latest offer holds the route, a withdrawal clears it, the Player's
        // next video run starts on whatever the registry holds, and the holder's
        // reply reaches the run start waiting for it.
        CtrlCmd::WindowVideoRouteOffer => {
            let mut clients = ctx.ctrl_clients.lock().unwrap();
            clients.set_window_video_route(ctx.client_id);
            crate::window_video::sync_player_route(&clients, ctx.player);
        }
        CtrlCmd::WindowVideoRouteWithdraw => {
            let mut clients = ctx.ctrl_clients.lock().unwrap();
            clients.clear_window_video_route(ctx.client_id);
            crate::window_video::sync_player_route(&clients, ctx.player);
        }
        CtrlCmd::WindowVideoCoreReady { run } => {
            complete_window_video_core(ctx, run, WindowVideoCoreOutcome::Ready);
        }
        CtrlCmd::WindowVideoCoreFailed { run, reason } => {
            complete_window_video_core(ctx, run, WindowVideoCoreOutcome::Failed { reason });
        }
        // A launch asks the Owner to bring the attached GUI window forward
        // instead of opening a second one (add-gui-inline-video design D18).
        // With none attached the launch opens its own window.
        CtrlCmd::FocusGuiWindow {
            activation_token,
            pin,
        } => {
            let focused = ctx
                .ctrl_clients
                .lock()
                .unwrap()
                .focus_gui_window(activation_token, pin);
            let reply = if focused {
                CtrlEvent::GuiWindowFocused
            } else {
                CtrlEvent::NoGuiWindow
            };
            send_to(ctx.reply_tx, &reply);
        }
        cmd @ (CtrlCmd::NamedQueueCreate { .. }
        | CtrlCmd::NamedQueueRename { .. }
        | CtrlCmd::NamedQueueClose { .. }
        | CtrlCmd::NamedQueuePlay { .. }
        | CtrlCmd::NamedQueueShow { .. }) => dispatch_named_queue_command(cmd, ctx),
        CtrlCmd::UnifiedQueueSourceUpdate {
            source: new_source,
            lineage: cmd_lineage,
            queue,
            ..
        } => queue_setup::handle_queue_source_update(
            ctx,
            queue_lineage,
            new_source,
            cmd_lineage,
            queue,
        ),
        cmd @ (CtrlCmd::UnifiedQueueReplace { .. }
        | CtrlCmd::UnifiedQueueAppend { .. }
        | CtrlCmd::UnifiedQueueRefresh { .. }
        | CtrlCmd::UnifiedQueueRemoveSlot { .. }
        | CtrlCmd::UnifiedQueueRemoveSlots { .. }
        | CtrlCmd::UnifiedQueueMoveSlot { .. }
        | CtrlCmd::UnifiedQueueMoveSlots { .. }
        | CtrlCmd::UnifiedQueueShuffle { .. }
        | CtrlCmd::UnifiedQueuePlaySlot { .. }
        | CtrlCmd::UnifiedQueueClear
        | CtrlCmd::UnifiedQueueClearOp { .. }
        | CtrlCmd::UnifiedQueueApplyProgress { .. }) => {
            dispatch_unified_queue_command(cmd, ctx, queue_lineage);
        }
    }
}

/// Dispatches one unified queue command. The caller hands this function those
/// twelve variants only, so the fallthrough arm is unreachable: a new unified
/// queue command first needs an arm here and in the dispatcher's own list,
/// which is where the compiler stops it.
fn dispatch_unified_queue_command(
    cmd: CtrlCmd,
    ctx: &mut CtrlContext<'_>,
    queue_lineage: mbv_queue::QueueLineage,
) {
    match cmd {
        CtrlCmd::UnifiedQueueReplace {
            items,
            slots,
            start_idx,
            source: new_source,
            start_position_secs,
            queue,
            credentials,
            ..
        } => queue_setup::handle_queue_replace(
            ctx,
            queue_lineage,
            items,
            slots,
            start_idx,
            start_position_secs,
            new_source,
            queue,
            &credentials,
        ),
        CtrlCmd::UnifiedQueueAppend {
            items,
            before,
            queue,
            credentials,
            ..
        } => {
            queue_setup::handle_queue_append(
                ctx,
                queue_lineage,
                items,
                before,
                queue,
                &credentials,
            );
        }
        CtrlCmd::UnifiedQueueRefresh { .. } => queue_setup::handle_queue_refresh(ctx),
        CtrlCmd::UnifiedQueueRemoveSlot { slot_id, queue, .. } => {
            queue_edit::handle_queue_remove_slot(ctx, queue_lineage, slot_id, queue);
        }
        CtrlCmd::UnifiedQueueRemoveSlots {
            slot_ids, queue, ..
        } => {
            queue_edit::handle_queue_remove_slots(ctx, slot_ids, queue);
        }
        CtrlCmd::UnifiedQueueMoveSlot {
            slot_id,
            to_index,
            queue,
            ..
        } => {
            queue_edit::handle_queue_move_slot(ctx, queue_lineage, slot_id, to_index, queue);
        }
        CtrlCmd::UnifiedQueueShuffle { queue, .. } => {
            queue_edit::handle_queue_shuffle(ctx, queue);
        }
        CtrlCmd::UnifiedQueueMoveSlots { runs, queue, .. } => {
            queue_edit::handle_queue_move_slots(ctx, queue_lineage, &runs, queue);
        }
        CtrlCmd::UnifiedQueuePlaySlot { slot_id, queue, .. } => {
            queue_edit::handle_queue_play_slot(ctx, queue_lineage, slot_id, queue);
        }
        CtrlCmd::UnifiedQueueClear => queue_edit::handle_queue_clear(ctx, None),
        CtrlCmd::UnifiedQueueClearOp { queue, .. } => queue_edit::handle_queue_clear(ctx, queue),
        CtrlCmd::UnifiedQueueApplyProgress { updates, .. } => {
            queue_edit::handle_queue_apply_progress(ctx, &updates);
        }
        _ => {}
    }
}

/// Dispatches one Named-queue command (gui-named-queues design D3, D5). The
/// caller hands this function the five `NamedQueue*` variants only, so the
/// fallthrough arm is unreachable: a new Named-queue command first needs a
/// dispatcher arm, which is where the compiler stops it.
fn dispatch_named_queue_command(cmd: CtrlCmd, ctx: &mut CtrlContext<'_>) {
    match cmd {
        CtrlCmd::NamedQueueCreate { .. } => named_queue::handle_create(ctx),
        CtrlCmd::NamedQueueRename { queue, name, .. } => {
            named_queue::handle_rename(ctx, queue, &name);
        }
        CtrlCmd::NamedQueueClose { queue, .. } => named_queue::handle_close(ctx, queue),
        CtrlCmd::NamedQueuePlay { queue, slot, .. } => {
            named_queue::handle_play(ctx, queue, slot);
        }
        CtrlCmd::NamedQueueShow { queue } => named_queue::handle_show(ctx, queue),
        _ => {}
    }
}

/// Routes the window video route holder's reply to the run start waiting for
/// it (add-gui-inline-video design D3, D6). A reply from any other connection,
/// or for another run, changes nothing.
fn complete_window_video_core(ctx: &CtrlContext<'_>, run: u64, outcome: WindowVideoCoreOutcome) {
    ctx.ctrl_clients
        .lock()
        .unwrap()
        .complete_window_video_core(ctx.client_id, run, outcome);
}

/// Routes one player command from a peer to the active output. An
/// index-addressed `JumpTo` is a stale cross-version request and is rejected
/// visibly (design D6); every other command is the output's.
fn route_player_command(ctx: &mut CtrlContext<'_>, command: mbv_ctrl::WireCommand) {
    match command {
        mbv_ctrl::WireCommand::JumpTo(_) => reject_stale_index_jump(ctx),
        other => crate::cast::route_player_cmd(ctx, other),
    }
}

/// Rejects one stale index-addressed jump from a cross-version peer. Slot-id +
/// request-identity `JumpTo` is now the only jump path, so an ordinal index
/// carries no evidence about which slot was intended: it is rejected visibly
/// through the existing command-rejection path (design D6).
fn reject_stale_index_jump(ctx: &CtrlContext<'_>) {
    send_to(
        ctx.reply_tx,
        &CtrlEvent::CommandRejected(
            "index-addressed queue jump is no longer supported; use unified queue commands"
                .to_string(),
        ),
    );
}

/// Documented no-op: the event loop's owner-action handler takes
/// `RunOwnerAction`.
fn log_owner_action_outside_loop() {
    tracing::debug!(name: "daemon.ctrl_owner_action.ignored", target: "daemon", "ignoring RunOwnerAction outside the event-loop owner-action path");
}

/// Documented no-op: the Cast connector lives on the event loop, which
/// `CtrlContext` does not carry.
fn log_output_selection_outside_loop() {
    tracing::debug!(name: "daemon.ctrl_select_output.ignored", target: "daemon", "ignoring an output selection outside the event-loop selection path");
}

/// Documented no-op: a route switch hands an active run to another playback
/// host, so it needs the event loop's owner state, which `CtrlContext` does not
/// carry (change `toggle-video-in-window`, design D2).
fn log_window_video_route_switch_outside_loop() {
    tracing::debug!(name: "daemon.ctrl_window_video_route_switch.ignored", target: "daemon", "ignoring a window video route switch outside the event-loop hand-off path");
}

/// Documented no-op: a follow report reaches the Owner's follow hook, which
/// the event loop holds and `CtrlContext` does not carry (design D5).
fn log_follow_outside_loop() {
    tracing::debug!(name: "daemon.ctrl_follow_remote_owner.ignored", target: "daemon", "ignoring a follow report outside the event-loop follow path");
}

fn log_unexpected_hello_after_negotiation() {
    tracing::warn!(
        name: "daemon.ctrl_client_hello.unexpected",
        target: "daemon",
        "unexpected ctrl protocol hello after negotiation"
    );
}

pub(crate) fn owner_admin_transport_allowed(
    role: crate::DaemonRole,
    kind: mbv_queue::ServiceKind,
    transport: Option<CtrlTransport>,
) -> bool {
    let role_allowed = role == crate::DaemonRole::Packaged
        || matches!(
            kind,
            mbv_queue::ServiceKind::Audiobookshelf | mbv_queue::ServiceKind::Subsonic
        );
    role_allowed && transport == Some(CtrlTransport::Local)
}
