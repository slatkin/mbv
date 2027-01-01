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
    UnifiedQueueStateData,
};
use mbv_net::stream::SocketStream;

use crate::ClientHelloClaims;
use crate::RemoteEvent;

use crate::RemotePlayer;

mod disconnect;
mod endpoint;
mod events;
mod handshake;
mod owner_actions;

#[doc(inline)]
pub use endpoint::{DaemonEndpoint, resolve_library_route};

pub use owner_actions::{
    FocusGuiWindowOutcome, focus_local_gui_window, run_local_owner_action,
    signal_local_daemon_service_setup, signal_local_snapclient_setup,
};

use events::{EventSink, RemoteSink, apply_ctrl_event};
use handshake::{
    DAEMON_HANDSHAKE_HARD_BOUND, HandshakeRole, PLAYBACK_OUTPUT_SEED_READ_TIMEOUT, SeedLineRead,
    perform_handshake_with_role, read_playback_output_seed,
};

pub(crate) fn connect_endpoint(
    endpoint: &DaemonEndpoint,
    claims: &ClientHelloClaims,
) -> Result<(RemotePlayer, mpsc::Receiver<PlayerEvent>), crate::RemotePlayerError> {
    let stream = endpoint.connect_stream()?;
    tracing::info!(name: "remote.daemon_connection.started", target: "remote", endpoint = %endpoint, "connecting to daemon endpoint");
    connect_stream(stream, claims)
}

