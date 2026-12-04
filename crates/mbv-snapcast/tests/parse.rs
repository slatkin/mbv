//! Public parse contract for the Snapserver inbound frame parser.
//!
//! The samples are copied from Snapcast's `doc/json_rpc_api/control.md`
//! (unmodified where marked). The properties-bearing status is built from the
//! stream-plugin `GetProperties` shape documented in the same tree.

use mbv_snapcast::{
    Inbound, Notification, RpcId, SnapServer, SnapStream, SnapcastError, parse_frame,
};
use rstest::rstest;

// From control.md, "Server.GetStatus" response sample. Its streams carry no
// `properties` object (the stream-plugin shape had not landed in this doc).
const SERVER_GET_STATUS_RESPONSE: &str = r#"{"id":1,"jsonrpc":"2.0","result":{"server":{"groups":[{"clients":[{"config":{"instance":2,"latency":6,"name":"123 456","volume":{"muted":false,"percent":48}},"connected":true,"host":{"arch":"x86_64","ip":"127.0.0.1","mac":"00:21:6a:7d:74:fc","name":"T400","os":"Linux Mint 17.3 Rosa"},"id":"00:21:6a:7d:74:fc#2","lastSeen":{"sec":1488025696,"usec":578142},"snapclient":{"name":"Snapclient","protocolVersion":2,"version":"0.10.0"}},{"config":{"instance":1,"latency":0,"name":"","volume":{"muted":false,"percent":81}},"connected":true,"host":{"arch":"x86_64","ip":"192.168.0.54","mac":"00:21:6a:7d:74:fc","name":"T400","os":"Linux Mint 17.3 Rosa"},"id":"00:21:6a:7d:74:fc","lastSeen":{"sec":1488025696,"usec":611255},"snapclient":{"name":"Snapclient","protocolVersion":2,"version":"0.10.0"}}],"id":"4dcc4e3b-c699-a04b-7f0c-8260d23c43e1","muted":false,"name":"","stream_id":"stream 2"}],"server":{"host":{"arch":"x86_64","ip":"","mac":"","name":"T400","os":"Linux Mint 17.3 Rosa"},"snapserver":{"controlProtocolVersion":1,"name":"Snapserver","protocolVersion":1,"version":"0.10.0"}},"streams":[{"id":"stream 1","status":"idle","uri":{"fragment":"","host":"","path":"/tmp/snapfifo","query":{"chunk_ms":"20","codec":"flac","name":"stream 1","sampleformat":"48000:16:2"},"raw":"pipe:///tmp/snapfifo?name=stream 1","scheme":"pipe"}},{"id":"stream 2","status":"idle","uri":{"fragment":"","host":"","path":"/tmp/snapfifo","query":{"chunk_ms":"20","codec":"flac","name":"stream 2","sampleformat":"48000:16:2"},"raw":"pipe:///tmp/snapfifo?name=stream 2","scheme":"pipe"}}]}}}"#;

// From control.md, "Client.OnConnect" notification sample.
const CLIENT_ON_CONNECT: &str = r#"{"jsonrpc":"2.0","method":"Client.OnConnect","params":{"client":{"config":{"instance":1,"latency":0,"name":"","volume":{"muted":false,"percent":81}},"connected":true,"host":{"arch":"x86_64","ip":"192.168.0.54","mac":"00:21:6a:7d:74:fc","name":"T400","os":"Linux Mint 17.3 Rosa"},"id":"00:21:6a:7d:74:fc","lastSeen":{"sec":1488025524,"usec":876332},"snapclient":{"name":"Snapclient","protocolVersion":2,"version":"0.10.0"}},"id":"00:21:6a:7d:74:fc"}}"#;

// From control.md, "Client.OnVolumeChanged" notification sample.
const CLIENT_ON_VOLUME_CHANGED: &str = r#"{"jsonrpc":"2.0","method":"Client.OnVolumeChanged","params":{"id":"00:21:6a:7d:74:fc","volume":{"muted":false,"percent":74}}}"#;

