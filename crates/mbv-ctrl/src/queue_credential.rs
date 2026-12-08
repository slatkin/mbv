//! Queue credentials that a Client attaches to a queue edit (design D1 of
//! `mbvd-queue-credentials`).
//!
//! A Queue credential is the Service credential that one Service kind needs
//! to play the items that an edit adds. Packaged `mbvd` holds these
//! credentials in memory for its queue only. A Queue credential never appears
//! in queue state, a broadcast, a log line, or error text (design D9).

use std::fmt;

use mbv_queue::ServiceKind;
use serde::{Deserialize, Serialize};

/// One Service secret value on the ctrl wire: an access token, an API key, or
/// a Subsonic salt.
///
/// The `Debug` form is redacted, so no log line and no error text can hold the
/// value. On the wire the value is the plain string that `transparent`
/// encodes.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct ServiceSecret(String);

impl ServiceSecret {
    /// The secret value. Use it only where the Service needs it. Never log it,
    /// and never encode it outside a Queue credential.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for ServiceSecret {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for ServiceSecret {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl fmt::Debug for ServiceSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

/// The Service credential that one Service kind needs, with the account it
/// belongs to (design D1, D2 of `mbvd-queue-credentials`).
///
/// A Client attaches at most one credential for each Service kind. Its
/// `Debug` form is redacted, because each secret field is a [`ServiceSecret`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum QueueCredential {
    /// An Emby access token, with the server and the account it belongs to.
    #[serde(rename = "Emby")]
    Emby {
        server_url: String,
        user_id: String,
        token: ServiceSecret,
    },
    /// An Audiobookshelf API key, with the server it belongs to. The key is
    /// also the account identity, because the setup carries no user field.
    #[serde(rename = "Audiobookshelf")]
    Audiobookshelf {
        server_url: String,
        api_key: ServiceSecret,
    },
    /// A Subsonic fixed token and salt pair, with the server and the account
    /// it belongs to.
    #[serde(rename = "Subsonic")]
    Subsonic {
        server_url: String,
        username: String,
        token: ServiceSecret,
        salt: ServiceSecret,
    },
}

impl QueueCredential {
    /// The Service kind this credential belongs to.
    #[must_use]
    pub fn kind(&self) -> ServiceKind {
        match self {
            Self::Emby { .. } => ServiceKind::Emby,
            Self::Audiobookshelf { .. } => ServiceKind::Audiobookshelf,
            Self::Subsonic { .. } => ServiceKind::Subsonic,
        }
    }
}
