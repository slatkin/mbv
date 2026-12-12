#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Read, Write};
#[cfg(any(test, feature = "test"))]
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

#[cfg(any(test, feature = "test"))]
use mbv_ctrl::CtrlHello;
use mbv_ctrl::player::{PlayerEvent, PlayerStatus};
use mbv_ctrl::{
    BuildInfo, CtrlCmd, CtrlCompatibility, CtrlEvent, DisconnectReason, PlaybackIntent,
    PlaybackIntentEvent, QueueOpId, QueueOpOutcome, UnifiedQueueStateData,
};
use mbv_net::stream::SocketStream;

use crate::ClientHelloClaims;

use crate::RemotePlayer;

mod endpoint;
mod handshake;
mod owner_actions;

#[doc(inline)]
pub use endpoint::{DaemonEndpoint, resolve_library_route};

pub use owner_actions::{
    FocusGuiWindowOutcome, focus_local_gui_window, run_local_owner_action,
    signal_local_daemon_service_setup, signal_local_snapclient_setup,
};

use handshake::{
    DAEMON_HANDSHAKE_HARD_BOUND, HandshakeRole, PLAYBACK_OUTPUT_SEED_READ_TIMEOUT, SeedLineRead,
    perform_handshake_with_role, read_playback_output_seed,
};

