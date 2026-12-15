//! Why the bridge could not start the daemon.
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
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(error) => write!(f, "could not read config.toml: {error}"),
            Self::Thread(error) => write!(f, "could not start the mbvd thread: {error}"),
        }
    }
}

impl std::error::Error for BridgeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(error) => Some(error),
            Self::Thread(error) => Some(error),
        }
    }
}

impl From<mbv_config::ConfigError> for BridgeError {
    fn from(error: mbv_config::ConfigError) -> Self {
        Self::Config(error)
    }
}

impl BridgeError {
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