/// Connects to `endpoint` as a playback follower (design D9 of
/// `owner-publishes-remote-mpris`): the link a process opens to follow this
/// Player owner's playback, sending transport commands and receiving status and
/// queue state. Its hello claims no window and no launch token, so the Owner
/// holds no Client place for it.
pub(crate) fn connect_follower(
    endpoint: &DaemonEndpoint,
) -> Result<(RemotePlayer, mpsc::Receiver<PlayerEvent>), crate::RemotePlayerError> {
    let stream = endpoint.connect_stream()?;
    tracing::info!(name: "remote.daemon_connection.started", target: "remote", endpoint = %endpoint, "connecting to daemon endpoint as a playback follower");
    connect_stream_as(
        stream,
        HandshakeRole::Follower,
        &ClientHelloClaims::default(),
        PLAYBACK_OUTPUT_SEED_READ_TIMEOUT,
    )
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
    event_tx: EventSink,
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
    role: HandshakeRole,
    claims: ClientHelloClaims,
    seed_read_timeout: Duration,
) -> Result<HandshakeOutcome, crate::RemotePlayerError> {
    mbv_net::bounded::run_with_hard_bound_or_error(
        move || {
            let (mut reader, state_event, ctrl_compatibility, owner_build) =
                perform_handshake_with_role(
                    handshake_stream,
                    || Ok(mbv_config::load_or_create_control_credential()?),
                    role,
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
            //
            // Only a Client claims the capability, so only its connection is
            // ever seeded; another role's connect must not wait for a line the
            // Owner will not send (design D9 of `owner-publishes-remote-mpris`).
            let seed = if role.claims_playback_output()
                && ctrl_compatibility.supports(mbv_ctrl::CTRL_CAP_PLAYBACK_OUTPUT)
            {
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
    connect_stream_as(stream, HandshakeRole::Client, claims, seed_read_timeout)
}

/// [`connect_stream_with_seed_timeout`] with the handshake role as a parameter:
/// the playback follower opens the same kind of connection under
/// [`HandshakeRole::Follower`], whose hello claims `playback-follower`
/// (design D9 of `owner-publishes-remote-mpris`).
fn connect_stream_as(
    stream: SocketStream,
    role: HandshakeRole,
    claims: &ClientHelloClaims,
    seed_read_timeout: Duration,
) -> Result<(RemotePlayer, mpsc::Receiver<PlayerEvent>), crate::RemotePlayerError> {
    let (sink, event_rx) = channel_sink();
    let player = connect_stream_with_sink(stream, role, claims, seed_read_timeout, sink)?;
    Ok((player, event_rx))
}

/// A sink that forwards each `PlayerEvent` to a channel and drops
/// `StatusUpdated`. It is the form `connect_endpoint`, `connect_follower`, and
/// the test seams take.
fn channel_sink() -> (EventSink, mpsc::Receiver<PlayerEvent>) {
    let (event_tx, event_rx) = mpsc::channel::<PlayerEvent>();
    let sink = EventSink::new(move |event| match event {
        RemoteEvent::Player(player_event) => event_tx.send(player_event).is_ok(),
        RemoteEvent::StatusUpdated => true,
    });
    (sink, event_rx)
}

/// Builds the `RemotePlayer` over `stream`, delivering every reader-path event
/// to `event_tx`. Connect-time and disconnect-time events go through it too,
/// in the order the reader path produces them.
fn connect_stream_with_sink(
    stream: SocketStream,
    role: HandshakeRole,
    claims: &ClientHelloClaims,
    seed_read_timeout: Duration,
    event_tx: EventSink,
) -> Result<RemotePlayer, crate::RemotePlayerError> {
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
    } = run_bounded_handshake(stream.try_clone()?, role, claims.clone(), seed_read_timeout)?;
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

    Ok(RemotePlayer {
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
    })
}

/// Connects to `endpoint` as a control Client. Each reader-path event goes to
/// `emit`; a `false` return means the consumer has gone.
pub(crate) fn connect_endpoint_with_sink(
    endpoint: &DaemonEndpoint,
    claims: &ClientHelloClaims,
    emit: impl Fn(RemoteEvent) -> bool + Send + 'static,
) -> Result<RemotePlayer, crate::RemotePlayerError> {
    let stream = endpoint.connect_stream()?;
    tracing::info!(name: "remote.daemon_connection.started", target: "remote", endpoint = %endpoint, "connecting to daemon endpoint");
    connect_stream_with_sink(
        stream,
        HandshakeRole::Client,
        claims,
        PLAYBACK_OUTPUT_SEED_READ_TIMEOUT,
        EventSink::new(emit),
    )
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
        let _ = event_tx.send_player(PlayerEvent::DaemonShutdownAnnounced);
    } else if !window_refused && !disconnect_notified.swap(true, Ordering::SeqCst) {
        let _ = event_tx.send_player(PlayerEvent::RemoteDisconnected(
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
    event_tx: &impl RemoteSink,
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
    event_tx: &impl RemoteSink,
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
    event_tx: &impl RemoteSink,
) {
    while let Ok(cmd) = cmd_rx.recv() {
        let Ok(json) = serde_json::to_string(&cmd) else {
            continue;
        };
        if let Err(error) = writeln!(stream, "{json}") {
            tracing::warn!(name: "remote.daemon_command_write.failed", target: "remote", error = %error, "failed to write command to daemon");
            disconnected.store(true, Ordering::SeqCst);
            if !disconnect_notified.swap(true, Ordering::SeqCst) {
                let _ = event_tx.send_player(PlayerEvent::RemoteDisconnected(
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
    let (event_tx, event_rx) = mpsc::channel::<PlayerEvent>();
    let (player, peer) = connect_stub_daemon_pair_with_sink(move |event| match event {
        RemoteEvent::Player(player_event) => event_tx.send(player_event).is_ok(),
        RemoteEvent::StatusUpdated => true,
    })?;
    Ok((player, event_rx, peer))
}

/// [`connect_stub_daemon_pair`], but the connection delivers its events to
/// `emit`, as [`RemotePlayer::connect_endpoint_with_sink`] does.
///
/// # Panics
///
/// The spawned peer thread panics if `UnixStream::try_clone` fails on the
/// daemon end of the pair, if writing or reading the stub handshake hits an IO
/// error, or if the handshake events cannot be serialized to JSON.
#[cfg(any(test, feature = "test"))]
pub fn connect_stub_daemon_pair_with_sink(
    emit: impl Fn(RemoteEvent) -> bool + Send + 'static,
) -> Result<(RemotePlayer, std::thread::JoinHandle<()>), String> {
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
    let player = connect_stream_with_sink(
        SocketStream::Unix(client),
        HandshakeRole::Client,
        &crate::ClientHelloClaims {
            named_queues: false,
            window: crate::WindowClaims {
                pinned: false,
                video_route: false,
            },
            swap_token: None,
            ..crate::ClientHelloClaims::default()
        },
        PLAYBACK_OUTPUT_SEED_READ_TIMEOUT,
        EventSink::new(emit),
    )
    .map_err(|error| error.to_string())?;
    Ok((player, peer))
}
