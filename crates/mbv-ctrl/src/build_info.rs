//! The three identity values one binary reports in its hello (design D2).

use crate::{BUILD_ID, wire_id};

/// Application version, build identity, and wire identity of one binary.
///
/// Every value is a display-only fact: a handshake reports them, and the
/// Settings Session rows show them. No identity here refuses an attach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildInfo {
    pub app_version: String,
    pub build_id: String,
    pub wire_id: String,
}

impl BuildInfo {
    /// The identity of this binary.
    #[must_use]
    pub fn current() -> Self {
        Self {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            build_id: BUILD_ID.to_string(),
            wire_id: wire_id().to_string(),
        }
    }
}
