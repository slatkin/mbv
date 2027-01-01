//! Applies each owner event (`CtrlEvent`) to this connection's mirror of the
//! owner's state, and forwards it to the Client as a `PlayerEvent` when the
//! caller asks for notifications.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};

use mbv_ctrl::player::{PlayerEvent, PlayerStatus};
use mbv_ctrl::{
    CtrlEvent, PlaybackIntent, PlaybackIntentEvent, QueueOpId, QueueOpOutcome,
    UnifiedQueueStateData,
};

use super::disconnect::apply_disconnected_event;
use crate::RemoteEvent;

/// Where the reader path delivers what it reads. Each method returns false
/// when the consumer has gone.
pub(super) trait RemoteSink {
    fn send_player(&self, event: PlayerEvent) -> bool;
    /// Announces a changed stored status. A channel has no form for it, so
    /// the channel sink drops it.
    fn status_updated(&self) -> bool;
}

/// A channel consumer (`connect_endpoint`, `connect_follower`, test seams).
impl RemoteSink for mpsc::Sender<PlayerEvent> {
    fn send_player(&self, event: PlayerEvent) -> bool {
        self.send(event).is_ok()
    }

    fn status_updated(&self) -> bool {
        true
    }
}

type Emitter = Box<dyn Fn(RemoteEvent) -> bool + Send>;

/// The emitter of `RemotePlayer::connect_endpoint_with_sink`. Clones share
/// one emitter; its lock is never held while the status lock is.
#[derive(Clone)]
pub(super) struct EventSink(Arc<Mutex<Emitter>>);

impl EventSink {
    pub(super) fn new(emit: impl Fn(RemoteEvent) -> bool + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Box::new(emit))))
    }

    fn emit(&self, event: RemoteEvent) -> bool {
        let emit = self.0.lock().unwrap();
        emit(event)
    }
}

impl RemoteSink for EventSink {
    fn send_player(&self, event: PlayerEvent) -> bool {
        self.emit(RemoteEvent::Player(event))
    }

    fn status_updated(&self) -> bool {
        self.emit(RemoteEvent::StatusUpdated)
    }
}

