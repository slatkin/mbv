//! The Snapserver connection worker: a background thread that owns the
//! WebSocket to one Snapserver, performs the version handshake, reports the
//! ready state, and turns every later frame into a typed event. Outbound
//! requests and shutdown cross an mpsc channel; a lost connection is reported
//! and retried after a growing delay the wait watches the outbound channel
//! through.

use std::io::ErrorKind;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use tungstenite::Message;

use crate::error::SnapcastError;
use crate::inbound::{Inbound, parse_frame};
use crate::rpc::{RpcRequest, RpcRequests, batch};
use crate::state::SnapState;

mod handshake;

use handshake::{Socket, connect, set_read_timeout, set_write_timeout};

/// The RPC major version this build speaks. The Snapserver's JSON-RPC API is
/// stable within one major version; any other major version is refused.
pub const SUPPORTED_RPC_MAJOR: i64 = 23;

/// The read poll the steady-state loop reads with: short, so outbound frames
/// and shutdown are handled between reads.
const READ_POLL_TIMEOUT: Duration = Duration::from_millis(100);

/// The blocking write timeout on the TCP stream. A peer that stops reading
/// fills the socket's send buffer and wedges the worker inside its send —
/// with no timeout the wedge holds the thread and every later request
/// forever. With it the send fails, the read loop reports the connection
/// lost, and the existing worker-loss path reconnects. A healthy peer keeps
/// draining its socket, so its sends never wait the bound out.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a connected link may stay silent before the worker probes it
/// with a WebSocket ping. The Snapserver sends notifications only on
/// changes, so silence is normal and never reads as death on its own: the
/// probe asks for proof of life instead, and the watch's premise is that a
/// WebSocket peer is obliged to answer a ping with a pong (RFC 6455) — so
/// a compliant peer is never torn down for silence, and only a link that
/// answers no frame within [`LIVENESS_PROBE_TIMEOUT`] is torn down.
const LIVENESS_PROBE_AFTER: Duration = Duration::from_secs(30);

/// How long an open probe may go unanswered. A link that answers no frame
/// within it is half-open — the peer is gone without a close — and is
/// treated as lost, so the existing worker-loss path reports the loss and
/// reconnects instead of holding a dead connection ready. The bound rests
/// on the same premise as [`LIVENESS_PROBE_AFTER`]: a compliant peer
/// answers the probe (any received frame counts as the answer), so only a
/// peer that is gone without a close stays silent past it.
const LIVENESS_PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// The outbound queue's bound. The requests it carries are small and
/// per-slider coalescing keeps the steady-state traffic at one in-flight
/// request per key, so the bound is generous against any real burst while a
/// wedged or reconnecting worker can no longer grow it without end.
const OUTBOUND_QUEUE_BOUND: usize = 64;

/// One event the worker reports to its owner: the ready state after the
/// handshake, one parsed inbound message, or the loss of the connection.
#[derive(Debug, Clone, PartialEq)]
pub enum SnapcastEvent {
    /// The handshake completed: version accepted, `Server.GetStatus` answered,
    /// and the full server state is held.
    Ready(SnapState),
    /// One inbound message from the Snapserver, as [`parse_frame`] yields it.
    Inbound(Inbound),
    /// The connection is lost (or never completed its handshake). The worker
    /// reconnects with backoff and reports [`SnapcastEvent::Ready`] again when
    /// the handshake succeeds.
    Lost(SnapcastError),
}

/// The WebSocket URL of a Snapserver's JSON-RPC endpoint, on its HTTP control
/// port. An IPv6 literal host goes in brackets, as [`host_endpoint`] brackets
/// it, so the URL's authority stays parseable.
#[must_use]
pub fn ws_url(host: &str, port: u16) -> String {
    format!("ws://{}/jsonrpc", mbv_net::host_endpoint(host, port))
}

/// The sending half of one worker: outbound requests and shutdown cross the
/// channel to the worker thread. Dropping it ends the thread at its next
/// poll — the connected session's read loop and every disconnected wait
/// treat a closed channel as exit.
#[derive(Debug)]
pub struct SnapcastSender {
    outbound_tx: mpsc::SyncSender<Outbound>,
}

