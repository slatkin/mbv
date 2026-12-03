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

/// The JSON-RPC code the synthetic [`Inbound::Error`] for a malformed frame
/// element carries: "Invalid Request", the code the JSON-RPC 2.0 spec gives
/// a request object the receiver cannot parse.
const INVALID_REQUEST: i64 = -32600;

/// The answer a malformed frame element gives the request it carried: a
/// synthetic [`Inbound::Error`] with the "Invalid Request" code, so the
/// request releases its coalescing slot instead of waiting forever behind
/// a frame that cannot be read. `id` is the element's `id` as the caller
/// recovered it before [`parse_value`] consumed it; an `id` that cannot be
/// read back as a JSON-RPC id answers nothing, and the caller drops the
/// element (a batch) or reports the frame malformed (a single frame).
fn synthetic_invalid_request(
    id: Option<Value>,
    error: SnapcastError,
) -> Result<Inbound, SnapcastError> {
    match id.and_then(|id| serde_json::from_value(id).ok()) {
        Some(id) => Ok(Inbound::Error {
            id,
            code: INVALID_REQUEST,
            message: error.to_string(),
        }),
        None => Err(error),
    }
}

/// Parse one WebSocket text frame. A JSON-RPC batch yields one entry per
/// element, in order; an element whose notification method is unknown is
/// logged and dropped, and a malformed element is isolated: its siblings
/// still parse, and the malformed one is counted and, when its `id` is
/// recoverable, answered with a synthetic [`Inbound::Error`] — no request in
/// the batch may wait forever behind a frame that cannot be read, because
/// the coalescing slots release only on an inbound response or error. The
/// result can be longer than the batch only through those synthetic errors.
/// A single frame yields zero entries (dropped unknown notification) or one,
/// and a malformed single frame whose `id` is recoverable is answered with
/// the same synthetic error, for the same reason: the one request it carried
/// must not wait forever behind a frame that cannot be read.
///
/// # Errors
///
/// A frame that is not valid Snapserver JSON-RPC — not JSON, not an object or
/// batch, or a malformed frame whose `id` cannot be recovered — is a
/// [`SnapcastError::MalformedFrame`].
pub fn parse_frame(text: &str) -> Result<Vec<Inbound>, SnapcastError> {
    let value: Value = serde_json::from_str(text)
        .map_err(|error| SnapcastError::malformed(format!("invalid JSON: {error}")))?;
    match value {
        Value::Array(elements) => {
            let mut inbound = Vec::with_capacity(elements.len());
            let mut malformed = 0usize;
            for element in elements {
                // Recover the element's `id` before `parse_value` consumes
                // it: the synthetic error needs it to reach the request the
                // element answered.
                let id = element.get("id").cloned();
                match parse_value(element) {
                    Ok(Some(message)) => inbound.push(message),
                    Ok(None) => {}
                    Err(error) => {
                        malformed += 1;
                        // An element whose id cannot be recovered answers
                        // nothing: it is counted, and its siblings still
                        // parse.
                        if let Ok(message) = synthetic_invalid_request(id, error) {
                            inbound.push(message);
                        }
                    }
                }
            }
            if malformed > 0 {
                tracing::warn!(
                    name: "snapcast.worker.malformed_batch_element",
                    target: "snapcast",
                    count = malformed,
                    "dropping malformed Snapserver batch elements"
                );
            }
            Ok(inbound)
        }
        value => {
            // Recover the frame's `id` before `parse_value` consumes it, so a
            // malformed single frame can answer the request it carried the
            // same way a malformed batch element does; with no recoverable
            // `id` the frame itself stays the malformed-frame error.
            let id = value.get("id").cloned();
            match parse_value(value) {
                Ok(Some(message)) => Ok(vec![message]),
                Ok(None) => Ok(Vec::new()),
                Err(error) => synthetic_invalid_request(id, error).map(|message| vec![message]),
            }
        }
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
