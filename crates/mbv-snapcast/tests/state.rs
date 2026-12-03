//! Public update contracts for the held Snapserver state: each notification
//! and each response shape applies the way the Snapserver control docs say.

use serde_json::{Value, json};

use mbv_snapcast::{
    Notification, PendingRequest, RpcRequests, SnapServer, SnapState, SnapStream, SnapVolume,
    Snapclient,
};
use rstest::rstest;

// Two groups, two connected clients, two streams: the base fixture every
// test starts from.
const TWO_GROUPS: &str = r#"{
    "groups": [
        {
            "id": "g1",
            "clients": [
                {"id": "c1", "config": {"name": "Old", "volume": {"muted": false, "percent": 30}}, "connected": true}
            ],
            "muted": false,
            "name": "Ground",
            "stream_id": "stream 1"
        },
        {
            "id": "g2",
            "clients": [
                {"id": "c2", "config": {"name": "Kitchen", "volume": {"muted": false, "percent": 40}}, "connected": true}
            ],
            "muted": false,
            "name": "Upstairs",
            "stream_id": "stream 2"
        }
    ],
    "streams": [
        {"id": "stream 1", "status": "playing"},
        {"id": "stream 2", "status": "idle"}
    ]
}"#;

// A server object nothing in `TWO_GROUPS` matches, for whole-state
// replacement.
const OTHER_SERVER: &str = r#"{"groups":[{"id":"g9","clients":[{"id":"c9","config":{"name":"New","volume":{"muted":false,"percent":77}},"connected":true}],"muted":false,"name":"New group","stream_id":"stream 9"}],"streams":[{"id":"stream 9","status":"idle"}]}"#;

// The `Client.OnConnect` payload for a known client that rejoined with new
// volume and name.
const CLIENT_RECONNECTED: &str = r#"{"id":"c1","config":{"name":"Laptop","volume":{"muted":false,"percent":60}},"connected":true}"#;

// The `Client.OnDisconnect` payload for a known client: it stays listed and
// carries `connected: false`.
const CLIENT_DISCONNECTED: &str = r#"{"id":"c1","config":{"name":"Old","volume":{"muted":false,"percent":30}},"connected":false,"lastSeen":{"sec":9,"usec":0}}"#;

fn state() -> SnapState {
    let server: SnapServer = serde_json::from_str(TWO_GROUPS).expect("server fixture parses");
    SnapState { server }
}

fn client(json: &str) -> Snapclient {
    serde_json::from_str(json).expect("client fixture parses")
}

fn other_server() -> SnapServer {
    serde_json::from_str(OTHER_SERVER).expect("server fixture parses")
}

fn client_volume(state: &SnapState, client_id: &str) -> i64 {
    state
        .server
        .groups
        .iter()
        .find_map(|group| group.clients.iter().find(|client| client.id == client_id))
        .and_then(|client| client.config.as_ref())
        .and_then(|config| config.volume.as_ref())
        .map(|volume| volume.percent)
        .expect("client holds a volume")
}

fn client_name<'a>(state: &'a SnapState, client_id: &'a str) -> &'a str {
    state
        .server
        .groups
        .iter()
        .find_map(|group| group.clients.iter().find(|client| client.id == client_id))
        .and_then(|client| client.config.as_ref())
        .map(|config| config.name.as_str())
        .expect("client holds a config")
}

fn client_connected(state: &SnapState, client_id: &str) -> bool {
    state
        .server
        .groups
        .iter()
        .find_map(|group| group.clients.iter().find(|client| client.id == client_id))
        .and_then(|client| client.connected)
        .expect("client reports connected")
}

fn stream_status<'a>(state: &'a SnapState, stream_id: &'a str) -> &'a str {
    state
        .server
        .streams
        .iter()
        .find(|stream| stream.id == stream_id)
        .and_then(|stream| stream.status.as_deref())
        .expect("stream reports a status")
}

