//! The outbound request builders: one builder per named Snapserver method,
//! each carrying the method name and params the wire carries. The id and name
//! samples come from Snapcast's `doc/json_rpc_api/control.md`.

use mbv_snapcast::{RpcRequest, RpcRequests, StreamControlCommand, batch};
use rstest::rstest;
use serde_json::{Value, json};

/// Builds one request per table row, with the args that row expects on the
/// wire.
type Build = fn(&mut RpcRequests) -> RpcRequest;

fn server_get_rpc_version(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.server_get_rpc_version()
}

fn server_get_status(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.server_get_status()
}

fn client_set_volume(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.client_set_volume("00:21:6a:7d:74:fc", true, 74)
}

fn client_set_latency(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.client_set_latency("00:21:6a:7d:74:fc#2", 10)
}

fn client_set_name(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.client_set_name("00:21:6a:7d:74:fc#2", "Laptop")
}

fn group_set_mute(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.group_set_mute("4dcc4e3b-c699-a04b-7f0c-8260d23c43e1", true)
}

fn group_set_stream(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.group_set_stream("4dcc4e3b-c699-a04b-7f0c-8260d23c43e1", "stream 1")
}

fn group_set_clients(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.group_set_clients(
        "4dcc4e3b-c699-a04b-7f0c-8260d23c43e1",
        &[
            "00:21:6a:7d:74:fc#2".to_owned(),
            "00:21:6a:7d:74:fc".to_owned(),
        ],
    )
}

fn group_set_name(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.group_set_name("4dcc4e3b-c699-a04b-7f0c-8260d23c43e1", "GroundFloor")
}

fn server_delete_client(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.server_delete_client("00:21:6a:7d:74:fc")
}

fn stream_control(rpc: &mut RpcRequests) -> RpcRequest {
    rpc.stream_control("Spotify", StreamControlCommand::Next)
}

/// Every builder the specs name, in one table: its method name and its
/// params. `Client.SetVolume` carries its `muted` value explicitly, because
/// the Snapserver replaces the whole volume object (design D4).
#[rstest]
#[case::server_get_rpc_version(server_get_rpc_version, "Server.GetRPCVersion", None)]
#[case::server_get_status(server_get_status, "Server.GetStatus", None)]
#[case::client_set_volume(
    client_set_volume,
    "Client.SetVolume",
    Some(json!({"id": "00:21:6a:7d:74:fc", "volume": {"muted": true, "percent": 74}})),
)]
#[case::client_set_latency(
    client_set_latency,
    "Client.SetLatency",
    Some(json!({"id": "00:21:6a:7d:74:fc#2", "latency": 10})),
)]
#[case::client_set_name(
    client_set_name,
    "Client.SetName",
    Some(json!({"id": "00:21:6a:7d:74:fc#2", "name": "Laptop"})),
)]
#[case::group_set_mute(
    group_set_mute,
    "Group.SetMute",
    Some(json!({"id": "4dcc4e3b-c699-a04b-7f0c-8260d23c43e1", "mute": true})),
)]
#[case::group_set_stream(
    group_set_stream,
    "Group.SetStream",
    Some(json!({"id": "4dcc4e3b-c699-a04b-7f0c-8260d23c43e1", "stream_id": "stream 1"})),
)]
#[case::group_set_clients(
    group_set_clients,
    "Group.SetClients",
    Some(json!({
        "id": "4dcc4e3b-c699-a04b-7f0c-8260d23c43e1",
        "clients": ["00:21:6a:7d:74:fc#2", "00:21:6a:7d:74:fc"],
    })),
)]
#[case::group_set_name(
    group_set_name,
    "Group.SetName",
    Some(json!({"id": "4dcc4e3b-c699-a04b-7f0c-8260d23c43e1", "name": "GroundFloor"})),
)]
#[case::server_delete_client(
    server_delete_client,
    "Server.DeleteClient",
    Some(json!({"id": "00:21:6a:7d:74:fc"})),
)]
#[case::stream_control(
    stream_control,
    "Stream.Control",
    Some(json!({"id": "Spotify", "command": "next", "params": {}})),
)]
fn builds_each_named_request(
    #[case] build: Build,
    #[case] method: &str,
    #[case] params: Option<Value>,
) {
    let mut rpc = RpcRequests::new();
    let request = build(&mut rpc);
    assert_eq!(request.method(), method);
    assert_eq!(request.params(), params.as_ref());
}

/// `batch` serialises each request's frame into one JSON array, the form a
/// group-volume change sends.
#[test]
fn batch_is_a_json_array_of_frames() {
    let mut rpc = RpcRequests::new();
    let requests = vec![rpc.server_get_rpc_version(), rpc.server_get_status()];
    let expected = json!([
        {"id": 1, "jsonrpc": "2.0", "method": "Server.GetRPCVersion"},
        {"id": 2, "jsonrpc": "2.0", "method": "Server.GetStatus"},
    ]);
    assert_eq!(batch(&requests), expected);
}
