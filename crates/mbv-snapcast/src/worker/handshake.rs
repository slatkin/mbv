//! The connect-and-handshake half of the worker: open the WebSocket, send
//! `Server.GetRPCVersion` and refuse a wrong major version, then send
//! `Server.GetStatus` and build the first [`SnapState`]. `validate` runs only
//! the version half; the worker runs both.

use std::net::TcpStream;
use std::time::Duration;

use serde_json::Value;
use tungstenite::Message;
use tungstenite::stream::MaybeTlsStream;

use crate::error::SnapcastError;
use crate::inbound::{Inbound, RpcId, parse_frame};
use crate::rpc::{RpcRequest, RpcRequests};
use crate::state::SnapState;
use crate::worker::SUPPORTED_RPC_MAJOR;

/// The blocking read timeout during the handshake: a Snapserver that does not
/// answer a handshake request within it fails the handshake.
const HANDSHAKE_READ_TIMEOUT: Duration = Duration::from_secs(10);

/// The one socket type the worker reads and writes; the read timeout lives on
/// its plain TCP stream.
pub(crate) type Socket = tungstenite::WebSocket<MaybeTlsStream<TcpStream>>;

/// Set the socket's read timeout, which is what makes the worker's read loop
/// poll its outbound channel: only a plain TCP stream carries one.
pub(crate) fn set_read_timeout(socket: &Socket, timeout: Option<Duration>) {
    if let MaybeTlsStream::Plain(tcp) = socket.get_ref() {
        let _ = tcp.set_read_timeout(timeout);
    }
}

/// Open the WebSocket connection. A TCP-level failure is
/// [`SnapcastError::ConnectFailed`]; a failure of the WebSocket handshake
/// itself is [`SnapcastError::HandshakeFailed`].
pub(crate) fn connect(url: &str) -> Result<Socket, SnapcastError> {
    let (socket, _) = tungstenite::connect(url).map_err(|error| map_connect_error(&error))?;
    set_read_timeout(&socket, Some(HANDSHAKE_READ_TIMEOUT));
    tracing::info!(
        name: "snapcast.worker.connected",
        target: "snapcast",
        "connected to Snapserver"
    );
    Ok(socket)
}

fn map_connect_error(error: &tungstenite::Error) -> SnapcastError {
    match error {
        tungstenite::Error::Io(_) | tungstenite::Error::Url(_) => SnapcastError::ConnectFailed,
        _ => SnapcastError::HandshakeFailed,
    }
}

/// `Server.GetRPCVersion` out, version checked. A major version other than
/// [`SUPPORTED_RPC_MAJOR`] is [`SnapcastError::UnsupportedRpcVersion`].
pub(crate) fn version_handshake(
    socket: &mut Socket,
    requests: &mut RpcRequests,
) -> Result<(), SnapcastError> {
    let request = requests.server_get_rpc_version();
    send_request(socket, &request)?;
    let result = await_response(socket, request.id())?;
    check_rpc_version(&result)
}

/// `Server.GetStatus` out, full server state parsed into the first
/// [`SnapState`].
pub(crate) fn status_handshake(
    socket: &mut Socket,
    requests: &mut RpcRequests,
) -> Result<SnapState, SnapcastError> {
    let request = requests.server_get_status();
    send_request(socket, &request)?;
    let result = await_response(socket, request.id())?;
    let server = serde_json::from_value(result.get("server").cloned().unwrap_or(Value::Null))
        .map_err(|error| SnapcastError::malformed(format!("server: {error}")))?;
    Ok(SnapState { server })
}

/// Send one built request as its JSON-RPC frame. A send failure means the
/// connection is gone.
pub(crate) fn send_request(socket: &mut Socket, request: &RpcRequest) -> Result<(), SnapcastError> {
    socket
        .send(Message::Text(request.frame().to_string().into()))
        .map_err(|error| {
            tracing::warn!(
                name: "snapcast.worker.send_failed",
                target: "snapcast",
                error = %error,
                "handshake send failed"
            );
            SnapcastError::ConnectionLost
        })
}

/// Read frames until the response to `request_id` arrives. Notifications and
/// responses to other ids during the handshake are dropped: nothing is
/// listening yet, and the state the handshake builds covers them. A JSON-RPC
/// error object for the request is [`SnapcastError::ProtocolError`]; a read
/// failure or timeout is [`SnapcastError::HandshakeFailed`].
pub(crate) fn await_response(socket: &mut Socket, request_id: u64) -> Result<Value, SnapcastError> {
    loop {
        let message = socket.read().map_err(|error| {
            tracing::warn!(
                name: "snapcast.worker.handshake_read_failed",
                target: "snapcast",
                error = %error,
                "handshake read failed"
            );
            SnapcastError::HandshakeFailed
        })?;
        let Message::Text(text) = message else {
            continue;
        };
        for inbound in parse_frame(&text)? {
            match inbound {
                Inbound::Response { id, result } if id_matches(&id, request_id) => {
                    return Ok(result);
                }
                Inbound::Error { id, code, message } if id_matches(&id, request_id) => {
                    return Err(SnapcastError::ProtocolError { code, message });
                }
                _ => {}
            }
        }
    }
}

/// A response answers a request when the wire id carries the request's number.
fn id_matches(id: &RpcId, request_id: u64) -> bool {
    *id == RpcId::Number(i64::try_from(request_id).unwrap_or(-1))
}

/// The version check, pure: the result must carry `major` and that major must
/// be [`SUPPORTED_RPC_MAJOR`]. A result without a numeric `major` is
/// malformed; any other major is refused.
pub(crate) fn check_rpc_version(result: &Value) -> Result<(), SnapcastError> {
    let Some(major) = result.get("major").and_then(Value::as_i64) else {
        return Err(SnapcastError::malformed(
            "RPC version result without a numeric major",
        ));
    };
    if major != SUPPORTED_RPC_MAJOR {
        return Err(SnapcastError::UnsupportedRpcVersion);
    }
    Ok(())
}