pub(super) fn apply_ctrl_event(
    ev: CtrlEvent,
    status: &Arc<Mutex<PlayerStatus>>,
    unified_queue: &Arc<Mutex<Option<UnifiedQueueStateData>>>,
    event_tx: &impl RemoteSink,
    pending_playback: &Arc<Mutex<HashMap<u64, PlaybackIntent>>>,
    notify: bool,
) {
    match ev {
        CtrlEvent::Hello(_) => {
            tracing::warn!(name: "remote.daemon_protocol_hello.unexpected", target: "remote", "unexpected daemon protocol hello after negotiation");
        }
        CtrlEvent::StatusOnly(s) => apply_status_only(s, status, event_tx, notify),
        CtrlEvent::Player(pe) => apply_player_event(pe, status, event_tx, notify),
        CtrlEvent::CommandRejected(reason) => {
            send_if_notifying(notify, event_tx, PlayerEvent::CommandRejected(reason));
        }
        CtrlEvent::PlaybackIntent(event) => {
            apply_playback_intent_event(event, pending_playback, event_tx, notify);
        }
        CtrlEvent::PipePlaybackStatus(status_event) => send_if_notifying(
            notify,
            event_tx,
            PlayerEvent::PipePlaybackStatus(status_event),
        ),
        CtrlEvent::QueueOpResult { op, outcome } => {
            apply_queue_op_result(op, outcome, status, unified_queue, event_tx, notify);
        }
        CtrlEvent::PlaybackOutput(state) => {
            send_if_notifying(notify, event_tx, PlayerEvent::PlaybackOutput(state));
        }
        // The Owner's output-device state reaches only a link that negotiated
        // `output-devices`. This read loop keeps no device state: the Client
        // core stores it and reads it for the Settings ranking card and the
        // Speaker dropdown (output-priority design D8, D9).
        CtrlEvent::OutputDevices(state) => {
            send_if_notifying(notify, event_tx, PlayerEvent::OutputDevices(state));
        }
        // Shutdown replies are handled by RemotePlayer's request-completion path.
        CtrlEvent::ShutdownAccepted | CtrlEvent::ShutdownRejected { .. } => {}
        // A share answer crosses to the request that asked for it.
        ev @ (CtrlEvent::FilesystemTracksShared { .. }
        | CtrlEvent::FilesystemShareRejected { .. }) => {
            forward_filesystem_share(ev, event_tx, notify);
        }
        // The pinned-window toggle is a neutral Client fact: this read loop keeps
        // no window state, so it forwards the event for the Client core to drain.
        CtrlEvent::TogglePinnedWindow => {
            send_if_notifying(notify, event_tx, PlayerEvent::TogglePinnedWindow);
        }
        CtrlEvent::SetPinnedWindow { pinned } => {
            send_if_notifying(notify, event_tx, PlayerEvent::SetPinnedWindow { pinned });
        }
        // The core request names the run this window must host. The read loop
        // keeps no route state: the Client core stores the request, and its
        // `Ready` / `Failed` reply crosses back as a `CtrlCmd`.
        CtrlEvent::WindowVideoCoreRequest {
            run,
            socket_path,
            options,
        } => send_if_notifying(
            notify,
            event_tx,
            PlayerEvent::WindowVideoCoreRequest {
                run,
                socket_path,
                options,
            },
        ),
        // The Owner withdrew the core request for `run` before this window
        // answered it, so no run will connect that core: the Client core stops
        // the window's video route instead of leaving the core and its render
        // thread with no owner (change `toggle-video-in-window`, review
        // finding 4).
        CtrlEvent::WindowVideoCoreStop { run } => {
            send_if_notifying(notify, event_tx, PlayerEvent::WindowVideoCoreStop { run });
        }
        // Owner-service reconciliation events travel on a Client connection
        // but this read loop keeps no service-setup state, so the event is a
        // documented no-op here, grouped with the other reply-only no-ops.
        CtrlEvent::ServiceSetupApplied { .. } | CtrlEvent::ServiceSetupRejected { .. } => {
            log_ignored_service_setup_event();
        }
        // Snapclient-setup answers travel on a dedicated service-setup admin
        // connection's reply path (`signal_local_snapclient_setup`), never
        // as state this read loop keeps — a documented no-op here, grouped
        // with the other reply-only no-ops like the service-setup answers.
        CtrlEvent::SnapclientSetupApplied { .. } | CtrlEvent::SnapclientSetupRejected { .. } => {
            log_ignored_snapclient_setup_event();
        }
        // Owner-action replies travel only on a dedicated owner-action
        // connection's reply path (tray-pin-swap task 4.5), never on a
        // Client connection.
        CtrlEvent::OwnerActionAccepted | CtrlEvent::OwnerActionRefused { .. } => {
            log_ignored_owner_action_reply();
        }
        // A launch's focus answer travels only on that launch's own
        // owner-action connection (`focus_local_gui_window`), never here.
        CtrlEvent::GuiWindowFocused | CtrlEvent::NoGuiWindow => {
            log_ignored_gui_window_reply();
        }
        // The Owner's request that this Client's window come forward reaches
        // only a Client advertising `single-gui-window`. This read loop keeps
        // no window state, so it forwards the request for the Client core to
        // drain and its window to act on (design D18, D19).
        CtrlEvent::FocusWindow { activation_token } => send_if_notifying(
            notify,
            event_tx,
            PlayerEvent::FocusWindow { activation_token },
        ),
        CtrlEvent::Disconnected { reason } => {
            apply_disconnected_event(reason, event_tx, notify);
        }
        CtrlEvent::UnifiedQueueState(unified) => {
            // Retain the canonical snapshot for TUI and reconnect paths.
            apply_unified_queue_state(unified, status, unified_queue, event_tx, notify);
        }
        CtrlEvent::AudiobookshelfProgress(event) => {
            // Dormant: forwarded for a future browse-reconciliation consumer.
            // Does not touch `status` or `unified_queue`.
            send_if_notifying(notify, event_tx, PlayerEvent::AudiobookshelfProgress(event));
        }
        CtrlEvent::AudiobookshelfBookProgress(event) => send_if_notifying(
            notify,
            event_tx,
            PlayerEvent::AudiobookshelfBookProgress(event),
        ),
        // Named-queue traffic is forwarded for the Client core's shown entry
        // (gui-named-queues design D7): the read loop keeps no queue list or
        // resting view, so the core adopts both. The queue list and a resting
        // queue's snapshot carry no playback status of their own, so neither
        // touches `status` or `unified_queue` here.
        CtrlEvent::NamedQueueList { queues, current } => send_if_notifying(
            notify,
            event_tx,
            PlayerEvent::NamedQueue(mbv_ctrl::NamedQueueEvent::List { queues, current }),
        ),
        CtrlEvent::NamedQueueSnapshot { queue, data } => send_if_notifying(
            notify,
            event_tx,
            PlayerEvent::NamedQueue(mbv_ctrl::NamedQueueEvent::Snapshot {
                queue,
                data: Box::new(data),
            }),
        ),
    }
}