// From control.md, "Group.OnMute" notification sample.
const GROUP_ON_MUTE: &str = r#"{"jsonrpc":"2.0","method":"Group.OnMute","params":{"id":"4dcc4e3b-c699-a04b-7f0c-8260d23c43e1","mute":true}}"#;

// From control.md, "Stream.OnUpdate" notification sample.
const STREAM_ON_UPDATE: &str = r#"{"jsonrpc":"2.0","method":"Stream.OnUpdate","params":{"id":"stream 1","stream":{"id":"stream 1","status":"idle","uri":{"fragment":"","host":"","path":"/tmp/snapfifo","query":{"chunk_ms":"20","codec":"flac","name":"stream 1","sampleformat":"48000:16:2"},"raw":"pipe:///tmp/snapfifo?name=stream 1","scheme":"pipe"}}}}"#;

// From control.md, "Server.OnUpdate" notification sample (same server object
// shape as "Server.GetStatus").
const SERVER_ON_UPDATE: &str = r#"{"jsonrpc":"2.0","method":"Server.OnUpdate","params":{"server":{"groups":[{"clients":[{"config":{"instance":2,"latency":6,"name":"123 456","volume":{"muted":false,"percent":48}},"connected":true,"host":{"arch":"x86_64","ip":"127.0.0.1","mac":"00:21:6a:7d:74:fc","name":"T400","os":"Linux Mint 17.3 Rosa"},"id":"00:21:6a:7d:74:fc#2","lastSeen":{"sec":1488025751,"usec":654777},"snapclient":{"name":"Snapclient","protocolVersion":2,"version":"0.10.0"}}],"id":"4dcc4e3b-c699-a04b-7f0c-8260d23c43e1","muted":false,"name":"","stream_id":"stream 2"}],"server":{"host":{"arch":"x86_64","ip":"","mac":"","name":"T400","os":"Linux Mint 17.3 Rosa"},"snapserver":{"controlProtocolVersion":1,"name":"Snapserver","protocolVersion":1,"version":"0.10.0"}},"streams":[{"id":"stream 1","status":"idle","uri":{"fragment":"","host":"","path":"/tmp/snapfifo","query":{"chunk_ms":"20","codec":"flac","name":"stream 1","sampleformat":"48000:16:2"},"raw":"pipe:///tmp/snapfifo?name=stream 1","scheme":"pipe"}},{"id":"stream 2","status":"idle","uri":{"fragment":"","host":"","path":"/tmp/snapfifo","query":{"chunk_ms":"20","codec":"flac","name":"stream 2","sampleformat":"48000:16:2"},"raw":"pipe:///tmp/snapfifo?name=stream 2","scheme":"pipe"}}]}}}"#;

// From control.md, "Stream.OnProperties" notification sample.
const STREAM_ON_PROPERTIES_METADATA: &str = r#"{"jsonrpc":"2.0","method":"Stream.OnProperties","params":{"id":"stream 1","metadata":{"album":"some album","artist":["some artist"],"track":"some track"}}}"#;

// The stream-plugin `GetProperties` result shape (control.md's stream_plugin
// sibling doc), as a stream's `properties` object inside a status.
const STATUS_WITH_PROPERTIES: &str = r#"{"id":1,"jsonrpc":"2.0","result":{"server":{"groups":[],"streams":[{"id":"stream 1","status":"playing","properties":{"canControl":true,"canGoNext":true,"canGoPrevious":true,"canPause":true,"canPlay":true,"canSeek":true,"loopStatus":"none","metadata":{"album":"Doldinger","albumArtist":["Klaus Doldinger's Passport"],"artUrl":"http://coverartarchive.org/release/0d4ff56b-2a2b-43b5-bf99-063cac1599e5/16940576164-250.jpg","artist":["Klaus Doldinger's Passport feat. Nils Landgren"],"contentCreated":"2016","duration":305.2929992675781,"genre":["Jazz"],"musicbrainzAlbumId":"0d4ff56b-2a2b-43b5-bf99-063cac1599e5","title":"Soul Town","trackId":"7","trackNumber":6,"url":"Klaus Doldinger's Passport - Doldinger (2016)/06 - Soul Town.mp3"},"playbackStatus":"playing","position":72.79499816894531,"shuffle":false,"volume":97,"mute":false}}]}}}"#;

