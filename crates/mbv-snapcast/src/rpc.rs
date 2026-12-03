//! Build the Snapserver JSON-RPC requests mbv sends: one builder per method
//! the specs name, each with a `u64` request id from one counter, and the
//! batch form for a change that covers several Snapclients.

use serde_json::{Value, json};

/// A playback command for one Snapserver stream, sent with `Stream.Control`.
/// A stream row shows each control only when its properties allow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamControlCommand {
    Play,
    Pause,
    Next,
    Previous,
}

impl StreamControlCommand {
    fn as_str(self) -> &'static str {
        match self {
            Self::Play => "play",
            Self::Pause => "pause",
            Self::Next => "next",
            Self::Previous => "previous",
        }
    }
}

/// One built request: its `id`, its method name, its params, and the slider
/// property it coalesces for.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcRequest {
    id: u64,
    method: &'static str,
    params: Option<Value>,
    slider: Option<&'static str>,
}

impl RpcRequest {
    /// The request's `id`, the value a response answers with.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The JSON-RPC method name, as the wire carries it.
    #[must_use]
    pub fn method(&self) -> &'static str {
        self.method
    }

    /// The slider property this request coalesces for, `None` for every
    /// one-shot request (a mute toggle, a rename, a move): its response or
    /// error releases no coalescing slot, so a slider drag that rides along
    /// keeps its pending value.
    #[must_use]
    pub fn slider(&self) -> Option<&'static str> {
        self.slider
    }

    /// Mark this request as the one a slider's coalescing machine waits on.
    /// Only the send paths a slider value drives mark it.
    #[must_use]
    pub fn coalesced(mut self, property: &'static str) -> Self {
        self.slider = Some(property);
        self
    }

    /// The request params, `None` when the method takes none.
    #[must_use]
    pub fn params(&self) -> Option<&Value> {
        self.params.as_ref()
    }

    /// The full JSON-RPC frame, ready for the WebSocket.
    #[must_use]
    pub fn frame(&self) -> Value {
        let mut frame = json!({
            "id": self.id,
            "jsonrpc": "2.0",
            "method": self.method,
        });
        if let Some(params) = &self.params {
            frame["params"] = params.clone();
        }
        frame
    }
}

/// One JSON-RPC batch frame: a JSON array carrying each request's frame, so a
/// change that covers several Snapclients goes out as one send.
#[must_use]
pub fn batch(requests: &[RpcRequest]) -> Value {
    Value::Array(requests.iter().map(RpcRequest::frame).collect())
}

/// The request builders, each named for the method it builds. Every method the
/// specs name is here and no other: mbv changes a Snapserver only by user
/// request, and it never adds or removes a Snapcast stream. Each request
/// takes its `u64` id from one counter, so a response can be matched to the
/// pending request it answers.
#[derive(Debug)]
pub struct RpcRequests {
    next_id: u64,
}

impl RpcRequests {
    /// A builder whose first request id is 1.
    #[must_use]
    pub fn new() -> Self {
        Self { next_id: 1 }
    }

    /// `Server.GetRPCVersion`: the version handshake, first on connect.
    pub fn server_get_rpc_version(&mut self) -> RpcRequest {
        self.request("Server.GetRPCVersion", None)
    }

    /// `Server.GetStatus`: the full server state, second on connect.
    pub fn server_get_status(&mut self) -> RpcRequest {
        self.request("Server.GetStatus", None)
    }

    /// `Client.SetVolume` for one Snapclient. `muted` is the Snapclient's
    /// current mute, carried unchanged: the Snapserver replaces the whole
    /// volume object, so a request that cleared `muted` would unmute the
    /// room. A volume change never changes mute.
    pub fn client_set_volume(&mut self, id: &str, muted: bool, percent: i64) -> RpcRequest {
        self.request(
            "Client.SetVolume",
            Some(json!({ "id": id, "volume": { "muted": muted, "percent": percent } })),
        )
    }

    /// `Client.SetLatency` for one Snapclient, in milliseconds.
    pub fn client_set_latency(&mut self, id: &str, latency_ms: i64) -> RpcRequest {
        self.request(
            "Client.SetLatency",
            Some(json!({ "id": id, "latency": latency_ms })),
        )
    }

    /// `Client.SetName` for one Snapclient.
    pub fn client_set_name(&mut self, id: &str, name: &str) -> RpcRequest {
        self.request("Client.SetName", Some(json!({ "id": id, "name": name })))
    }

    /// `Group.SetMute` for one group.
    pub fn group_set_mute(&mut self, id: &str, mute: bool) -> RpcRequest {
        self.request("Group.SetMute", Some(json!({ "id": id, "mute": mute })))
    }

    /// `Group.SetStream`: the stream one group listens to.
    pub fn group_set_stream(&mut self, id: &str, stream_id: &str) -> RpcRequest {
        self.request(
            "Group.SetStream",
            Some(json!({ "id": id, "stream_id": stream_id })),
        )
    }

    /// `Group.SetClients`: the full member list of one group. The Snapserver
    /// moves each named Snapclient into it and out of its old group.
    pub fn group_set_clients(&mut self, id: &str, clients: &[String]) -> RpcRequest {
        self.request(
            "Group.SetClients",
            Some(json!({ "id": id, "clients": clients })),
        )
    }

    /// `Group.SetName` for one group.
    pub fn group_set_name(&mut self, id: &str, name: &str) -> RpcRequest {
        self.request("Group.SetName", Some(json!({ "id": id, "name": name })))
    }

    /// `Stream.Control`: one playback command for one stream.
    pub fn stream_control(&mut self, stream_id: &str, command: StreamControlCommand) -> RpcRequest {
        self.request(
            "Stream.Control",
            Some(json!({
                "id": stream_id,
                "command": command.as_str(),
                "params": {},
            })),
        )
    }

    fn request(&mut self, method: &'static str, params: Option<Value>) -> RpcRequest {
        let id = self.next_id;
        self.next_id += 1;
        RpcRequest {
            id,
            method,
            params,
            slider: None,
        }
    }
}

impl Default for RpcRequests {
    fn default() -> Self {
        Self::new()
    }
}
