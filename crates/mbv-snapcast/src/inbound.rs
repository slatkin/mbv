//! Parse one Snapserver WebSocket text frame into typed inbound messages.

use serde::Deserialize;
use serde_json::Value;

use crate::dto::{SnapServer, SnapStream, SnapVolume, Snapclient, StreamProperties};
use crate::error::SnapcastError;

/// The `id` of a JSON-RPC request or response: a number, a string, or null.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum RpcId {
    Number(i64),
    Text(String),
    Null,
}

/// One inbound message from the Snapserver: a response to a request mbv sent,
/// a JSON-RPC error object for one of those requests, or a server
/// notification. A batch frame yields one entry per element, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Inbound {
    Response {
        id: RpcId,
        result: Value,
    },
    Error {
        id: RpcId,
        code: i64,
        message: String,
    },
    Notification(Notification),
}

/// A server notification, one variant per `On` method the Snapserver defines.
#[derive(Debug, Clone, PartialEq)]
pub enum Notification {
    ClientOnConnect {
        id: String,
        client: Snapclient,
    },
    ClientOnDisconnect {
        id: String,
        client: Snapclient,
    },
    ClientOnVolumeChanged {
        id: String,
        volume: SnapVolume,
    },
    ClientOnLatencyChanged {
        id: String,
        latency: i64,
    },
    ClientOnNameChanged {
        id: String,
        name: String,
    },
    GroupOnMute {
        id: String,
        mute: bool,
    },
    GroupOnStreamChanged {
        id: String,
        stream_id: String,
    },
    GroupOnNameChanged {
        id: String,
        name: String,
    },
    /// The Snapserver sends this with the full `properties` object or, in
    /// older shapes, only the changed `metadata`; at least one arrives.
    StreamOnProperties {
        id: String,
        properties: Option<StreamProperties>,
        metadata: Option<Value>,
    },
    StreamOnUpdate {
        id: String,
        stream: SnapStream,
    },
    ServerOnUpdate {
        server: SnapServer,
    },
}

/// Parse one WebSocket text frame. A JSON-RPC batch yields one entry per
/// element, in order; an element whose notification method is unknown is
/// logged and dropped, so the result can be shorter than the batch. A single
/// frame yields zero entries (dropped unknown notification) or one.
///
/// # Errors
///
/// A frame that is not valid Snapserver JSON-RPC — not JSON, not an object or
/// batch, a response without result or error, or a known notification whose
/// params do not fit its shape — is a [`SnapcastError::MalformedFrame`].
pub fn parse_frame(text: &str) -> Result<Vec<Inbound>, SnapcastError> {
    let value: Value = serde_json::from_str(text)
        .map_err(|error| SnapcastError::malformed(format!("invalid JSON: {error}")))?;
    match value {
        Value::Array(elements) => {
            let mut inbound = Vec::with_capacity(elements.len());
            for element in elements {
                if let Some(message) = parse_value(element)? {
                    inbound.push(message);
                }
            }
            Ok(inbound)
        }
        value => Ok(parse_value(value)?.into_iter().collect()),
    }
}

fn parse_value(value: Value) -> Result<Option<Inbound>, SnapcastError> {
    let frame: WireFrame = serde_json::from_value(value).map_err(SnapcastError::malformed)?;
    if let Some(method) = frame.method {
        return parse_notification(&method, frame.params);
    }
    match (frame.id, frame.result, frame.error) {
        (Some(id), Some(result), None) => Ok(Some(Inbound::Response { id, result })),
        (Some(id), None, Some(error)) => Ok(Some(Inbound::Error {
            id,
            code: error.code,
            message: error.message,
        })),
        (Some(_), None, None) => Err(SnapcastError::malformed(
            "response with id but neither result nor error",
        )),
        (Some(_), Some(_), Some(_)) => Err(SnapcastError::malformed(
            "response with both result and error",
        )),
        (None, _, _) => Err(SnapcastError::malformed(
            "frame without method and without id",
        )),
    }
}

fn parse_notification(
    method: &str,
    params: Option<Value>,
) -> Result<Option<Inbound>, SnapcastError> {
    let notification = match method {
        "Client.OnConnect" => {
            let ClientParams { id, client } = params_into(params)?;
            Notification::ClientOnConnect { id, client }
        }
        "Client.OnDisconnect" => {
            let ClientParams { id, client } = params_into(params)?;
            Notification::ClientOnDisconnect { id, client }
        }
        "Client.OnVolumeChanged" => {
            let VolumeParams { id, volume } = params_into(params)?;
            Notification::ClientOnVolumeChanged { id, volume }
        }
        "Client.OnLatencyChanged" => {
            let LatencyParams { id, latency } = params_into(params)?;
            Notification::ClientOnLatencyChanged { id, latency }
        }
        "Client.OnNameChanged" => {
            let NameParams { id, name } = params_into(params)?;
            Notification::ClientOnNameChanged { id, name }
        }
        "Group.OnMute" => {
            let MuteParams { id, mute } = params_into(params)?;
            Notification::GroupOnMute { id, mute }
        }
        "Group.OnStreamChanged" => {
            let StreamIdParams { id, stream_id } = params_into(params)?;
            Notification::GroupOnStreamChanged { id, stream_id }
        }
        "Group.OnNameChanged" => {
            let NameParams { id, name } = params_into(params)?;
            Notification::GroupOnNameChanged { id, name }
        }
        "Stream.OnProperties" => {
            let StreamPropertiesParams {
                id,
                properties,
                metadata,
            } = params_into(params)?;
            Notification::StreamOnProperties {
                id,
                properties,
                metadata,
            }
        }
        "Stream.OnUpdate" => {
            let StreamUpdateParams { id, stream } = params_into(params)?;
            Notification::StreamOnUpdate { id, stream }
        }
        "Server.OnUpdate" => {
            let ServerUpdateParams { server } = params_into(params)?;
            Notification::ServerOnUpdate { server }
        }
        other => {
            tracing::debug!(method = other, "dropping unknown Snapserver notification");
            return Ok(None);
        }
    };
    Ok(Some(Inbound::Notification(notification)))
}

fn params_into<T>(params: Option<Value>) -> Result<T, SnapcastError>
where
    T: for<'de> Deserialize<'de>,
{
    let params = params.unwrap_or(Value::Null);
    serde_json::from_value(params)
        .map_err(|error| SnapcastError::malformed(format!("notification params: {error}")))
}

/// The loose shape of one inbound JSON-RPC object before it is classified.
#[derive(Deserialize)]
struct WireFrame {
    #[serde(default)]
    id: Option<RpcId>,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<WireError>,
    #[serde(default)]
    params: Option<Value>,
}

#[derive(Deserialize)]
struct WireError {
    code: i64,
    message: String,
}

#[derive(Deserialize)]
struct ClientParams {
    id: String,
    client: Snapclient,
}

#[derive(Deserialize)]
struct VolumeParams {
    id: String,
    volume: SnapVolume,
}

#[derive(Deserialize)]
struct LatencyParams {
    id: String,
    latency: i64,
}

#[derive(Deserialize)]
struct NameParams {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct MuteParams {
    id: String,
    mute: bool,
}

#[derive(Deserialize)]
struct StreamIdParams {
    id: String,
    stream_id: String,
}

#[derive(Deserialize)]
struct StreamPropertiesParams {
    id: String,
    properties: Option<StreamProperties>,
    metadata: Option<Value>,
}

#[derive(Deserialize)]
struct StreamUpdateParams {
    id: String,
    stream: SnapStream,
}

#[derive(Deserialize)]
struct ServerUpdateParams {
    server: SnapServer,
}