// The JSON-RPC 2.0 generic error object sample from control.md.
const GENERIC_ERROR: &str =
    r#"{"id":1,"jsonrpc":"2.0","error":{"code":-32700,"message":"Parse error"}}"#;

fn single(text: &str) -> Inbound {
    let messages = parse_frame(text).expect("frame parses");
    assert_eq!(messages.len(), 1, "single frame yields one entry");
    messages.into_iter().next().expect("one entry")
}

#[test]
fn parses_server_get_status_sample() {
    let Inbound::Response { id, result } = single(SERVER_GET_STATUS_RESPONSE) else {
        panic!("expected a response");
    };
    assert_eq!(id, RpcId::Number(1));
    let server: SnapServer =
        serde_json::from_value(result["server"].clone()).expect("server object");
    assert_eq!(server.groups.len(), 1);
    assert_eq!(
        server.groups[0].stream_id.as_deref(),
        Some("stream 2"),
        "group stream reference"
    );
    assert_eq!(server.groups[0].clients.len(), 2);
    assert_eq!(server.groups[0].clients[0].id, "00:21:6a:7d:74:fc#2");
    let volume = server.groups[0].clients[0]
        .config
        .as_ref()
        .and_then(|config| config.volume.as_ref())
        .expect("client volume");
    assert_eq!(volume.percent, 48);
    assert!(!volume.muted);
    assert_eq!(server.streams.len(), 2);
    assert_eq!(server.streams[0].id, "stream 1");
}

#[test]
fn parses_status_with_no_stream_properties() {
    // The GetStatus sample's streams predate the `properties` object: a
    // missing properties field must be None, not an error.
    let Inbound::Response { result, .. } = single(SERVER_GET_STATUS_RESPONSE) else {
        panic!("expected a response");
    };
    let server: SnapServer =
        serde_json::from_value(result["server"].clone()).expect("server object");
    assert!(
        server
            .streams
            .iter()
            .all(|stream| stream.properties.is_none())
    );
}

#[test]
fn parses_stream_properties_with_can_flags_and_metadata() {
    let Inbound::Response { result, .. } = single(STATUS_WITH_PROPERTIES) else {
        panic!("expected a response");
    };
    let server: SnapServer =
        serde_json::from_value(result["server"].clone()).expect("server object");
    let stream: &SnapStream = &server.streams[0];
    let properties = stream.properties.as_ref().expect("stream properties");
    assert_eq!(properties.can_play, Some(true));
    assert_eq!(properties.can_control, Some(true));
    assert_eq!(properties.can_go_next, Some(true));
    assert_eq!(properties.can_go_previous, Some(true));
    assert_eq!(properties.can_pause, Some(true));
    assert_eq!(properties.can_seek, Some(true));
    let metadata = properties.metadata.as_ref().expect("stream metadata");
    assert_eq!(metadata["album"], "Doldinger");
    assert_eq!(metadata["trackNumber"], 6);
}

#[test]
fn parses_client_on_connect_sample() {
    let Inbound::Notification(Notification::ClientOnConnect { id, client }) =
        single(CLIENT_ON_CONNECT)
    else {
        panic!("expected a Client.OnConnect notification");
    };
    assert_eq!(id, "00:21:6a:7d:74:fc");
    assert_eq!(client.id, "00:21:6a:7d:74:fc");
    assert_eq!(client.connected, Some(true));
    assert_eq!(
        client.host.as_ref().and_then(|host| host.name.as_deref()),
        Some("T400")
    );
}

