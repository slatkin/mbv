//! The held Snapserver state and its pure update rules: `SnapState` carries
//! the Snapserver's groups and streams, and each notification or successful
//! response changes it in place. Nothing here touches the wire.

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::dto::{
    SnapGroup, SnapServer, SnapStream, SnapVolume, Snapclient, SnapclientConfig, StreamProperties,
};
use crate::error::SnapcastError;
use crate::inbound::Notification;
use crate::rpc::RpcRequest;

/// What one sent request asked, kept until its response arrives: the method
/// name and the ids it targeted, in the order the request named them (the
/// object's own id first, then any ids it listed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRequest {
    /// The JSON-RPC method name, as [`RpcRequest::method`] carries it.
    pub method: &'static str,
    /// The ids the request targeted, empty for `Server.GetRPCVersion` and
    /// `Server.GetStatus`.
    pub ids: Vec<String>,
    /// The slider property this request coalesces for, `None` for a one-shot
    /// request: its response or error releases no coalescing slot, so a
    /// slider drag that rode along keeps its pending value.
    pub slider: Option<&'static str>,
    /// The mute flag read from the request params' `volume.muted` shape,
    /// `None` when the params carry no such shape. The derivation reads any
    /// method's params; only the volume builder produces that shape today,
    /// so in practice this is the mute flag a `Client.SetVolume` carries.
    /// A volume follow-up reads it while one is still in flight: the held
    /// state learns a mute toggle's flag only when the toggle's own
    /// response lands, so a follow-up sent before that would otherwise
    /// carry the pre-toggle mute and revert it on the server.
    pub volume_muted: Option<bool>,
}

impl PendingRequest {
    /// What the built request asks, read from its method and params.
    #[must_use]
    pub fn of(request: &RpcRequest) -> Self {
        let mut ids = Vec::new();
        let params = request.params();
        if let Some(Value::String(id)) = params.and_then(|params| params.get("id")) {
            ids.push(id.clone());
        }
        if let Some(Value::Array(clients)) = params.and_then(|params| params.get("clients")) {
            ids.extend(clients.iter().filter_map(Value::as_str).map(str::to_owned));
        }
        let volume_muted = params
            .and_then(|params| params.get("volume"))
            .and_then(|volume| volume.get("muted"))
            .and_then(Value::as_bool);
        Self {
            method: request.method(),
            ids,
            slider: request.slider(),
            volume_muted,
        }
    }
}

/// The Snapserver state mbv holds: its groups and streams, as the last full
/// snapshot reported them. Notifications and successful responses update it
/// in place; no method returns `&mut`.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapState {
    /// The groups and streams of the Snapserver.
    pub server: SnapServer,
}

impl Default for SnapState {
    fn default() -> Self {
        Self {
            server: SnapServer {
                groups: Vec::new(),
                streams: Vec::new(),
            },
        }
    }
}

impl SnapState {
    /// Apply one notification. A `Client.On*` change updates the client
    /// inside the group that already holds it: the Snapserver sends those
    /// only for a group that exists and sends `Server.OnUpdate` instead when
    /// a group is created or removed, so an unknown client or group is
    /// dropped and no group is invented. A group change updates the group by
    /// id; a stream change updates or adds the stream by id;
    /// `Server.OnUpdate` replaces the whole state.
    pub fn apply(&mut self, notification: &Notification) {
        match notification {
            Notification::ClientOnConnect { client, .. }
            | Notification::ClientOnDisconnect { client, .. } => self.replace_client(client),
            Notification::ClientOnVolumeChanged { id, volume } => {
                self.with_client_mut(id, |client| {
                    client_config_mut(client).volume = Some(volume.clone());
                });
            }
            Notification::ClientOnLatencyChanged { id, latency } => {
                self.with_client_mut(id, |client| {
                    client_config_mut(client).latency = Some(*latency);
                });
            }
            Notification::ClientOnNameChanged { id, name } => {
                self.with_client_mut(id, |client| {
                    client_config_mut(client).name.clone_from(name);
                });
            }
            Notification::GroupOnMute { id, mute } => {
                self.with_group_mut(id, |group| group.muted = Some(*mute));
            }
            Notification::GroupOnStreamChanged { id, stream_id } => {
                self.with_group_mut(id, |group| group.stream_id = Some(stream_id.clone()));
            }
            Notification::GroupOnNameChanged { id, name } => {
                self.with_group_mut(id, |group| group.name = Some(name.clone()));
            }
            Notification::StreamOnProperties {
                id,
                properties,
                metadata,
            } => {
                self.with_stream_mut(id, |stream| {
                    apply_stream_properties(stream, properties.clone(), metadata.clone());
                });
            }
            Notification::StreamOnUpdate { stream, .. } => self.upsert_stream(stream),
            Notification::ServerOnUpdate { server } => self.server.clone_from(server),
        }
    }

