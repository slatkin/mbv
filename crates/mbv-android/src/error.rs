//! Why a bridge call could not complete.
//!
//! The JNI methods never throw: a failure comes back as the `{"error": ...}`
//! envelope [`BridgeError::to_json`] renders, so Kotlin handles one response
//! contract on every call (design D6).

use std::fmt;

/// A bridge operation that could not complete.
#[derive(Debug)]
pub(crate) enum BridgeError {
    /// `config.toml` exists and does not parse.
    Config(mbv_config::ConfigError),
    /// The daemon thread the host spawns could not be created.
    Thread(std::io::Error),
    /// The request text is not a request this bridge serves.
    Request(String),
    /// A Service call failed: unreachable server, rejected credentials, a
    /// Service the app has no setup for, or a malformed provider response.
    Service {
        /// The Service that failed, as its DTO spelling (`emby`).
        service: &'static str,
        /// The provider's own rendering of the failure.
        message: String,
    },
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(error) => write!(f, "could not read config.toml: {error}"),
            Self::Thread(error) => write!(f, "could not start the mbvd thread: {error}"),
            Self::Request(message) => write!(f, "invalid request: {message}"),
            Self::Service { service, message } => write!(f, "{service}: {message}"),
        }
    }
}

impl std::error::Error for BridgeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(error) => Some(error),
            Self::Thread(error) => Some(error),
            Self::Request(_) | Self::Service { .. } => None,
        }
    }
}

impl From<mbv_config::ConfigError> for BridgeError {
    fn from(error: mbv_config::ConfigError) -> Self {
        Self::Config(error)
    }
}

impl From<mbv_emby::EmbyError> for BridgeError {
    fn from(error: mbv_emby::EmbyError) -> Self {
        Self::service("emby", error)
    }
}

impl From<mbv_emby::EmbyFailure> for BridgeError {
    fn from(error: mbv_emby::EmbyFailure) -> Self {
        Self::service("emby", error)
    }
}

impl From<mbv_audiobookshelf::AudiobookshelfError> for BridgeError {
    fn from(error: mbv_audiobookshelf::AudiobookshelfError) -> Self {
        Self::service("audiobookshelf", error)
    }
}

impl From<mbv_subsonic::SubsonicError> for BridgeError {
    fn from(error: mbv_subsonic::SubsonicError) -> Self {
        Self::service("subsonic", error)
    }
}

impl From<mbv_feed::FeedError> for BridgeError {
    fn from(error: mbv_feed::FeedError) -> Self {
        Self::service("feeds", error)
    }
}

impl BridgeError {
    /// A request that names no operation this bridge serves, or names one with
    /// arguments it cannot use.
    pub(crate) fn request(message: impl Into<String>) -> Self {
        Self::Request(message.into())
    }

    /// A Service call that failed, in the Service's own words.
    pub(crate) fn service(service: &'static str, message: impl fmt::Display) -> Self {
        Self::Service {
            service,
            message: message.to_string(),
        }
    }

    /// A request for a Service the app has no setup for: Settings is where the
    /// user configures it.
    pub(crate) fn unconfigured(service: &'static str) -> Self {
        Self::service(service, "this Service is not configured")
    }

    /// The `{"error": ...}` JSON the failing JNI method returns.
    pub(crate) fn to_json(&self) -> String {
        let message = self.to_string();
        serde_json::to_string(&Envelope { error: &message })
            // An envelope of one string cannot fail to serialize.
            .unwrap_or_else(|_| String::from("{}"))
    }
}

/// The JSON body of a failed bridge call.
#[derive(serde::Serialize)]
struct Envelope<'a> {
    error: &'a str,
}
