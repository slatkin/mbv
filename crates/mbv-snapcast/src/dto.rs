//! mbv's own serde view of the Snapserver JSON-RPC objects: `SnapServer`,
//! `SnapGroup`, `Snapclient`, and `SnapStream`.
//!
//! Every field the Snapserver may omit is `Option` (or `#[serde(default)]`
//! for collections), so a missing optional field deserializes to `None` or
//! its empty default instead of an error. Fields mbv does not need are left
//! out entirely; serde ignores the rest of the object.

use serde::{Deserialize, Deserializer};

/// A Snapclient's volume: a percent and its mute flag.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SnapVolume {
    #[serde(deserialize_with = "clamp_wire_percent")]
    pub percent: i64,
    #[serde(default)]
    pub muted: bool,
}

/// The wire boundary of a server-supplied volume percent. The Snapserver
/// reports an unclamped integer, and the planners feed that percent into i64
/// arithmetic (the proportional scale multiplies by it), so the clamp is the
/// wire boundary's job, not each planner's: every value outside 0..=100
/// saturates into the range here, so no later conversion or arithmetic can
/// wrap or overflow.
fn clamp_wire_percent<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    let percent = i64::deserialize(deserializer)?;
    Ok(percent.clamp(0, 100))
}

/// The mutable configuration block of a Snapclient.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SnapclientConfig {
    #[serde(default)]
    pub name: String,
    pub volume: Option<SnapVolume>,
    pub latency: Option<i64>,
}

/// The host block of a Snapclient: only the display name mbv reads; the
/// architecture, address, MAC, and OS fields are ignored.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SnapHost {
    pub name: Option<String>,
}

/// One Snapclient as the Snapserver reports it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Snapclient {
    pub id: String,
    pub config: Option<SnapclientConfig>,
    pub connected: Option<bool>,
    pub host: Option<SnapHost>,
}

/// One Snapclient group: its clients and the stream they listen to.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SnapGroup {
    pub id: String,
    #[serde(default)]
    pub clients: Vec<Snapclient>,
    pub muted: Option<bool>,
    pub name: Option<String>,
    #[serde(rename = "stream_id")]
    pub stream_id: Option<String>,
}

/// The playback-control properties of a stream: the `can*` flags and the
/// player metadata. Other property keys (`playbackStatus`, `position`,
/// `volume`, ...) are ignored.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StreamProperties {
    #[serde(rename = "canGoNext")]
    pub can_go_next: Option<bool>,
    #[serde(rename = "canGoPrevious")]
    pub can_go_previous: Option<bool>,
    #[serde(rename = "canPlay")]
    pub can_play: Option<bool>,
    #[serde(rename = "canPause")]
    pub can_pause: Option<bool>,
    #[serde(rename = "canSeek")]
    pub can_seek: Option<bool>,
    #[serde(rename = "canControl")]
    pub can_control: Option<bool>,
    pub metadata: Option<serde_json::Value>,
}

/// One stream as the Snapserver reports it. The `uri` block is ignored.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SnapStream {
    pub id: String,
    pub status: Option<String>,
    pub properties: Option<StreamProperties>,
}

/// The Snapserver state: its groups and streams. The server self-description
/// block (`host`, `snapserver` version) is ignored.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SnapServer {
    #[serde(default)]
    pub groups: Vec<SnapGroup>,
    #[serde(default)]
    pub streams: Vec<SnapStream>,
}