    /// Apply one successful response. The methods that answer with the full
    /// server object (`Server.GetStatus`, `Group.SetClients`) replace the
    /// whole state. Each scalar setter answers with the same payload its
    /// notification carries, so it applies the way that notification does.
    /// The methods whose result carries no state (`Server.GetRPCVersion`,
    /// `Stream.Control`) change nothing.
    ///
    /// # Errors
    ///
    /// A result whose payload does not fit the request's method, or a scalar
    /// request that names no target id, is a [`SnapcastError::MalformedFrame`].
    pub fn apply_response(
        &mut self,
        request: &PendingRequest,
        result: &Value,
    ) -> Result<(), SnapcastError> {
        match request.method {
            "Server.GetStatus" | "Group.SetClients" => {
                self.server = parse_field(result, "server")?;
                Ok(())
            }
            "Client.SetVolume" => {
                let id = target_id(request)?;
                let volume: SnapVolume = parse_field(result, "volume")?;
                self.with_client_mut(id, |client| {
                    client_config_mut(client).volume = Some(volume);
                });
                Ok(())
            }
            "Client.SetLatency" => {
                let id = target_id(request)?;
                let latency: i64 = parse_field(result, "latency")?;
                self.with_client_mut(id, |client| {
                    client_config_mut(client).latency = Some(latency);
                });
                Ok(())
            }
            "Client.SetName" => {
                let id = target_id(request)?;
                let name: String = parse_field(result, "name")?;
                self.with_client_mut(id, |client| {
                    client_config_mut(client).name = name;
                });
                Ok(())
            }
            "Group.SetMute" => {
                let id = target_id(request)?;
                let mute: bool = parse_field(result, "mute")?;
                self.with_group_mut(id, |group| group.muted = Some(mute));
                Ok(())
            }
            "Group.SetStream" => {
                let id = target_id(request)?;
                let stream_id: String = parse_field(result, "stream_id")?;
                self.with_group_mut(id, |group| group.stream_id = Some(stream_id));
                Ok(())
            }
            "Group.SetName" => {
                let id = target_id(request)?;
                let name: String = parse_field(result, "name")?;
                self.with_group_mut(id, |group| group.name = Some(name));
                Ok(())
            }
            // The two methods whose result carries no state: nothing to
            // apply, and the response still releases the request's pending
            // entry upstream.
            "Server.GetRPCVersion" | "Stream.Control" => Ok(()),
            // A JSON-RPC method name is an open key space the type system
            // cannot close, so this catch-all stays: every method
            // `RpcRequests` builds has an arm above, and mbv builds no
            // other, so no request reaches it today. A builder added
            // without its arm here lands here, and the log names it instead
            // of letting the variant vanish silently; the held state keeps
            // what it held.
            _ => {
                tracing::debug!(
                    name: "snapcast.response_without_dispatch_arm",
                    target: "snapcast",
                    method = request.method,
                    "response for a method with no apply_response arm"
                );
                Ok(())
            }
        }
    }

    /// Overwrite the client whose id matches, wherever its group holds it.
    fn replace_client(&mut self, client: &Snapclient) {
        self.with_client_mut(&client.id, |slot| *slot = client.clone());
    }

    /// Update the client with this id, wherever its group holds it.
    fn with_client_mut(&mut self, id: &str, update: impl FnOnce(&mut Snapclient)) {
        let Some(group) = self
            .server
            .groups
            .iter_mut()
            .find(|group| group.clients.iter().any(|client| client.id == id))
        else {
            return;
        };
        if let Some(client) = group.clients.iter_mut().find(|client| client.id == id) {
            update(client);
        }
    }

    /// Update the group with this id.
    fn with_group_mut(&mut self, id: &str, update: impl FnOnce(&mut SnapGroup)) {
        if let Some(group) = self.server.groups.iter_mut().find(|group| group.id == id) {
            update(group);
        }
    }

    /// Update the stream with this id.
    fn with_stream_mut(&mut self, id: &str, update: impl FnOnce(&mut SnapStream)) {
        if let Some(stream) = self
            .server
            .streams
            .iter_mut()
            .find(|stream| stream.id == id)
        {
            update(stream);
        }
    }

    /// Replace the stream with this id, or add it when no stream holds it.
    fn upsert_stream(&mut self, stream: &SnapStream) {
        match self
            .server
            .streams
            .iter_mut()
            .find(|slot| slot.id == stream.id)
        {
            Some(slot) => *slot = stream.clone(),
            None => self.server.streams.push(stream.clone()),
        }
    }
}

/// The config block a `Client.On*` notification may need to create.
fn client_config_mut(client: &mut Snapclient) -> &mut SnapclientConfig {
    client.config.get_or_insert_with(|| SnapclientConfig {
        name: String::new(),
        volume: None,
        latency: None,
    })
}

/// `Stream.OnProperties` carries the full `properties` object, the changed
/// `metadata` alone, or both. The properties object replaces the stream's;
/// a metadata-only update merges into the properties the stream already has.
fn apply_stream_properties(
    stream: &mut SnapStream,
    properties: Option<StreamProperties>,
    metadata: Option<Value>,
) {
    if let Some(properties) = properties {
        stream.properties = Some(properties);
    }
    if let Some(metadata) = metadata {
        let config = stream.properties.get_or_insert(StreamProperties {
            can_go_next: None,
            can_go_previous: None,
            can_play: None,
            can_pause: None,
            can_seek: None,
            can_control: None,
            metadata: None,
        });
        config.metadata = Some(metadata);
    }
}

/// The target id of a scalar setter's pending request.
fn target_id(request: &PendingRequest) -> Result<&str, SnapcastError> {
    request
        .ids
        .first()
        .map(String::as_str)
        .ok_or_else(|| SnapcastError::malformed(format!("{} names no target id", request.method)))
}

/// Parse one response field as the type the method's payload carries.
fn parse_field<T: DeserializeOwned>(result: &Value, field: &str) -> Result<T, SnapcastError> {
    let value = result.get(field).cloned().unwrap_or(Value::Null);
    serde_json::from_value(value)
        .map_err(|error| SnapcastError::malformed(format!("{field}: {error}")))
}