impl SnapcastSender {
    /// Queue one built request for the wire. `false` when the frame did not
    /// queue: a closed channel means the worker thread is gone (the loss was
    /// already reported), and a full queue means the worker cannot take the
    /// frame yet — either way the request never reaches the wire, so the
    /// caller must not wait on a response to it.
    #[must_use]
    pub fn send(&self, request: &RpcRequest) -> bool {
        self.queue(request.frame().to_string(), "request", request.method())
    }

    /// Queue one batch of built requests for the wire, as the single JSON-RPC
    /// array frame [`batch`] builds. `false` when the frame did not queue, as
    /// [`Self::send`] answers; an empty batch queues nothing and answers
    /// `true`.
    #[must_use]
    pub fn send_batch(&self, requests: &[RpcRequest]) -> bool {
        if requests.is_empty() {
            return true;
        }
        self.queue(batch(requests).to_string(), "batch", requests[0].method())
    }

    /// Queue one ready frame for the worker thread, `false` when it did not
    /// queue. `name` and `method` are the log line's, for the two failures a
    /// send has: a full queue, and a closed channel.
    fn queue(&self, text: String, name: &str, method: &str) -> bool {
        match self.outbound_tx.try_send(Outbound::Frame(text)) {
            Ok(()) => true,
            Err(mpsc::TrySendError::Full(_)) => {
                tracing::warn!(
                    name: "snapcast.worker.queue_full",
                    target: "snapcast",
                    method,
                    "the worker's outbound queue is full; dropping {name}"
                );
                false
            }
            Err(mpsc::TrySendError::Disconnected(_)) => {
                tracing::warn!(
                    name: "snapcast.worker.send_after_exit",
                    target: "snapcast",
                    method,
                    "worker thread is gone; dropping {name}"
                );
                false
            }
        }
    }

    /// Ask the worker thread to exit. The connected read loop ends at its next
    /// poll, within one read timeout, and a disconnected backoff wait ends at
    /// once; a connect or handshake in progress is not covered by that bound
    /// and ends by its own timeouts instead. A queue already full of frames
    /// cannot take the shutdown request: the worker still ends when the
    /// sender's drop closes the channel, which both the connected read loop
    /// and the disconnected wait treat as exit. A drained queue alone never
    /// ends the thread: with the sender alive the channel stays connected, so
    /// the read loop keeps polling it.
    pub fn shutdown(&self) {
        if self.outbound_tx.try_send(Outbound::Shutdown).is_err() {
            tracing::debug!(
                name: "snapcast.worker.shutdown_not_queued",
                target: "snapcast",
                "shutdown request not queued; the worker ends when the sender's drop closes the channel"
            );
        }
    }

    /// A sender whose outbound messages stay in the channel, for a dependent
    /// crate's tests: no worker thread, no socket, and the receiver observes
    /// every frame the sender queues.
    #[cfg(any(test, feature = "test"))]
    #[doc(hidden)]
    #[must_use]
    pub fn test_channel() -> (Self, mpsc::Receiver<Outbound>) {
        let (outbound_tx, outbound_rx) = mpsc::sync_channel(OUTBOUND_QUEUE_BOUND);
        (SnapcastSender { outbound_tx }, outbound_rx)
    }
}

/// Start the worker thread for one Snapserver WebSocket URL (as [`ws_url`]
/// builds it). Every event the thread reports carries `tag`, so the owner can
/// tell this worker start's events from a replaced one's. The thread connects,
/// runs the version handshake, reports [`SnapcastEvent::Ready`], then reports
/// one [`SnapcastEvent::Inbound`] per parsed message. A lost connection
/// reports [`SnapcastEvent::Lost`] and reconnects after a growing delay.
#[must_use]
pub fn start<T: Clone + Send + 'static>(
    url: String,
    tag: T,
    event_tx: mpsc::Sender<(T, SnapcastEvent)>,
) -> SnapcastSender {
    let (outbound_tx, outbound_rx) = mpsc::sync_channel(OUTBOUND_QUEUE_BOUND);
    thread::spawn(move || {
        let emit = Emit {
            tag: &tag,
            event_tx: &event_tx,
        };
        run(&url, &emit, &outbound_rx);
    });
    SnapcastSender { outbound_tx }
}

