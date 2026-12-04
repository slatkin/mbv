//! The connect-and-handshake half of the worker: open the WebSocket, send
//! `Server.GetRPCVersion` and refuse a wrong major version, then send
//! `Server.GetStatus` and build the first [`SnapState`]. `validate` runs only
//! the version half; the worker runs both.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use native_tls::TlsConnector;
use serde_json::Value;
use tungstenite::Message;
use tungstenite::client::IntoClientRequest;
use tungstenite::handshake::client::Request;
use tungstenite::stream::MaybeTlsStream;

use crate::endpoint::Endpoint;
use crate::error::SnapcastError;
use crate::inbound::{Inbound, RpcId, parse_frame};
use crate::rpc::{RpcRequest, RpcRequests};
use crate::state::SnapState;
use crate::worker::{SUPPORTED_RPC_MAJOR, tls};

/// The bound on one connect attempt's TCP connect: the connect to every
/// address the Snapserver's name resolves to is timed, so a dead host or
/// route fails the attempt instead of hanging the validate thread or the
/// worker's session for minutes. The WebSocket upgrade and the handshake that
/// follow are bounded by [`HANDSHAKE_READ_TIMEOUT`], their blocking reads.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// The blocking read timeout on the TCP stream from the moment it connects:
/// it bounds the WebSocket upgrade's HTTP-101 exchange as well as the
/// handshake requests that follow, so a Snapserver that accepts TCP but never
/// answers fails the attempt instead of blocking the worker thread forever.
const HANDSHAKE_READ_TIMEOUT: Duration = Duration::from_secs(10);

/// The one socket type the worker reads and writes: a WebSocket over the TCP
/// stream, plain or inside TLS. The read timeout lives on the TCP stream.
/// The stream type is a parameter only so a test can run the upgrade and the
/// handshake over an in-memory pair; the worker always uses [`TcpStream`].
pub(crate) type Socket<S = TcpStream> = tungstenite::WebSocket<MaybeTlsStream<S>>;

/// The TCP stream under the socket, plain or inside TLS.
fn tcp(socket: &Socket) -> Option<&TcpStream> {
    match socket.get_ref() {
        MaybeTlsStream::Plain(tcp) => Some(tcp),
        MaybeTlsStream::NativeTls(tls) => Some(tls.get_ref()),
        _ => None,
    }
}

/// Set the socket's read timeout, which is what makes the worker's read loop
/// poll its outbound channel.
pub(crate) fn set_read_timeout(socket: &Socket, timeout: Option<Duration>) {
    if let Some(tcp) = tcp(socket) {
        let _ = tcp.set_read_timeout(timeout);
    }
}

/// Set the socket's write timeout, which is what makes a peer that stops
/// reading surface as a send failure instead of wedging the worker inside
/// its send.
pub(crate) fn set_write_timeout(socket: &Socket, timeout: Option<Duration>) {
    if let Some(tcp) = tcp(socket) {
        let _ = tcp.set_write_timeout(timeout);
    }
}

/// Open the WebSocket connection to `endpoint`: resolve its host, connect
/// within [`CONNECT_TIMEOUT`], run the TLS handshake when the endpoint has
/// TLS, then run the WebSocket upgrade on that stream. The stream's read
/// timeout is set before the TLS handshake and the upgrade, so both are
/// bounded by [`HANDSHAKE_READ_TIMEOUT`] like the handshake requests that
/// follow. A TCP-level failure — resolution, connect, or its timeout — is
/// [`SnapcastError::ConnectFailed`]; a certificate file that does not load is
/// [`SnapcastError::TlsConfig`]; a failed TLS handshake is
/// [`SnapcastError::TlsFailed`]; a failure of the WebSocket handshake itself
/// is [`SnapcastError::HandshakeFailed`].
pub(crate) fn connect(endpoint: &Endpoint) -> Result<Socket, SnapcastError> {
    // The certificate files load before any connect, so a bad file is
    // reported as itself and not as a server failure.
    let connector = endpoint.tls.as_ref().map(tls::load_connector).transpose()?;
    let request = endpoint.url().into_client_request().map_err(|error| {
        tracing::debug!(
            name: "snapcast.worker.url_invalid",
            target: "snapcast",
            error = %error,
            "not a WebSocket URL"
        );
        SnapcastError::ConnectFailed
    })?;
    let tcp = connect_tcp(
        request.uri().host().ok_or(SnapcastError::ConnectFailed)?,
        request
            .uri()
            .port_u16()
            .ok_or(SnapcastError::ConnectFailed)?,
    )?;
    // Bound the TLS handshake and the upgrade, not only the requests after
    // them: the timeout lives on the TCP stream, so a server that accepts TCP
    // but never answers fails the attempt instead of blocking forever.
    let _ = tcp.set_read_timeout(Some(HANDSHAKE_READ_TIMEOUT));
    let socket = upgrade(request, &endpoint.host, tcp, connector.as_ref())?;
    tracing::info!(
        name: "snapcast.worker.connected",
        target: "snapcast",
        tls = endpoint.tls.is_some(),
        "connected to Snapserver"
    );
    Ok(socket)
}