#[test]
fn parses_client_on_volume_changed_sample() {
    let Inbound::Notification(Notification::ClientOnVolumeChanged { id, volume }) =
        single(CLIENT_ON_VOLUME_CHANGED)
    else {
        panic!("expected a Client.OnVolumeChanged notification");
    };
    assert_eq!(id, "00:21:6a:7d:74:fc");
    assert_eq!(volume.percent, 74);
    assert!(!volume.muted);
}

#[test]
fn parses_group_on_mute_sample() {
    let Inbound::Notification(Notification::GroupOnMute { id, mute }) = single(GROUP_ON_MUTE)
    else {
        panic!("expected a Group.OnMute notification");
    };
    assert_eq!(id, "4dcc4e3b-c699-a04b-7f0c-8260d23c43e1");
    assert!(mute);
}

#[test]
fn parses_stream_on_update_sample() {
    let Inbound::Notification(Notification::StreamOnUpdate { id, stream }) =
        single(STREAM_ON_UPDATE)
    else {
        panic!("expected a Stream.OnUpdate notification");
    };
    assert_eq!(id, "stream 1");
    assert_eq!(stream.id, "stream 1");
    assert_eq!(stream.status.as_deref(), Some("idle"));
    assert!(stream.properties.is_none());
}

#[test]
fn parses_server_on_update_sample() {
    let Inbound::Notification(Notification::ServerOnUpdate { server }) = single(SERVER_ON_UPDATE)
    else {
        panic!("expected a Server.OnUpdate notification");
    };
    assert_eq!(server.groups.len(), 1);
    assert_eq!(server.streams.len(), 2);
}

#[test]
fn parses_stream_on_properties_with_metadata_only() {
    let Inbound::Notification(Notification::StreamOnProperties {
        id,
        properties,
        metadata,
    }) = single(STREAM_ON_PROPERTIES_METADATA)
    else {
        panic!("expected a Stream.OnProperties notification");
    };
    assert_eq!(id, "stream 1");
    assert!(properties.is_none(), "older shape carries metadata only");
    let metadata = metadata.expect("stream metadata");
    assert_eq!(metadata["track"], "some track");
}

#[test]
fn parses_error_response_sample() {
    let Inbound::Error { id, code, message } = single(GENERIC_ERROR) else {
        panic!("expected an error object");
    };
    assert_eq!(id, RpcId::Number(1));
    assert_eq!(code, -32700);
    assert_eq!(message, "Parse error");
}

#[test]
fn parses_batch_in_order() {
    let batch =
        format!(r"[{GENERIC_ERROR},{CLIENT_ON_VOLUME_CHANGED},{SERVER_GET_STATUS_RESPONSE}]");
    let messages = parse_frame(&batch).expect("batch parses");
    assert_eq!(messages.len(), 3);
    assert!(matches!(messages[0], Inbound::Error { .. }));
    assert!(matches!(messages[1], Inbound::Notification(_)));
    assert!(matches!(messages[2], Inbound::Response { .. }));
}

