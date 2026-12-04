//! The Snapcast error type: every failure the Snapserver transport can report.

use std::fmt;

/// Everything that can go wrong between mbv and a Snapserver: the connection,
/// the handshake, the negotiated RPC version, a protocol-level error object,
/// or a frame that is not valid Snapserver JSON-RPC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapcastError {
    /// The connection to the Snapserver could not be established.
    ConnectFailed,
    /// The WebSocket handshake with the Snapserver did not complete.
    HandshakeFailed,
    /// A TLS CA, certificate, or key file could not be read or parsed.
    TlsConfig { detail: String },
    /// The TLS handshake with the Snapserver failed: an untrusted or
    /// mismatched server certificate, a refused client certificate, or a
    /// timeout during the handshake.
    TlsFailed { detail: String },
    /// An established connection to the Snapserver dropped: a read or write
    /// failure, or the server's close frame.
    ConnectionLost,
    /// The Snapserver reports an RPC version this build does not speak.
    UnsupportedRpcVersion,
    /// The Snapserver returned a JSON-RPC error object.
    ProtocolError { code: i64, message: String },
    /// A WebSocket text frame was not valid Snapserver JSON-RPC.
    MalformedFrame { detail: String },
}

impl fmt::Display for SnapcastError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConnectFailed => write!(f, "could not connect to the Snapserver"),
            Self::HandshakeFailed => write!(f, "the Snapserver WebSocket handshake failed"),
            Self::TlsConfig { detail } => {
                write!(f, "could not load the Snapcast TLS files: {detail}")
            }
            Self::TlsFailed { detail } => {
                write!(f, "the TLS handshake with the Snapserver failed: {detail}")
            }
            Self::ConnectionLost => write!(f, "the connection to the Snapserver dropped"),
            Self::UnsupportedRpcVersion => {
                write!(f, "the Snapserver RPC version is not supported")
            }
            Self::ProtocolError { code, message } => {
                write!(f, "Snapserver protocol error {code}: {message}")
            }
            Self::MalformedFrame { detail } => write!(f, "malformed Snapserver frame: {detail}"),
        }
    }
}

impl SnapcastError {
    /// A frame, a payload, or a params object that is not valid Snapserver
    /// JSON-RPC.
    pub(crate) fn malformed(detail: impl fmt::Display) -> Self {
        Self::MalformedFrame {
            detail: detail.to_string(),
        }
    }
}

impl std::error::Error for SnapcastError {}