/// Forward one Filesystem share answer to the request that asked for it: the
/// share pump waits for it on the link receiver, as the queue pump waits for a
/// queue answer (design D10 of `add-filesystem-service`). This read loop keeps
/// no share state, and neither shape's `Debug` form carries a token (design
/// D7).
fn forward_filesystem_share(ev: CtrlEvent, event_tx: &impl RemoteSink, notify: bool) {
    let event = match ev {
        CtrlEvent::FilesystemTracksShared { op, shares } => {
            PlayerEvent::FilesystemTracksShared { op, shares }
        }
        CtrlEvent::FilesystemShareRejected {
            op,
            library,
            path,
            reason,
        } => PlayerEvent::FilesystemShareRejected {
            op,
            library,
            path,
            reason,
        },
        _ => return,
    };
    send_if_notifying(notify, event_tx, event);
}

fn send_if_notifying(notify: bool, event_tx: &impl RemoteSink, event: PlayerEvent) {
    if notify {
        let _ = event_tx.send_player(event);
    }
}

/// Documented no-op for `CtrlEvent::OwnerActionAccepted`/`OwnerActionRefused`
/// (tray-pin-swap task 1.2): the replies travel only on a dedicated
/// owner-action connection's reply path (task 4.5), never on a Client
/// connection.
fn log_ignored_owner_action_reply() {
    tracing::debug!(name: "remote.owner_action_reply.ignored", target: "remote", "ignoring owner-action reply on a Client connection");
}

/// Documented no-op for `CtrlEvent::GuiWindowFocused`/`NoGuiWindow` (design
/// D17): the answer travels only on the launch's own owner-action connection.
fn log_ignored_gui_window_reply() {
    tracing::debug!(name: "remote.gui_window_reply.ignored", target: "remote", "ignoring a window focus answer on a Client connection");
}

fn log_ignored_service_setup_event() {
    tracing::debug!(name: "remote.service_reconciliation_event.ignored", target: "remote", "ignoring owner-service reconciliation event");
}

fn log_ignored_snapclient_setup_event() {
    tracing::debug!(name: "remote.snapclient_setup_event.ignored", target: "remote", "ignoring snapclient-setup answer event");
}

/// Stores `s` under the owner-confirmed `current_idx` and `queue_len`, which a
/// status broadcast does not carry. Emits `StatusUpdated` only when the stored
/// status changed: the Owner sends this on a timer even when nothing plays. The
/// compare runs after the restore, and the lock is released before the emit.
fn apply_status_only(
    s: PlayerStatus,
    status: &Arc<Mutex<PlayerStatus>>,
    event_tx: &impl RemoteSink,
    notify: bool,
) {
    let changed = {
        let mut current = status.lock().unwrap();
        let mut next = s;
        next.current_idx = current.current_idx;
        next.queue_len = current.queue_len;
        let changed = *current != next;
        *current = next;
        changed
    };
    if changed && notify {
        let _ = event_tx.status_updated();
    }
}