#[test]
fn volume_notification_updates_the_named_client() {
    let mut snap = state();
    snap.apply(&Notification::ClientOnVolumeChanged {
        id: "c1".into(),
        volume: SnapVolume {
            percent: 74,
            muted: false,
        },
    });
    assert_eq!(client_volume(&snap, "c1"), 74);
    assert_eq!(client_volume(&snap, "c2"), 40, "other client unchanged");
}

#[test]
fn connect_notification_replaces_the_client() {
    let mut snap = state();
    let fresh = client(CLIENT_RECONNECTED);
    snap.apply(&Notification::ClientOnConnect {
        id: fresh.id.clone(),
        client: fresh,
    });
    assert_eq!(client_volume(&snap, "c1"), 60);
    assert_eq!(client_name(&snap, "c1"), "Laptop");
}

#[test]
fn disconnect_notification_replaces_the_client() {
    let mut snap = state();
    let gone = client(CLIENT_DISCONNECTED);
    snap.apply(&Notification::ClientOnDisconnect {
        id: gone.id.clone(),
        client: gone,
    });
    assert!(
        !client_connected(&snap, "c1"),
        "the disconnected client stays listed"
    );
}

#[test]
fn stream_on_update_replaces_the_stream() {
    let mut snap = state();
    let stream: SnapStream =
        serde_json::from_str(r#"{"id":"stream 1","status":"idle","properties":{"canPlay":true}}"#)
            .expect("stream fixture parses");
    snap.apply(&Notification::StreamOnUpdate {
        id: "stream 1".into(),
        stream,
    });
    assert_eq!(stream_status(&snap, "stream 1"), "idle");
}

#[test]
fn server_on_update_replaces_the_whole_state() {
    let mut snap = state();
    let other = other_server();
    snap.apply(&Notification::ServerOnUpdate {
        server: other.clone(),
    });
    assert_eq!(snap.server, other);
}

#[test]
fn group_set_clients_response_replaces_the_whole_state() {
    let mut snap = state();
    let request = PendingRequest {
        method: "Group.SetClients",
        ids: vec!["g1".to_owned()],
        slider: None,
        volume_muted: None,
    };
    let result =
        json!({ "server": serde_json::from_str::<Value>(OTHER_SERVER).expect("fixture parses") });
    snap.apply_response(&request, &result)
        .expect("response applies");
    assert_eq!(snap.server, other_server());
}

#[test]
fn volume_response_applies_like_its_notification() {
    let mut snap = state();
    let request = PendingRequest {
        method: "Client.SetVolume",
        ids: vec!["c1".to_owned()],
        slider: None,
        volume_muted: None,
    };
    let result = json!({ "volume": {"muted": false, "percent": 74} });
    snap.apply_response(&request, &result)
        .expect("response applies");
    assert_eq!(client_volume(&snap, "c1"), 74);
}

#[test]
fn pending_request_carries_method_and_target_ids() {
    let mut builders = RpcRequests::new();
    let request = builders.group_set_clients("g1", &[String::from("c1"), String::from("c2")]);
    let pending = PendingRequest::of(&request);
    assert_eq!(pending.method, "Group.SetClients");
    assert_eq!(pending.ids, ["g1", "c1", "c2"]);
}

/// Owns the no-state response contract: a response to a method whose result
/// carries no state (`Server.GetRPCVersion`, `Stream.Control`) applies as a
/// no-op — the held state keeps what it held, and the response is no error.
#[rstest]
#[case::rpc_version("Server.GetRPCVersion", json!({"major": 2, "minor": 0}))]
#[case::stream_control("Stream.Control", json!({"stream": {"id": "stream 1"}}))]
fn a_no_state_response_applies_as_a_no_op(#[case] method: &'static str, #[case] result: Value) {
    let mut snap = state();
    let before = snap.server.clone();
    let request = PendingRequest {
        method,
        ids: Vec::new(),
        slider: None,
        volume_muted: None,
    };
    snap.apply_response(&request, &result)
        .expect("a no-state response is no error");
    assert_eq!(snap.server, before);
}
