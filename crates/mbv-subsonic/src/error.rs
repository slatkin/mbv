//! The Subsonic error type: every failure a Subsonic request can report.

use std::fmt;

/// Everything that can go wrong between mbv and a Subsonic server: an
/// unreachable server, a rejected credential, a server-side error object, a
/// body that is not valid `subsonic-response` JSON, or an API version this
/// build does not speak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubsonicError {
    /// The request did not reach the server, or passed its time or body bound.
    Unreachable,
    /// The server answered with the `wrong username or password` error code,
    /// so the setup needs authentication.
    CredentialRejected,
    /// The server answered with a protocol-level error object.
    ServerError { code: i64, message: String },
    /// The response body was not valid `subsonic-response` JSON, or a required
    /// field was missing.
    Malformed { detail: String },
    /// The server reports an API version older than the one this build reads.
    UnsupportedVersion { version: String },
}

impl fmt::Display for SubsonicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable => write!(f, "the Subsonic server is unreachable"),
            Self::CredentialRejected => write!(f, "the Subsonic server rejected the credentials"),
            Self::ServerError { code, message } => {
                write!(f, "Subsonic server error {code}: {message}")
            }
            Self::Malformed { detail } => write!(f, "malformed Subsonic response: {detail}"),
            Self::UnsupportedVersion { version } => {
                write!(f, "the Subsonic API version {version} is not supported")
            }
        }
    }
}

impl std::error::Error for SubsonicError {}

impl From<serde_json::Error> for SubsonicError {
    fn from(error: serde_json::Error) -> Self {
        Self::Malformed {
            detail: error.to_string(),
        }
    }
}