fn apply_playback_intent_event(
    event: PlaybackIntentEvent,
    pending_playback: &Arc<Mutex<HashMap<u64, PlaybackIntent>>>,
    event_tx: &impl RemoteSink,
    notify: bool,
) {
    // A coalesced request is terminal for that request identity too;
    // the canonical request remains tracked separately by the daemon.
    pending_playback.lock().unwrap().remove(&event.request_id);
    send_if_notifying(notify, event_tx, PlayerEvent::PlaybackIntent(event));
}

fn apply_queue_op_result(
    op: QueueOpId,
    outcome: QueueOpOutcome,
    status: &Arc<Mutex<PlayerStatus>>,
    unified_queue: &Arc<Mutex<Option<UnifiedQueueStateData>>>,
    event_tx: &impl RemoteSink,
    notify: bool,
) {
    if let mbv_ctrl::QueueOpOutcome::Applied(state) = &outcome {
        apply_unified_queue_state((**state).clone(), status, unified_queue, event_tx, notify);
    }
    send_if_notifying(notify, event_tx, PlayerEvent::QueueOpResult { op, outcome });
}

pub(super) fn apply_player_event(
    event: PlayerEvent,
    status: &Arc<Mutex<PlayerStatus>>,
    event_tx: &impl RemoteSink,
    notify: bool,
) {
    match &event {
        PlayerEvent::Stopped { .. } => status.lock().unwrap().active = false,
        // `TrackChanged` now names a `QueueSlotId`, not an ordinal; this read
        // loop has no queue to resolve it against. The forwarded event reaches
        // the Client, whose queue coordinates are replaced by the next unified
        // snapshot rather than merged from this event.
        PlayerEvent::PausedChanged(paused) => status.lock().unwrap().paused = *paused,
        // The pause's counterpart, so a mute change lands in this Client's
        // mirror of the owner's status as it happens rather than at the next
        // periodic broadcast (change `toggle-video-in-window`, PR 1139 review).
        PlayerEvent::MutedChanged(muted) => status.lock().unwrap().muted = *muted,
        _ => {}
    }
    send_if_notifying(notify, event_tx, event);
}

/// Applies a unified-queue state snapshot to the status and canonical queue,
/// and — when `notify` is true — emits a `PlayerEvent::UnifiedQueueUpdated` carrying
/// tagged queue, slot identity, active slot, and revision so the TUI can
/// reconstruct the canonical queue without decomposing it into Emby-only
/// shapes.
fn apply_unified_queue_state(
    mut unified: UnifiedQueueStateData,
    status: &Arc<Mutex<PlayerStatus>>,
    unified_queue: &Arc<Mutex<Option<UnifiedQueueStateData>>>,
    event_tx: &impl RemoteSink,
    notify: bool,
) {
    // Normalize the compatibility coordinates on the snapshot itself. Every
    // projection below, including the event sent to the Client, then observes
    // the same revision, slots, observed slot, and status.
    unified.status.queue_len = unified.slots.len();
    if let Some(active_index) = unified.active_slot.and_then(|slot_id| {
        unified
            .slots
            .iter()
            .position(|slot| slot.slot_id == slot_id)
    }) {
        unified.status.current_idx = active_index;
    }

    let next_status = unified.status.clone();

    *status.lock().unwrap() = next_status;
    *unified_queue.lock().unwrap() = Some(unified.clone());

    if notify {
        // Emit the full unified state so the TUI can reconstruct the
        // canonical queue (tagged QueueItems, slot identity, active slot,
        // revision) without losing Feed entries or canonical order.
        let _ = event_tx.send_player(PlayerEvent::UnifiedQueueUpdated(Box::new(unified)));
    }
}