fn apply_ctrl_event(
    ev: CtrlEvent,
    status: &Arc<Mutex<PlayerStatus>>,
    unified_queue: &Arc<Mutex<Option<UnifiedQueueStateData>>>,
    event_tx: &mpsc::Sender<PlayerEvent>,
    pending_playback: &Arc<Mutex<HashMap<u64, PlaybackIntent>>>,
    notify: bool,
) {
    match ev {
        CtrlEvent::Hello(_) => {
            tracing::warn!(name: "remote.daemon_protocol_hello.unexpected", target: "remote", "unexpected daemon protocol hello after negotiation");
        }
        CtrlEvent::StatusOnly(s) => apply_status_only(s, status),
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
        // Shutdown replies are handled by RemotePlayer's request-completion path.
        CtrlEvent::ShutdownAccepted | CtrlEvent::ShutdownRejected { .. } => {}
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

fn send_if_notifying(notify: bool, event_tx: &mpsc::Sender<PlayerEvent>, event: PlayerEvent) {
    if notify {
        let _ = event_tx.send(event);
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

fn apply_status_only(s: PlayerStatus, status: &Arc<Mutex<PlayerStatus>>) {
    let mut current = status.lock().unwrap();
    let current_idx = current.current_idx;
    let queue_len = current.queue_len;
    *current = s;
    current.current_idx = current_idx;
    current.queue_len = queue_len;
}

fn apply_playback_intent_event(
    event: PlaybackIntentEvent,
    pending_playback: &Arc<Mutex<HashMap<u64, PlaybackIntent>>>,
    event_tx: &mpsc::Sender<PlayerEvent>,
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
    event_tx: &mpsc::Sender<PlayerEvent>,
    notify: bool,
) {
    if let mbv_ctrl::QueueOpOutcome::Applied(state) = &outcome {
        apply_unified_queue_state((**state).clone(), status, unified_queue, event_tx, notify);
    }
    send_if_notifying(notify, event_tx, PlayerEvent::QueueOpResult { op, outcome });
}

fn apply_player_event(
    event: PlayerEvent,
    status: &Arc<Mutex<PlayerStatus>>,
    event_tx: &mpsc::Sender<PlayerEvent>,
    notify: bool,
) {
    match &event {
        PlayerEvent::Stopped { .. } => status.lock().unwrap().active = false,
        // `TrackChanged` now names a `QueueSlotId`, not an ordinal; this read
        // loop has no queue to resolve it against. The forwarded event reaches
        // the Client, whose queue coordinates are replaced by the next unified
        // snapshot rather than merged from this event.
        PlayerEvent::PausedChanged(paused) => status.lock().unwrap().paused = *paused,
        _ => {}
    }
    send_if_notifying(notify, event_tx, event);
}

fn apply_disconnected_event(
    reason: DisconnectReason,
    event_tx: &mpsc::Sender<PlayerEvent>,
    notify: bool,
) {
    if !notify {
        return;
    }
    let msg = disconnect_reason_message(reason).to_string();
    match reason {
        DisconnectReason::TakenOverByEmbyRemote => {
            let _ = event_tx.send(PlayerEvent::EmbyAuthorityTaken(msg));
        }
        // Handled by the reader thread's end-of-loop logic below
        // (`is_structured_disconnect`), which sends
        // `PlayerEvent::DaemonShutdownAnnounced` once the connection closes.
        DisconnectReason::DaemonShutdown
        | DisconnectReason::ExclusiveOwner { .. }
        | DisconnectReason::OwnerShuttingDown => {}
        // The Owner refuses this second GUI window and closes the connection
        // (design D16): the run ends with no toast and no notification. The
        // window's own quit edge is the GUI Client's (add-gui-inline-video
        // task 11.2), so this read loop reports the refusal and nothing more —
        // and nothing follows it, see `RemoteLine::WindowRefused`.
        DisconnectReason::GuiWindowAlreadyOpen => {
            let _ = event_tx.send(PlayerEvent::GuiWindowAlreadyOpen);
        }
    }
}

fn disconnect_reason_message(reason: DisconnectReason) -> &'static str {
    match reason {
        DisconnectReason::TakenOverByEmbyRemote => {
            "Emby remote control took over — returned to local mode"
        }
        DisconnectReason::DaemonShutdown => "the daemon was stopped",
        DisconnectReason::ExclusiveOwner { .. } => "the owner already has a client",
        DisconnectReason::OwnerShuttingDown => "the owner is shutting down",
        DisconnectReason::GuiWindowAlreadyOpen => "another mbv window is already open",
    }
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
    event_tx: &mpsc::Sender<PlayerEvent>,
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
        let _ = event_tx.send(PlayerEvent::UnifiedQueueUpdated(Box::new(unified)));
    }
}

pub(crate) fn connect_endpoint(
    endpoint: &DaemonEndpoint,
    claims: &ClientHelloClaims,
) -> Result<(RemotePlayer, mpsc::Receiver<PlayerEvent>), crate::RemotePlayerError> {
    let stream = endpoint.connect_stream()?;
    tracing::info!(name: "remote.daemon_connection.started", target: "remote", endpoint = %endpoint, "connecting to daemon endpoint");
    connect_stream(stream, claims)
}

struct ReaderThreadState {
    status: Arc<Mutex<PlayerStatus>>,
    unified_queue: Arc<Mutex<Option<UnifiedQueueStateData>>>,
    playback_output: Arc<Mutex<Option<mbv_ctrl::OutputState>>>,
    pending_playback: Arc<Mutex<HashMap<u64, PlaybackIntent>>>,
    disconnected: Arc<AtomicBool>,
    disconnect_notified: Arc<AtomicBool>,
    shutdown_announced: Arc<AtomicBool>,
    shutdown_request: Arc<Mutex<Option<mpsc::Sender<crate::ShutdownResponse>>>>,
    event_tx: mpsc::Sender<PlayerEvent>,
}

/// Builds a `RemotePlayer` over an already-connected control stream.
///
/// Split out of `connect_endpoint` so tests can drive the swap/disconnect
/// bookkeeping over an in-memory `UnixStream` pair (`connect_stub_daemon_pair`)
/// instead of a real listener.
/// What the bounded client handshake hands back to `connect_stream`.
struct HandshakeOutcome {
    reader: BufReader<SocketStream>,
    state_event: CtrlEvent,
    ctrl_compatibility: CtrlCompatibility,
    owner_build: BuildInfo,
    seed: SeedLineRead,
}

/// Runs the client handshake — hello exchange, initial state, and the
/// tolerant playback-output seed read — on a worker thread bounded by
/// `DAEMON_HANDSHAKE_HARD_BOUND`, independent of
/// `endpoint::DAEMON_TCP_CONNECT_TIMEOUT` -- that only bounds the initial
/// TCP-level connect, not these blocking reads (issue #191 fix #5).
fn run_bounded_handshake(
    handshake_stream: SocketStream,
    claims: ClientHelloClaims,
    seed_read_timeout: Duration,
) -> Result<HandshakeOutcome, crate::RemotePlayerError> {
    mbv_net::bounded::run_with_hard_bound_or_error(
        move || {
            let (mut reader, state_event, ctrl_compatibility, owner_build) =
                perform_handshake_with_role(
                    handshake_stream,
                    || Ok(mbv_config::load_or_create_control_credential()?),
                    HandshakeRole::Client,
                    &claims,
                )?;
            // An Owner that advertises `playback-output` cold-seeds a
            // claiming Client with `CtrlEvent::PlaybackOutput` right after
            // the initial state, before its command loop (`core_ctrl_spawn`
            // order: state first, then the seed). Read that line here,
            // inside the handshake's hard bound, tolerantly: the read
            // carries its own short timeout, and an absent or late seed
            // just returns None and degrades to the reader-thread path —
            // the connect never fails or hangs on the seed.
            let seed = if ctrl_compatibility.supports(mbv_ctrl::CTRL_CAP_PLAYBACK_OUTPUT) {
                read_playback_output_seed(&mut reader, seed_read_timeout)
            } else {
                SeedLineRead::default()
            };
            Ok(HandshakeOutcome {
                reader,
                state_event,
                ctrl_compatibility,
                owner_build,
                seed,
            })
        },
        || {
            crate::RemotePlayerError::connection(format!(
                "timed out after {}s",
                DAEMON_HANDSHAKE_HARD_BOUND.as_secs()
            ))
        },
        DAEMON_HANDSHAKE_HARD_BOUND,
    )
}

fn connect_stream(
    stream: SocketStream,
    claims: &ClientHelloClaims,
) -> Result<(RemotePlayer, mpsc::Receiver<PlayerEvent>), crate::RemotePlayerError> {
    connect_stream_with_seed_timeout(stream, claims, PLAYBACK_OUTPUT_SEED_READ_TIMEOUT)
}

/// [`connect_stream`] with the seed-read deadline as a parameter, so a test
/// can bound the wait it needs instead of waiting the production deadline.
fn connect_stream_with_seed_timeout(
    stream: SocketStream,
    claims: &ClientHelloClaims,
    seed_read_timeout: Duration,
) -> Result<(RemotePlayer, mpsc::Receiver<PlayerEvent>), crate::RemotePlayerError> {
    // Kept aside for `disconnect()` (#233) -- taken before `stream` is
    // moved into the writer thread below.
    let disconnect_stream = stream.try_clone()?;

    let peer = correlation_peer(&stream);

    let status = Arc::new(Mutex::new(PlayerStatus::default()));
    let subtitle_prefs = Arc::new(Mutex::new(mbv_ctrl::player::SubtitlePrefs::default()));
    let unified_queue = Arc::new(Mutex::new(None));
    let playback_output: Arc<Mutex<Option<mbv_ctrl::OutputState>>> = Arc::new(Mutex::new(None));
    let disconnected = Arc::new(AtomicBool::new(false));
    let disconnect_notified = Arc::new(AtomicBool::new(false));
    let shutdown_announced = Arc::new(AtomicBool::new(false));
    let next_playback_id = Arc::new(std::sync::atomic::AtomicU64::new(1));
    let next_queue_op_id = Arc::new(std::sync::atomic::AtomicU64::new(1));
    let pending_playback = Arc::new(Mutex::new(HashMap::new()));
    let shutdown_request_tx: Arc<Mutex<Option<mpsc::Sender<crate::ShutdownResponse>>>> =
        Arc::new(Mutex::new(None));

    let (event_tx, event_rx) = mpsc::channel::<PlayerEvent>();
    let (cmd_tx, cmd_rx) = mpsc::channel::<CtrlCmd>();

    // The handshake (hello exchange + initial state + tolerant playback-
    // output seed read) runs bounded, on a worker thread — see
    // `run_bounded_handshake`. `stream` itself is kept untouched on that
    // thread for the writer thread spawned below; a clone goes to the
    // worker thread instead.
    let HandshakeOutcome {
        reader,
        state_event,
        ctrl_compatibility,
        owner_build,
        seed,
    } = run_bounded_handshake(stream.try_clone()?, claims.clone(), seed_read_timeout)?;
    let SeedLineRead {
        event: playback_output_seed,
        consumed: replayed_bytes,
    } = seed;
    tracing::info!(
        name: "ctrl.connection.established",
        target: "ctrl",
        peer = %peer,
        "ctrl connection established"
    );
    apply_ctrl_event(
        state_event,
        &status,
        &unified_queue,
        &event_tx,
        &pending_playback,
        false,
    );
    apply_playback_output_seed(
        playback_output_seed,
        &playback_output,
        &status,
        &unified_queue,
        &event_tx,
        &pending_playback,
    );

    // Reader thread: deserializes CtrlEvent lines from daemon

    // Reader thread: deserializes CtrlEvent lines from daemon
    let reader_state = ReaderThreadState {
        status: Arc::clone(&status),
        unified_queue: Arc::clone(&unified_queue),
        playback_output: Arc::clone(&playback_output),
        pending_playback: Arc::clone(&pending_playback),
        disconnected: Arc::clone(&disconnected),
        disconnect_notified: Arc::clone(&disconnect_notified),
        shutdown_announced: Arc::clone(&shutdown_announced),
        shutdown_request: Arc::clone(&shutdown_request_tx),
        event_tx: event_tx.clone(),
    };
    // The seed wait may have consumed bytes of a line that did not
    // complete in time. They are never lost: replay them ahead of the
    // live stream so the reader thread reads the whole line exactly as
    // the daemon sent it (`read_remote_events` takes any `BufRead`; an
    // empty replay cursor is a no-op prefix).
    let reader = Cursor::new(replayed_bytes).chain(reader);
    std::thread::spawn(move || read_remote_events(reader, reader_state));

    // Writer thread: serializes CtrlCmd to daemon
    let disconnected_w = Arc::clone(&disconnected);
    std::thread::spawn(move || {
        write_remote_commands(
            stream,
            &cmd_rx,
            &disconnected_w,
            &disconnect_notified,
            &event_tx,
        );
    });

    Ok((
        RemotePlayer {
            status,
            subtitle_prefs,
            unified_queue,
            playback_output,
            cmd_tx,
            disconnected,
            shutdown_announced,
            ctrl_compatibility,
            owner_build,
            control_stream: Arc::new(Mutex::new(Some(disconnect_stream))),
            next_playback_id,
            next_queue_op_id,
            pending_playback,
            shutdown_request_tx,
        },
        event_rx,
    ))
}

/// Correlation peer (D5 "Ctrl connections"): the owner joins its
/// `ctrl.client.connected` line to this side's
/// `ctrl.connection.established` line by an exact `peer=` match.
/// Unix endpoints peer by this process's pid; TCP endpoints by this side's
/// local `ip:port`, in the owner's format.
fn correlation_peer(stream: &SocketStream) -> String {
    match stream {
        SocketStream::Unix(_) => std::process::id().to_string(),
        SocketStream::Tcp(tcp) => tcp
            .local_addr()
            .map_or_else(|_| "unknown".to_string(), |addr| addr.to_string()),
    }
}

fn read_remote_events(reader: impl BufRead, state: ReaderThreadState) {
    let ReaderThreadState {
        status,
        unified_queue,
        playback_output,
        pending_playback,
        disconnected,
        disconnect_notified,
        shutdown_announced,
        shutdown_request,
        event_tx,
    } = state;
    let mut expected_disconnect = false;
    let mut window_refused = false;
    for line in reader.lines() {
        match line {
            Err(_) => break,
            Ok(l) if l.is_empty() => {}
            Ok(l) => match handle_remote_line(
                &l,
                &status,
                &unified_queue,
                &playback_output,
                &pending_playback,
                &shutdown_request,
                &event_tx,
            ) {
                RemoteLine::Open => {}
                RemoteLine::DaemonShutdown => expected_disconnect = true,
                RemoteLine::WindowRefused => window_refused = true,
            },
        }
    }
    disconnected.store(true, Ordering::SeqCst);
    pending_playback.lock().unwrap().clear();

    // Resolve any pending shutdown request with Disconnected.
    if let Some(tx) = shutdown_request.lock().unwrap().take() {
        let _ = tx.send(crate::ShutdownResponse::Disconnected);
    }

    tracing::info!(name: "remote.daemon_connection.ended", target: "remote", "daemon disconnected");
    if expected_disconnect {
        // An "expected"/structured disconnect (e.g. an Emby Remote
        // takeover, or a deliberate daemon shutdown) never sends a
        // Stopped PlayerEvent, so nothing else clears `status`.
        // Clear it here, at the source, so
        // every consumer of `status` (not just MPRIS's separate
        // `is_disconnected()` check in mbv-desktop::mpris) sees an
        // inactive/no-track player immediately rather than stale
        // "still playing" data.
        if let Ok(mut s) = status.lock() {
            s.active = false;
            s.paused = false;
            s.clear_current_item_metadata();
        }
        // `TakenOverByEmbyRemote` never reaches this branch (it does not
        // close the connection), so this structured disconnect is a
        // deliberate daemon shutdown.
        shutdown_announced.store(true, Ordering::SeqCst);
        let _ = event_tx.send(PlayerEvent::DaemonShutdownAnnounced);
    } else if !window_refused && !disconnect_notified.swap(true, Ordering::SeqCst) {
        let _ = event_tx.send(PlayerEvent::RemoteDisconnected(
            mbv_ctrl::player::CONNECTION_LOST_MESSAGE.to_string(),
        ));
    }
}

/// Retains the owner's playback output whenever a `PlaybackOutput` event
/// crosses this connection — from the handshake cold seed or the reader
/// thread — so the synchronous getter always reflects the last report.
/// Applies the handshake's cold-seed playback-output event, if one was
/// read: retains it on the connection synchronously — this is the state
/// control decisions can read before any drain — then forwards it as a
/// real `PlayerEvent` so the App's mirror receives it on the first drain,
/// exactly as it would have if the reader thread had carried it. `None`
/// (absent or late seed) is the pre-fix behavior: the reader thread owns
/// whatever comes.
fn apply_playback_output_seed(
    seed: Option<CtrlEvent>,
    playback_output: &Arc<Mutex<Option<mbv_ctrl::OutputState>>>,
    status: &Arc<Mutex<PlayerStatus>>,
    unified_queue: &Arc<Mutex<Option<UnifiedQueueStateData>>>,
    event_tx: &mpsc::Sender<PlayerEvent>,
    pending_playback: &Arc<Mutex<HashMap<u64, PlaybackIntent>>>,
) {
    let Some(seed) = seed else { return };
    retain_playback_output(&seed, playback_output);
    apply_ctrl_event(
        seed,
        status,
        unified_queue,
        event_tx,
        pending_playback,
        true,
    );
}

fn retain_playback_output(
    ev: &CtrlEvent,
    playback_output: &Arc<Mutex<Option<mbv_ctrl::OutputState>>>,
) {
    if let CtrlEvent::PlaybackOutput(state) = ev {
        *playback_output.lock().unwrap() = Some(state.clone());
    }
}

/// What one decoded daemon line says about the connection that carried it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RemoteLine {
    /// The connection stays open.
    Open,
    /// The line announced a deliberate daemon shutdown, which closes it
    /// (`DisconnectReason::DaemonShutdown`).
    DaemonShutdown,
    /// The line refused this second GUI window, which closes it with the
    /// refusal (`DisconnectReason::GuiWindowAlreadyOpen`, design D16). The
    /// refusal is the window's whole answer, so the closed connection adds no
    /// connection-lost event after it.
    WindowRefused,
}

/// Applies one decoded daemon line, and reports what it said about the
/// connection.
fn handle_remote_line(
    line: &str,
    status: &Arc<Mutex<PlayerStatus>>,
    unified_queue: &Arc<Mutex<Option<UnifiedQueueStateData>>>,
    playback_output: &Arc<Mutex<Option<mbv_ctrl::OutputState>>>,
    pending_playback: &Arc<Mutex<HashMap<u64, PlaybackIntent>>>,
    shutdown_request: &Arc<Mutex<Option<mpsc::Sender<crate::ShutdownResponse>>>>,
    event_tx: &mpsc::Sender<PlayerEvent>,
) -> RemoteLine {
    let Ok(ev) = serde_json::from_str::<CtrlEvent>(line) else {
        tracing::warn!(name: "remote.daemon_event_parse.failed", target: "remote", bytes = line.len(), "unrecognized event from daemon");
        return RemoteLine::Open;
    };

    // Handle shutdown request responses directly.
    match &ev {
        CtrlEvent::ShutdownAccepted => {
            if let Some(tx) = shutdown_request.lock().unwrap().take() {
                let _ = tx.send(crate::ShutdownResponse::Accepted);
            }
        }
        CtrlEvent::ShutdownRejected { reason } => {
            if let Some(tx) = shutdown_request.lock().unwrap().take() {
                let _ = tx.send(crate::ShutdownResponse::Rejected {
                    reason: reason.clone(),
                });
            }
        }
        _ => {}
    }

    // Under multi-connection (v5), `Disconnected { TakenOverByEmbyRemote }` is
    // a notification — the connection stays open. Only the reasons that close
    // the connection without a `Stopped` are reported. Exhaustive match ensures
    // new DisconnectReason variants are evaluated.
    let close = match &ev {
        CtrlEvent::Disconnected { reason } => match reason {
            DisconnectReason::DaemonShutdown => RemoteLine::DaemonShutdown,
            DisconnectReason::GuiWindowAlreadyOpen => RemoteLine::WindowRefused,
            DisconnectReason::TakenOverByEmbyRemote
            | DisconnectReason::ExclusiveOwner { .. }
            | DisconnectReason::OwnerShuttingDown => RemoteLine::Open,
        },
        _ => RemoteLine::Open,
    };
    retain_playback_output(&ev, playback_output);
    apply_ctrl_event(ev, status, unified_queue, event_tx, pending_playback, true);
    close
}

fn write_remote_commands(
    mut stream: SocketStream,
    cmd_rx: &mpsc::Receiver<CtrlCmd>,
    disconnected: &Arc<AtomicBool>,
    disconnect_notified: &Arc<AtomicBool>,
    event_tx: &mpsc::Sender<PlayerEvent>,
) {
    while let Ok(cmd) = cmd_rx.recv() {
        let Ok(json) = serde_json::to_string(&cmd) else {
            continue;
        };
        if let Err(error) = writeln!(stream, "{json}") {
            tracing::warn!(name: "remote.daemon_command_write.failed", target: "remote", error = %error, "failed to write command to daemon");
            disconnected.store(true, Ordering::SeqCst);
            if !disconnect_notified.swap(true, Ordering::SeqCst) {
                let _ = event_tx.send(PlayerEvent::RemoteDisconnected(
                    mbv_ctrl::player::CONNECTION_LOST_MESSAGE.to_string(),
                ));
            }
            break;
        }
    }
}

/// Test-support: connects a `RemotePlayer` over an in-memory `UnixStream`
/// pair whose peer completes the control handshake and then holds the socket
/// open. The returned join handle completes only once the peer observes EOF,
/// i.e. once `RemotePlayer::disconnect()` (or dropping the owner) shuts the
/// client end down -- the hermetic oracle for "the previous remote was
/// disconnected" without a listener or spawned product process.
///
/// # Panics
///
/// The spawned peer thread panics if `UnixStream::try_clone` fails on the
/// daemon end of the pair, if writing or reading the stub handshake hits an IO
/// error, or if the handshake events cannot be serialized to JSON. The
/// returned `Result` covers only the client end of the pair.
#[cfg(any(test, feature = "test"))]
pub fn connect_stub_daemon_pair() -> Result<
    (
        RemotePlayer,
        mpsc::Receiver<PlayerEvent>,
        std::thread::JoinHandle<()>,
    ),
    String,
> {
    let (client, daemon) = UnixStream::pair().map_err(|e| e.to_string())?;
    let peer = std::thread::spawn(move || {
        let mut writer = daemon.try_clone().unwrap();
        let mut reader = BufReader::new(daemon);
        let hello = serde_json::to_string(&CtrlEvent::Hello(CtrlHello::current())).unwrap();
        writeln!(writer, "{hello}").unwrap();
        let mut client_hello = String::new();
        reader.read_line(&mut client_hello).unwrap();
        let state = serde_json::to_string(&CtrlEvent::UnifiedQueueState(UnifiedQueueStateData {
            queue: None,
            start_slot: None,
            status: PlayerStatus::default(),
            slots: Vec::new(),
            active_slot: None,
            revision: 0,
            source: mbv_queue::QueueSource::Unknown,
            lineage: mbv_queue::QueueLineage::default(),
            in_flight_transition: None,
            queued_latest_transition: None,
        }))
        .unwrap();
        writeln!(writer, "{state}").unwrap();
        let mut buf = [0u8; 256];
        while let Ok(n) = reader.get_mut().read(&mut buf) {
            if n == 0 {
                break;
            }
        }
    });
    let (player, rx) = connect_stream(
        SocketStream::Unix(client),
        &crate::ClientHelloClaims {
            named_queues: false,
            pinned_window: false,
            window_video_route: false,
            swap_token: None,
            ..crate::ClientHelloClaims::default()
        },
    )
    .map_err(|error| error.to_string())?;
    Ok((player, rx, peer))
}