/// The worker's event outlet: every event carries the tag its owner gave at
/// start, so the owner can tell the events of a replaced worker from the
/// current one's.
struct Emit<'a, T> {
    tag: &'a T,
    event_tx: &'a mpsc::Sender<(T, SnapcastEvent)>,
}

impl<T: Clone> Emit<'_, T> {
    /// `false` when the owner's receiver is gone, so the thread must exit.
    fn send(&self, event: SnapcastEvent) -> bool {
        self.event_tx.send((self.tag.clone(), event)).is_ok()
    }
}

/// One-shot setup validation: connect to the Snapserver at `host`/`port` and
/// run the version handshake once, with no reconnect.
///
/// # Errors
///
/// The connection, handshake, or version refusal error, as [`SnapcastError`].
pub fn validate(host: &str, port: u16) -> Result<(), SnapcastError> {
    let mut socket = connect(&ws_url(host, port))?;
    handshake::version_handshake(&mut socket, &mut RpcRequests::new())?;
    Ok(())
}

/// One outbound message crossing the channel to the worker thread.
/// Public only so a dependent crate's test can observe what its sender
/// queued; the variants are the worker's private plumbing.
#[derive(Debug)]
#[doc(hidden)]
pub enum Outbound {
    Frame(String),
    Shutdown,
}

impl Outbound {
    /// The frame text of an outbound frame, `None` for shutdown.
    #[cfg(any(test, feature = "test"))]
    #[doc(hidden)]
    #[must_use]
    pub fn frame_text(&self) -> Option<&str> {
        match self {
            Self::Frame(text) => Some(text),
            Self::Shutdown => None,
        }
    }
}

/// How one connected session ended.
enum SessionEnd {
    /// Shutdown was requested or the event receiver is gone: exit the thread.
    Exit,
    /// The connection is lost; report and reconnect.
    Lost(SnapcastError),
}

fn run<T: Clone>(url: &str, emit: &Emit<'_, T>, outbound_rx: &mpsc::Receiver<Outbound>) {
    let mut backoff_secs: u64 = 1;
    loop {
        match session(url, emit, outbound_rx, &mut backoff_secs) {
            SessionEnd::Exit => return,
            SessionEnd::Lost(error) => {
                tracing::warn!(
                    name: "snapcast.worker.lost",
                    target: "snapcast",
                    error = %error,
                    "Snapserver connection lost"
                );
                if !emit.send(SnapcastEvent::Lost(error)) {
                    return;
                }
                if !wait_before_reconnect(&mut backoff_secs, outbound_rx) {
                    return;
                }
            }
        }
    }
}

/// Wait out the delay before the next connection attempt, watching the
/// outbound channel instead of sleeping: a shutdown requested while
/// disconnected — or a dropped sender, which closes the channel — ends the
/// thread at once instead of after the whole delay. A frame that arrives
/// while no connection is open drops, because the request it carries belongs
/// to the connection the next `Ready` replaces. `false` when the thread must
/// exit.
fn wait_before_reconnect(backoff_secs: &mut u64, outbound_rx: &mpsc::Receiver<Outbound>) -> bool {
    let delay = Duration::from_secs(*backoff_secs);
    *backoff_secs = (*backoff_secs * 2).min(60);
    tracing::info!(
        name: "snapcast.worker.reconnect_scheduled",
        target: "snapcast",
        delay_secs = delay.as_secs(),
        "reconnecting"
    );
    let deadline = Instant::now() + delay;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return true;
        }
        match outbound_rx.recv_timeout(remaining) {
            Ok(Outbound::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => return false,
            Ok(Outbound::Frame(_)) => tracing::debug!(
                name: "snapcast.worker.frame_while_disconnected",
                target: "snapcast",
                "dropping outbound frame while no connection is open"
            ),
            Err(mpsc::RecvTimeoutError::Timeout) => return true,
        }
    }
}

