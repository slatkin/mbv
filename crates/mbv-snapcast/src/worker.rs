//! The Snapserver connection worker: a background thread that owns the
//! WebSocket to one Snapserver, performs the version handshake, reports the
//! ready state, and turns every later frame into a typed event. Outbound
//! requests and shutdown cross an mpsc channel; a lost connection is reported
//! and retried with the shared reconnect backoff.

use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tungstenite::Message;
use tungstenite::stream::MaybeTlsStream;

use crate::error::SnapcastError;
use crate::inbound::{Inbound, parse_frame};
use crate::rpc::RpcRequests;
use crate::state::SnapState;

mod handshake;

use handshake::connect;

/// The RPC major version this build speaks. The Snapserver's JSON-RPC API is
/// stable within one major version; any other major version is refused.
pub const SUPPORTED_RPC_MAJOR: i64 = 23;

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
/// port.
#[must_use]
pub fn ws_url(host: &str, port: u16) -> String {
    format!("ws://{host}:{port}/jsonrpc")
}

/// The sending half of one worker: outbound requests and shutdown cross the
/// channel to the worker thread. Dropping it ends the thread at its next
/// poll.
#[derive(Debug)]
pub struct SnapcastSender {
    outbound_tx: mpsc::Sender<Outbound>,
}

impl SnapcastSender {
    /// Queue one built request for the wire. A closed channel means the worker
    /// thread is gone; the loss was already reported, so the request drops
    /// with a log line and no error.
    pub fn send(&self, request: &crate::rpc::RpcRequest) {
        let text = request.frame().to_string();
        if self.outbound_tx.send(Outbound::Frame(text)).is_err() {
            tracing::warn!(
                name: "snapcast.worker.send_after_exit",
                target: "snapcast",
                method = request.method(),
                "worker thread is gone; dropping request"
            );
        }
    }

    /// Queue one batch of built requests for the wire, as the single
    /// JSON-RPC array frame [`crate::rpc::batch`] builds. A closed channel means the worker
    /// thread is gone; the loss was already reported, so the batch drops with
    /// a log line and no error.
    pub fn send_batch(&self, requests: &[crate::rpc::RpcRequest]) {
        if requests.is_empty() {
            return;
        }
        let text = crate::rpc::batch(requests).to_string();
        if self.outbound_tx.send(Outbound::Frame(text)).is_err() {
            tracing::warn!(
                name: "snapcast.worker.send_after_exit",
                target: "snapcast",
                "worker thread is gone; dropping batch"
            );
        }
    }

    /// Ask the worker thread to exit. The thread ends at its next poll, within
    /// one read timeout.
    pub fn shutdown(&self) {
        let _ = self.outbound_tx.send(Outbound::Shutdown);
    }

    /// A sender whose outbound messages stay in the channel, for a dependent
    /// crate's tests: no worker thread, no socket, and the receiver observes
    /// every frame the sender queues.
    #[cfg(any(test, feature = "test"))]
    #[doc(hidden)]
    #[must_use]
    pub fn test_channel() -> (Self, mpsc::Receiver<Outbound>) {
        let (outbound_tx, outbound_rx) = mpsc::channel();
        (SnapcastSender { outbound_tx }, outbound_rx)
    }
}

/// Start the worker thread for one Snapserver WebSocket URL (as [`ws_url`]
/// builds it). The thread connects, runs the version handshake, reports
/// [`SnapcastEvent::Ready`], then reports one [`SnapcastEvent::Inbound`] per
/// parsed message. A lost connection reports [`SnapcastEvent::Lost`] and
/// reconnects through the shared backoff.
#[must_use]
pub fn start(url: String, event_tx: mpsc::Sender<SnapcastEvent>) -> SnapcastSender {
    let (outbound_tx, outbound_rx) = mpsc::channel();
    thread::spawn(move || run(&url, &event_tx, &outbound_rx));
    SnapcastSender { outbound_tx }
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

fn run(url: &str, event_tx: &mpsc::Sender<SnapcastEvent>, outbound_rx: &mpsc::Receiver<Outbound>) {
    let mut backoff_secs: u64 = 1;
    loop {
        match session(url, event_tx, outbound_rx, &mut backoff_secs) {
            SessionEnd::Exit => return,
            SessionEnd::Lost(error) => {
                tracing::warn!(
                    name: "snapcast.worker.lost",
                    target: "snapcast",
                    error = %error,
                    "Snapserver connection lost"
                );
                if event_tx.send(SnapcastEvent::Lost(error)).is_err() {
                    return;
                }
                mbv_net::reconnect_backoff_sleep(
                    &mut backoff_secs,
                    mbv_net::ReconnectTarget::Other("snapcast"),
                );
            }
        }
    }
}

/// One connected session: connect, handshake, then the read/write loop until
/// the connection drops or shutdown arrives.
fn session(
    url: &str,
    event_tx: &mpsc::Sender<SnapcastEvent>,
    outbound_rx: &mpsc::Receiver<Outbound>,
    backoff_secs: &mut u64,
) -> SessionEnd {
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
    if event_tx.send(SnapcastEvent::Ready(state)).is_err() {
        return SessionEnd::Exit;
    }
    *backoff_secs = 1;
    set_read_timeout(&socket, Some(Duration::from_millis(100)));
    read_loop(&mut socket, event_tx, outbound_rx)
}

/// The steady-state loop: short read timeout so outbound frames and shutdown
/// are handled between reads.
fn read_loop(
    socket: &mut tungstenite::WebSocket<MaybeTlsStream<TcpStream>>,
    event_tx: &mpsc::Sender<SnapcastEvent>,
    outbound_rx: &mpsc::Receiver<Outbound>,
) -> SessionEnd {
    loop {
        while let Ok(outbound) = outbound_rx.try_recv() {
            match outbound {
                Outbound::Shutdown => return SessionEnd::Exit,
                Outbound::Frame(text) => {
                    if socket.send(Message::Text(text.into())).is_err() {
                        return SessionEnd::Lost(SnapcastError::ConnectionLost);
                    }
                }
            }
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                if !handle_text(&text, event_tx) {
                    return SessionEnd::Exit;
                }
            }
            Ok(Message::Ping(data)) => {
                let _ = socket.send(Message::Pong(data));
            }
            Err(tungstenite::Error::Io(error))
                if error.kind() == ErrorKind::WouldBlock || error.kind() == ErrorKind::TimedOut => {
            }
            Ok(Message::Close(_)) | Err(_) => {
                return SessionEnd::Lost(SnapcastError::ConnectionLost);
            }
            _ => {}
        }
    }
}

/// Parse one text frame and report each inbound message. Returns false when
/// the event receiver is gone and the thread must exit.
fn handle_text(text: &str, event_tx: &mpsc::Sender<SnapcastEvent>) -> bool {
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
        if event_tx.send(SnapcastEvent::Inbound(message)).is_err() {
            return false;
        }
    }
    true
}

/// Short read timeout so the loop can drain outbound messages between reads.
fn set_read_timeout(
    socket: &tungstenite::WebSocket<MaybeTlsStream<TcpStream>>,
    timeout: Option<Duration>,
) {
    if let MaybeTlsStream::Plain(tcp) = socket.get_ref() {
        let _ = tcp.set_read_timeout(timeout);
    }
}

#[cfg(test)]
mod tests;