/// Run the TLS handshake (when `connector` is set) and the WebSocket upgrade
/// on one connected stream. `host` is the endpoint's bare host, which the
/// server certificate must name.
pub(crate) fn upgrade<S: Read + Write>(
    request: Request,
    host: &str,
    stream: S,
    connector: Option<&TlsConnector>,
) -> Result<Socket<S>, SnapcastError> {
    let stream = match connector {
        None => MaybeTlsStream::Plain(stream),
        Some(connector) => MaybeTlsStream::NativeTls(tls::wrap(connector, host, stream)?),
    };
    match tungstenite::client(request, stream) {
        Ok((socket, _)) => Ok(socket),
        Err(tungstenite::HandshakeError::Failure(error)) => Err(map_handshake_error(&error)),
        // A blocking stream never yields `Interrupted`: the handshake either
        // completes or fails outright.
        Err(_) => Err(SnapcastError::HandshakeFailed),
    }
}

/// Resolve `host` — the request URI's host, which carries an IPv6 literal in
/// brackets — and open one TCP stream to it within [`CONNECT_TIMEOUT`]. Every
/// address the name resolves to is tried; a resolution failure, an empty
/// result, or a refused or timed-out connect on all of them is
/// [`SnapcastError::ConnectFailed`].
fn connect_tcp(host: &str, port: u16) -> Result<TcpStream, SnapcastError> {
    let literal = host.trim_start_matches('[').trim_end_matches(']');
    let addrs: Vec<_> = (literal, port)
        .to_socket_addrs()
        .map_err(|error| {
            tracing::debug!(
                name: "snapcast.worker.resolve_failed",
                target: "snapcast",
                host,
                error = %error,
                "Snapserver name does not resolve"
            );
            SnapcastError::ConnectFailed
        })?
        .collect();
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(error) => tracing::debug!(
                name: "snapcast.worker.connect_addr_failed",
                target: "snapcast",
                addr = %addr,
                error = %error,
                "connect to address failed"
            ),
        }
    }
    Err(SnapcastError::ConnectFailed)
}

/// The handshake failure's error, under the same mapping the TCP steps use:
/// an I/O or URL error is [`SnapcastError::ConnectFailed`], anything else
/// [`SnapcastError::HandshakeFailed`].
fn map_handshake_error(error: &tungstenite::Error) -> SnapcastError {
    match error {
        tungstenite::Error::Io(_) | tungstenite::Error::Url(_) => SnapcastError::ConnectFailed,
        _ => SnapcastError::HandshakeFailed,
    }
}

/// `Server.GetRPCVersion` out, version checked. A major version other than
/// [`SUPPORTED_RPC_MAJOR`] is [`SnapcastError::UnsupportedRpcVersion`].
pub(crate) fn version_handshake<S: Read + Write>(
    socket: &mut Socket<S>,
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
pub(crate) fn send_request<S: Read + Write>(
    socket: &mut Socket<S>,
    request: &RpcRequest,
) -> Result<(), SnapcastError> {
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
pub(crate) fn await_response<S: Read + Write>(
    socket: &mut Socket<S>,
    request_id: u64,
) -> Result<Value, SnapcastError> {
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