/// Drop the outbound frames queued while no connection is open: each one
/// carries a request that belongs to a state the next `Ready` replaces, so
/// a frame queued during the backoff wait or during a connect attempt is
/// never sent against that state. `Some` when the thread must exit —
/// shutdown arrived, or the sender dropped, which closes the channel —
/// and `None` when the channel is empty and the attempt may connect.
fn drain_queued_frames(outbound_rx: &mpsc::Receiver<Outbound>) -> Option<SessionEnd> {
    loop {
        match outbound_rx.try_recv() {
            Ok(Outbound::Frame(_)) => tracing::debug!(
                name: "snapcast.worker.frame_while_disconnected",
                target: "snapcast",
                "dropping outbound frame while no connection is open"
            ),
            Ok(Outbound::Shutdown) | Err(mpsc::TryRecvError::Disconnected) => {
                return Some(SessionEnd::Exit);
            }
            Err(mpsc::TryRecvError::Empty) => return None,
        }
    }
}

/// One connected session: drop the frames queued while disconnected, then
/// connect, handshake, drop the frames queued during that attempt, and run
/// the read/write loop until the connection drops or shutdown arrives.
fn session<T: Clone>(
    url: &str,
    emit: &Emit<'_, T>,
    outbound_rx: &mpsc::Receiver<Outbound>,
    backoff_secs: &mut u64,
) -> SessionEnd {
    if let Some(end) = drain_queued_frames(outbound_rx) {
        return end;
    }
    let mut socket = match connect(url) {
        Ok(socket) => socket,
        Err(error) => return SessionEnd::Lost(error),
    };
    let mut requests = RpcRequests::new();
    if let Err(error) = handshake::version_handshake(&mut socket, &mut requests) {
        return SessionEnd::Lost(error);
    }
    let state = match handshake::status_handshake(&mut socket, &mut requests) {
        Ok(state) => state,
        Err(error) => return SessionEnd::Lost(error),
    };
    // Drain once more after the handshake: a frame queued during the connect
    // attempt carries a request that belongs to the state this `Ready`
    // replaces, so it drops instead of being sent on the fresh connection.
    // This runs before `Ready` is emitted, so a request queued in reaction to
    // `Ready` is sent, not drained.
    if let Some(end) = drain_queued_frames(outbound_rx) {
        return end;
    }
    if !emit.send(SnapcastEvent::Ready(state)) {
        return SessionEnd::Exit;
    }
    *backoff_secs = 1;
    set_read_timeout(&socket, Some(READ_POLL_TIMEOUT));
    set_write_timeout(&socket, Some(WRITE_TIMEOUT));
    read_loop(&mut socket, emit, outbound_rx)
}

/// The liveness watch of one connected session. Only a received frame is
/// proof of life: a read that timed out (`WouldBlock`) proves nothing, so a
/// half-open link — a peer gone without a close, a dropped route — never
/// looks alive no matter how long the loop polls it. An idle link is probed
/// with a WebSocket ping; a probe that goes unanswered for
/// [`LIVENESS_PROBE_TIMEOUT`] is a dead link, and the read loop ends it
/// through the existing worker-loss path.
struct LivenessWatch {
    /// The last instant a frame arrived.
    last_inbound: Instant,
    /// The instant the open probe was sent, `None` while no probe is open.
    probe_sent: Option<Instant>,
}

/// One pass's liveness verdict.
enum LivenessAction {
    /// Nothing to do.
    Hold,
    /// The link has been silent for [`LIVENESS_PROBE_AFTER`]: send a ping.
    Probe,
    /// An open probe stayed unanswered for [`LIVENESS_PROBE_TIMEOUT`]: the
    /// link is dead.
    Dead,
}

impl LivenessWatch {
    /// A watch for a freshly connected session: the link counts as silent
    /// since now, with no probe open.
    fn new() -> Self {
        Self {
            last_inbound: Instant::now(),
            probe_sent: None,
        }
    }