#[test]
fn drops_unknown_notification_method() {
    let messages =
        parse_frame(r#"{"jsonrpc":"2.0","method":"Widget.OnSomething","params":{"id":"x"}}"#)
            .expect("unknown notification is dropped, not an error");
    assert_eq!(messages, [] as [Inbound; 0]);
}

#[test]
fn drops_unknown_notification_inside_batch() {
    let batch = format!(
        r#"[{{"jsonrpc":"2.0","method":"Widget.OnSomething","params":{{"id":"x"}}}},{CLIENT_ON_VOLUME_CHANGED}]"#
    );
    let messages = parse_frame(&batch).expect("batch parses");
    assert_eq!(messages.len(), 1);
    assert!(matches!(messages[0], Inbound::Notification(_)));
}

#[test]
fn malformed_frame_is_error() {
    let error = parse_frame("not json at all").expect_err("not JSON is malformed");
    assert!(matches!(error, SnapcastError::MalformedFrame { .. }));
}

#[test]
fn malformed_frame_without_json_shape_is_error() {
    let error = parse_frame(r#"{"jsonrpc":"2.0"}"#)
        .expect_err("a frame with no id and no method is malformed");
    assert!(matches!(error, SnapcastError::MalformedFrame { .. }));
}

/// Owns the single-frame answer contract (PR 1091 review, 2026-12-03): a
/// malformed single frame whose `id` is recoverable answers with a synthetic
/// error, the same way a malformed batch element does, so the request it
/// carried releases its coalescing slot instead of waiting forever behind
/// an unread frame.
#[test]
fn a_malformed_single_frame_with_an_id_answers_a_synthetic_error() {
    let messages = parse_frame(r#"{"id":9,"jsonrpc":"2.0"}"#).expect("the frame answers");
    assert_eq!(messages.len(), 1);
    let Inbound::Error { id, code, .. } = &messages[0] else {
        panic!("the malformed frame answers with a synthetic error");
    };
    assert_eq!(id, &RpcId::Number(9));
    assert_eq!(*code, -32600);
}

/// Owns the batch-isolation contract (PR 1091 review, 2026-12-03): a
/// malformed batch element never aborts its siblings — the good elements
/// still parse, and the malformed one is answered with a synthetic error
/// that carries its `id`, so the request it answered releases its
/// coalescing slot instead of waiting forever behind an unread frame.
#[test]
fn a_malformed_batch_element_does_not_abort_its_siblings() {
    // The first element is a response with an id but neither result nor
    // error: unreadable, but its id is recoverable.
    let batch = format!(r#"[{{"id":9,"jsonrpc":"2.0"}},{CLIENT_ON_VOLUME_CHANGED}]"#);
    let messages = parse_frame(&batch).expect("the good element still parses");
    assert_eq!(messages.len(), 2);
    let Inbound::Error { id, code, .. } = &messages[0] else {
        panic!("the malformed element answers with a synthetic error");
    };
    assert_eq!(id, &RpcId::Number(9));
    assert_eq!(*code, -32600);
    assert!(matches!(messages[1], Inbound::Notification(_)));
}

/// A malformed batch element with no recoverable `id` can answer nothing:
/// it is counted and dropped, and its siblings still parse.
#[test]
fn a_malformed_batch_element_without_an_id_drops_and_its_siblings_survive() {
    // A bare number is no JSON-RPC object and carries no id.
    let batch = format!(r"[7,{CLIENT_ON_VOLUME_CHANGED}]");
    let messages = parse_frame(&batch).expect("the good element still parses");
    assert_eq!(messages.len(), 1);
    assert!(matches!(messages[0], Inbound::Notification(_)));
}

/// Owns the wire-boundary percent clamp (PR 1091 review, 2026-12-03): a
/// server-supplied volume percent outside 0..=100 saturates into the range
/// where it enters the typed state, so the planners' i64 arithmetic on it
/// can neither wrap nor overflow.
#[rstest]
#[case::above("150", 100)]
#[case::below("-5", 0)]
fn a_wire_percent_outside_the_range_saturates_into_0_to_100(
    #[case] wire: &str,
    #[case] expected: i64,
) {
    let text = format!(
        r#"{{"jsonrpc":"2.0","method":"Client.OnVolumeChanged","params":{{"id":"c1","volume":{{"muted":false,"percent":{wire}}}}}}}"#
    );
    let Inbound::Notification(Notification::ClientOnVolumeChanged { volume, .. }) = single(&text)
    else {
        panic!("expected a Client.OnVolumeChanged notification");
    };
    assert_eq!(volume.percent, expected);
}