    /// A frame arrived: proof of life, and any open probe is answered.
    fn receive(&mut self) {
        self.last_inbound = Instant::now();
        self.probe_sent = None;
    }

    /// One pass's verdict at `now`.
    fn action(&self, now: Instant) -> LivenessAction {
        if let Some(sent) = self.probe_sent {
            return if now.duration_since(sent) >= LIVENESS_PROBE_TIMEOUT {
                LivenessAction::Dead
            } else {
                LivenessAction::Hold
            };
        }
        if now.duration_since(self.last_inbound) >= LIVENESS_PROBE_AFTER {
            LivenessAction::Probe
        } else {
            LivenessAction::Hold
        }
    }
}

/// The steady-state loop: short read timeout so outbound frames and shutdown
/// are handled between reads, a write timeout so a peer that stops reading
/// surfaces as a send failure instead of wedging the thread, and the
/// liveness watch so a link that receives nothing is probed and, unanswered,
/// treated as lost.
fn read_loop<T: Clone>(
    socket: &mut Socket,
    emit: &Emit<'_, T>,
    outbound_rx: &mpsc::Receiver<Outbound>,
) -> SessionEnd {
    let mut watch = LivenessWatch::new();
    loop {
        match outbound_rx.try_recv() {
            Ok(Outbound::Frame(text)) => {
                if socket.send(Message::Text(text.into())).is_err() {
                    return SessionEnd::Lost(SnapcastError::ConnectionLost);
                }
            }
            // Shutdown, or the sender dropped — nothing will ever arrive
            // again — ends the thread here, as the `SnapcastSender` doc
            // says.
            Ok(Outbound::Shutdown) | Err(mpsc::TryRecvError::Disconnected) => {
                return SessionEnd::Exit;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
        match watch.action(Instant::now()) {
            LivenessAction::Hold => {}
            LivenessAction::Probe => {
                // An empty payload: the probe asks only for any frame back,
                // and the answer — a pong or anything else — is proof of
                // life. A WebSocket peer is obliged to answer a ping with a
                // pong (RFC 6455), and any received frame counts as the
                // answer, so a compliant peer is never torn down for
                // silence; only a half-open link answers nothing and is
                // torn down after [`LIVENESS_PROBE_TIMEOUT`].
                if socket.send(Message::Ping(Vec::<u8>::new().into())).is_err() {
                    return SessionEnd::Lost(SnapcastError::ConnectionLost);
                }
                watch.probe_sent = Some(Instant::now());
            }
            LivenessAction::Dead => return SessionEnd::Lost(SnapcastError::ConnectionLost),
        }
        match socket.read() {
            Err(tungstenite::Error::Io(error))
                if error.kind() == ErrorKind::WouldBlock || error.kind() == ErrorKind::TimedOut => {
            }
            Ok(Message::Close(_)) | Err(_) => {
                return SessionEnd::Lost(SnapcastError::ConnectionLost);
            }
            Ok(message) => {
                // Any received frame is proof of life — the probe's pong, the
                // peer's own ping, anything — but a timed-out read is not: a
                // half-open link receives nothing and must not look alive.
                watch.receive();
                match message {
                    Message::Text(text) => {
                        if !handle_text(&text, emit) {
                            return SessionEnd::Exit;
                        }
                    }
                    Message::Ping(data) => {
                        let _ = socket.send(Message::Pong(data));
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Parse one text frame and report each inbound message. Returns false when
/// the event receiver is gone and the thread must exit.
fn handle_text<T: Clone>(text: &str, emit: &Emit<'_, T>) -> bool {
    let messages = match parse_frame(text) {
        Ok(messages) => messages,
        Err(error) => {
            tracing::warn!(
                name: "snapcast.worker.malformed_frame",
                target: "snapcast",
                error = %error,
                "dropping malformed Snapserver frame"
            );
            return true;
        }
    };
    for message in messages {
        if !emit.send(SnapcastEvent::Inbound(message)) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests;
