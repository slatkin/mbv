//! The Snapcast intent requests (`add-snapcast-service` design D3): one
//! table pinning the method and params each intent sends through the
//! sender. The sender is the worker's test channel — no socket, no worker
//! thread — and its receiver observes every queued frame.

use super::*;
use mbv_snapcast::{
    Inbound, Notification, RpcId, SnapVolume, SnapcastEvent, SnapcastSender, StreamControlCommand,
};
use rstest::rstest;
use serde_json::{Value, json};

/// One intent invocation, so the table can name them uniformly.
enum Intent {
    ClientVolume {
        id: &'static str,
        percent: i64,
    },
    ToggleClientMute {
        id: &'static str,
    },
    GroupVolume {
        id: &'static str,
        percent: i64,
    },
    ToggleGroupMute {
        id: &'static str,
    },
    SetGroupStream {
        group: &'static str,
        stream: &'static str,
    },
    RenameClient {
        id: &'static str,
        name: &'static str,
    },
    RenameGroup {
        id: &'static str,
        name: &'static str,
    },
    SetLatency {
        id: &'static str,
        ms: i64,
    },
    MoveIntoGroup {
        ids: Vec<String>,
        group: &'static str,
    },
    MoveToOwnGroups {
        ids: Vec<String>,
    },
    StreamControl {
        stream: &'static str,
        command: StreamControlCommand,
    },
}

/// The fixture server: g1 "Kitchen" holds c1 (20 unmuted, latency 10), c2
/// (40 muted), and the disconnected c-off; g2 "Bedroom" holds c3 alone. Two
/// streams, s1 with control properties, metadata, and an artwork URL.
fn fixture_server() -> Value {
    json!({
        "groups": [
            {
                "id": "g1",
                "name": "Kitchen",
                "muted": false,
                "stream_id": "s1",
                "clients": [
                    { "id": "c1", "connected": true, "config": { "name": "One", "volume": { "muted": false, "percent": 20 }, "latency": 10 } },
                    { "id": "c2", "connected": true, "config": { "name": "Two", "volume": { "muted": true, "percent": 40 } } },
                    { "id": "c-off", "connected": false, "config": { "name": "Attic", "volume": { "muted": false, "percent": 30 } } }
                ]
            },
            {
                "id": "g2",
                "name": "Bedroom",
                "muted": false,
                "stream_id": "s1",
                "clients": [
                    { "id": "c3", "connected": true, "config": { "name": "Three", "volume": { "muted": false, "percent": 80 } } }
                ]
            }
        ],
        "streams": [
            { "id": "s1", "status": "playing", "properties": { "canPlay": true, "canControl": true, "metadata": { "artUrl": "http://art", "title": "Song" } } },
            { "id": "s2" }
        ]
    })
}

/// A Ready app whose Snapcast sender is the test channel: the worker's
/// generation gate passes and the injected server state is held.
fn ready_app() -> (App, std::sync::mpsc::Receiver<mbv_snapcast::Outbound>) {
    let mut app = tests::make_app_stub();
    let tag = app.snapcast_runtime.record_worker_start();
    let (sender, rx) = SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    let state = mbv_snapcast::SnapState {
        server: serde_json::from_value(fixture_server()).unwrap(),
    };
    app.snapcast_runtime
        .event_tx
        .send((tag, SnapcastEvent::Ready(state)))
        .unwrap();
    assert!(app.drain_snapcast_events());
    (app, rx)
}

/// Run one intent against the app.
fn invoke(app: &mut App, intent: &Intent) {
    match intent {
        Intent::ClientVolume { id, percent } => app.snapcast_set_client_volume(id, *percent),
        Intent::ToggleClientMute { id } => app.snapcast_toggle_client_mute(id),
        Intent::GroupVolume { id, percent } => app.snapcast_set_group_volume(id, *percent),
        Intent::ToggleGroupMute { id } => app.snapcast_toggle_group_mute(id),
        Intent::SetGroupStream { group, stream } => app.snapcast_set_group_stream(group, stream),
        Intent::RenameClient { id, name } => app.snapcast_rename_client(id, name),
        Intent::RenameGroup { id, name } => app.snapcast_rename_group(id, name),
        Intent::SetLatency { id, ms } => app.snapcast_set_client_latency(id, *ms),
        Intent::MoveIntoGroup { ids, group } => {
            app.snapcast_move_clients(ids, &crate::app::SnapcastMoveTarget::Group((*group).into()));
        }
        Intent::MoveToOwnGroups { ids } => {
            app.snapcast_move_clients(ids, &crate::app::SnapcastMoveTarget::OwnGroup);
        }
        Intent::StreamControl { stream, command } => app.snapcast_stream_control(stream, *command),
    }
}

/// Every (method, params) pair the sender queued, batch frames flattened
/// into their single requests.
fn sent_frames(rx: &std::sync::mpsc::Receiver<mbv_snapcast::Outbound>) -> Vec<(String, Value)> {
    let mut frames = Vec::new();
    while let Ok(outbound) = rx.try_recv() {
        let frame: Value = serde_json::from_str(outbound.frame_text().expect("frame")).unwrap();
        match frame {
            Value::Array(batch) => frames.extend(batch.iter().map(method_params)),
            frame => frames.push(method_params(&frame)),
        }
    }
    frames
}

fn method_params(frame: &Value) -> (String, Value) {
    (
        frame["method"].as_str().expect("method").to_owned(),
        frame.get("params").cloned().unwrap_or(Value::Null),
    )
}

/// One held Snapclient in a fixture server, so a helper can strip its
/// `volume` object.
fn client_json_mut<'a>(server: &'a mut Value, id: &str) -> &'a mut Value {
    server["groups"]
        .as_array_mut()
        .expect("groups")
        .iter_mut()
        .flat_map(|group| group["clients"].as_array_mut().expect("clients"))
        .find(|client| client["id"] == id)
        .expect("the fixture holds the id")
}

/// The fixture server without one Snapclient, as a report of the client
/// leaving would carry.
fn fixture_server_without_client(id: &str) -> Value {
    let mut server = fixture_server();
    server["groups"]
        .as_array_mut()
        .expect("groups")
        .iter_mut()
        .for_each(|group| {
            group["clients"]
                .as_array_mut()
                .expect("clients")
                .retain(|client| client["id"] != id);
        });
    server
}

/// A Ready app whose held state reports no volume for one Snapclient: the
/// server knows the client but omitted its `volume` object.
fn ready_app_without_volume(
    id: &'static str,
) -> (App, std::sync::mpsc::Receiver<mbv_snapcast::Outbound>) {
    let mut app = tests::make_app_stub();
    let tag = app.snapcast_runtime.record_worker_start();
    let (sender, rx) = SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    let mut server = fixture_server();
    client_json_mut(&mut server, id)["config"]
        .as_object_mut()
        .expect("config")
        .remove("volume");
    let state = mbv_snapcast::SnapState {
        server: serde_json::from_value(server).unwrap(),
    };
    app.snapcast_runtime
        .event_tx
        .send((tag, SnapcastEvent::Ready(state)))
        .unwrap();
    assert!(app.drain_snapcast_events());
    (app, rx)
}

/// Replace the held state with a fresh Ready carrying the full fixture, as
/// a later `Server.OnUpdate` would: the same clients, volume restored.
fn restate_from_fixture(app: &mut App) {
    let tag = app.snapcast_runtime.record_worker_start();
    let state = mbv_snapcast::SnapState {
        server: serde_json::from_value(fixture_server()).unwrap(),
    };
    app.snapcast_runtime
        .event_tx
        .send((tag, SnapcastEvent::Ready(state)))
        .unwrap();
    assert!(app.drain_snapcast_events());
}

/// Owns the wire contract of every Snapcast intent (design D3): each
/// intent sends the request the table pins — method and params — through
/// the runtime's sender.
#[rstest]
#[case::client_volume(
    Intent::ClientVolume { id: "c1", percent: 55 },
    vec![("Client.SetVolume", json!({ "id": "c1", "volume": { "muted": false, "percent": 55 } }))]
)]
#[case::toggle_client_mute(
    Intent::ToggleClientMute { id: "c1" },
    vec![("Client.SetVolume", json!({ "id": "c1", "volume": { "muted": true, "percent": 20 } }))]
)]
#[case::group_volume(
    Intent::GroupVolume { id: "g1", percent: 60 },
    vec![
        ("Client.SetVolume", json!({ "id": "c1", "volume": { "muted": false, "percent": 54 } })),
        ("Client.SetVolume", json!({ "id": "c2", "volume": { "muted": true, "percent": 66 } }))
    ]
)]
#[case::toggle_group_mute(
    Intent::ToggleGroupMute { id: "g1" },
    vec![("Group.SetMute", json!({ "id": "g1", "mute": true }))]
)]
#[case::set_group_stream(
    Intent::SetGroupStream { group: "g1", stream: "s2" },
    vec![("Group.SetStream", json!({ "id": "g1", "stream_id": "s2" }))]
)]
#[case::rename_client(
    Intent::RenameClient { id: "c1", name: "Patio" },
    vec![("Client.SetName", json!({ "id": "c1", "name": "Patio" }))]
)]
#[case::rename_group(
    Intent::RenameGroup { id: "g1", name: "Downstairs" },
    vec![("Group.SetName", json!({ "id": "g1", "name": "Downstairs" }))]
)]
#[case::set_latency(
    Intent::SetLatency { id: "c1", ms: 250 },
    vec![("Client.SetLatency", json!({ "id": "c1", "latency": 250 }))]
)]
#[case::move_into_group(
    Intent::MoveIntoGroup { ids: vec!["c1".to_owned()], group: "g2" },
    vec![("Group.SetClients", json!({ "id": "g2", "clients": ["c3", "c1"] }))]
)]
#[case::move_to_own_group(
    Intent::MoveToOwnGroups { ids: vec!["c2".to_owned()] },
    vec![("Group.SetClients", json!({ "id": "g1", "clients": ["c1", "c-off"] }))]
)]
#[case::stream_control(
    Intent::StreamControl { stream: "s1", command: StreamControlCommand::Pause },
    vec![("Stream.Control", json!({ "id": "s1", "command": "pause", "params": {} }))]
)]
fn intent_sends_its_request(#[case] intent: Intent, #[case] expected: Vec<(&str, Value)>) {
    let (mut app, rx) = ready_app();
    invoke(&mut app, &intent);
    let sent = sent_frames(&rx);
    let expected: Vec<(String, Value)> = expected
        .iter()
        .map(|(method, params)| ((*method).to_owned(), params.clone()))
        .collect();
    assert_eq!(sent, expected);
}

/// Contract: a Snapclient the server reports no volume for drops its
/// slider value — nothing goes out, and no `muted: false` default leaks
/// to the server (the request was built with the default and could
/// silently unmute the Snapclient).
#[test]
fn a_snapclient_without_a_reported_volume_drops_its_slider_value() {
    let (mut app, rx) = ready_app_without_volume("c1");

    app.snapcast_set_client_volume("c1", 55);

    assert_eq!(sent_frames(&rx), Vec::new());
}

/// Contract: a dropped slider value leaves no stuck coalescing slot —
/// the dropped submit's slot abandons, so the client's next drag goes out
/// at once once the server reports its volume again. Without the abandon
/// the slot waits for a response that never comes and every later drag
/// pends forever.
#[test]
fn a_dropped_value_leaves_no_stuck_slot() {
    let (mut app, rx) = ready_app_without_volume("c1");
    app.snapcast_set_client_volume("c1", 55);
    assert_eq!(sent_frames(&rx), Vec::new());

    restate_from_fixture(&mut app);
    app.snapcast_set_client_volume("c1", 66);

    assert_eq!(
        sent_frames(&rx),
        vec![(
            "Client.SetVolume".to_owned(),
            json!({ "id": "c1", "volume": { "muted": false, "percent": 66 } })
        )]
    );
}

/// Contract: a mute toggle carries the coalescing machine's effective
/// value for the client's volume key — the pending value while one waits —
/// not the held state's stale percent, so the server applies the toggle
/// at the value the drag ends on and the volume does not snap back.
#[test]
fn mute_toggle_carries_the_value_the_drag_waits_pending() {
    let (mut app, rx) = ready_app();
    app.snapcast_set_client_volume("c1", 30);
    app.snapcast_set_client_volume("c1", 70);
    assert_eq!(
        sent_frames(&rx),
        vec![(
            "Client.SetVolume".to_owned(),
            json!({ "id": "c1", "volume": { "muted": false, "percent": 30 } })
        )],
        "the drag's first value is in flight"
    );

    app.snapcast_toggle_client_mute("c1");

    assert_eq!(
        sent_frames(&rx),
        vec![(
            "Client.SetVolume".to_owned(),
            json!({ "id": "c1", "volume": { "muted": true, "percent": 70 } })
        )]
    );
}

/// Contract: with a value in flight and nothing pending, the mute toggle
/// carries that in-flight value — the newest value the server will have
/// applied. The no-slot fallback (the held state's percent) is the
/// `toggle_client_mute` case of the intent table above.
#[test]
fn mute_toggle_carries_the_inflight_value_when_nothing_waits_pending() {
    let (mut app, rx) = ready_app();
    app.snapcast_set_client_volume("c1", 30);
    assert_eq!(
        sent_frames(&rx),
        vec![(
            "Client.SetVolume".to_owned(),
            json!({ "id": "c1", "volume": { "muted": false, "percent": 30 } })
        )]
    );

    app.snapcast_toggle_client_mute("c1");

    assert_eq!(
        sent_frames(&rx),
        vec![(
            "Client.SetVolume".to_owned(),
            json!({ "id": "c1", "volume": { "muted": true, "percent": 30 } })
        )]
    );
}

/// Every sent frame with its JSON-RPC id, batch frames flattened, so a test
/// can answer one request's response to the sender.
fn sent_with_id(
    rx: &std::sync::mpsc::Receiver<mbv_snapcast::Outbound>,
) -> Vec<(u64, String, Value)> {
    let mut frames = Vec::new();
    while let Ok(outbound) = rx.try_recv() {
        let frame: Value = serde_json::from_str(outbound.frame_text().expect("frame")).unwrap();
        match frame {
            Value::Array(batch) => frames.extend(batch.iter().map(frame_with_id)),
            frame => frames.push(frame_with_id(&frame)),
        }
    }
    frames
}

fn frame_with_id(frame: &Value) -> (u64, String, Value) {
    (
        frame["id"].as_u64().expect("numeric request id"),
        frame["method"].as_str().expect("method").to_owned(),
        frame.get("params").cloned().unwrap_or(Value::Null),
    )
}

/// Apply one response the worker reports for request `id`.
fn respond(app: &mut App, tag: u64, id: u64, result: Value) {
    app.snapcast_runtime
        .event_tx
        .send((
            tag,
            SnapcastEvent::Inbound(Inbound::Response {
                id: RpcId::Number(i64::try_from(id).unwrap()),
                result,
            }),
        ))
        .unwrap();
    assert!(app.drain_snapcast_events());
}

/// Apply one error response the worker reports for request `id`.
fn fail(app: &mut App, tag: u64, id: u64, message: &str) {
    app.snapcast_runtime
        .event_tx
        .send((
            tag,
            SnapcastEvent::Inbound(Inbound::Error {
                id: RpcId::Number(i64::try_from(id).unwrap()),
                code: -32000,
                message: message.to_owned(),
            }),
        ))
        .unwrap();
    assert!(app.drain_snapcast_events());
}

/// A ready app whose Snapcast sender is the test channel, plus the worker
/// tag its injected events must carry.
fn ready_app_with_tag() -> (App, std::sync::mpsc::Receiver<mbv_snapcast::Outbound>, u64) {
    let mut app = tests::make_app_stub();
    let tag = app.snapcast_runtime.record_worker_start();
    let (sender, rx) = SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    let state = mbv_snapcast::SnapState {
        server: serde_json::from_value(fixture_server()).unwrap(),
    };
    app.snapcast_runtime
        .event_tx
        .send((tag, SnapcastEvent::Ready(state)))
        .unwrap();
    assert!(app.drain_snapcast_events());
    (app, rx, tag)
}

/// Contract: a follow-up sent while mute toggles are in flight carries the
/// *latest* toggle's mute, not an arbitrary one (PR 1091 review,
/// 2026-12-03): more than one unmarked `Client.SetVolume` toggle can be in
/// flight for one Snapclient, the held state learns a toggle's flag only
/// when that toggle's own response lands, and the pending map's iteration
/// order is arbitrary — so the follow-up reads the greatest pending id, the
/// monotonic counter's freshest toggle, which is also the one the server
/// applies last. The order is the one the session produces: the drag's
/// request, the first toggle, the server-side mute report that flips the
/// held state while the first toggle is in flight, and the second toggle
/// off it. The first toggle's flag (mute) must lose to the second's
/// (unmute).
#[test]
fn a_followup_while_mute_toggles_are_inflight_carries_the_latest_toggle() {
    let (mut app, rx, tag) = ready_app_with_tag();
    app.snapcast_set_client_volume("c1", 30);
    app.snapcast_set_client_volume("c1", 70);
    app.snapcast_toggle_client_mute("c1");
    // Another control session mutes c1, so the second toggle flips the
    // now-muted held state back off while the first toggle is in flight.
    app.snapcast_runtime
        .event_tx
        .send((
            tag,
            SnapcastEvent::Inbound(Inbound::Notification(Notification::ClientOnVolumeChanged {
                id: "c1".to_owned(),
                volume: SnapVolume {
                    percent: 20,
                    muted: true,
                },
            })),
        ))
        .unwrap();
    assert!(app.drain_snapcast_events());
    app.snapcast_toggle_client_mute("c1");
    let [(inflight_id, _, _), _, _] = sent_with_id(&rx)[..] else {
        panic!("expected the drag frame and the two toggle frames");
    };
    assert_eq!(sent_with_id(&rx), Vec::new(), "the pending value waits");

    // The drag's response carries the state after the drag applied, before
    // either toggle: still unmuted at the drag's value.
    respond(
        &mut app,
        tag,
        inflight_id,
        json!({ "volume": { "muted": false, "percent": 30 } }),
    );

    assert_eq!(
        sent_with_id(&rx)
            .into_iter()
            .map(|(_, method, params)| (method, params))
            .collect::<Vec<_>>(),
        vec![(
            "Client.SetVolume".to_owned(),
            json!({ "id": "c1", "volume": { "muted": false, "percent": 70 } })
        )],
        "the pending value goes out when the drag's own request is answered, carrying the latest in-flight toggle's mute"
    );
}

/// Contract: a mute toggle's error abandons no coalescing slot — the toggle
/// is one-shot and unmarked, so its error releases nothing, and the drag's
/// pending value is untouched by it. The order is the one the single
/// session produces: the drag's response, then the toggle's refusal.
#[test]
fn a_mute_error_leaves_the_drags_pending_value_intact() {
    let (mut app, rx, tag) = ready_app_with_tag();
    app.snapcast_set_client_volume("c1", 30);
    app.snapcast_set_client_volume("c1", 70);
    app.snapcast_toggle_client_mute("c1");
    let [(inflight_id, _, _), (mute_id, _, _)] = sent_with_id(&rx)[..] else {
        panic!("expected the in-flight drag frame and the mute frame");
    };
    assert_eq!(sent_with_id(&rx), Vec::new(), "the pending value waits");

    respond(
        &mut app,
        tag,
        inflight_id,
        json!({ "volume": { "muted": false, "percent": 30 } }),
    );

    assert_eq!(
        sent_with_id(&rx)
            .into_iter()
            .map(|(_, method, params)| (method, params))
            .collect::<Vec<_>>(),
        vec![(
            "Client.SetVolume".to_owned(),
            json!({ "id": "c1", "volume": { "muted": true, "percent": 70 } })
        )],
        "the pending value goes out when the drag's own request is answered, carrying the in-flight toggle's mute"
    );

    fail(&mut app, tag, mute_id, "refused");

    assert_eq!(
        sent_with_id(&rx),
        Vec::new(),
        "the mute error abandons no coalesced value"
    );
}

/// Contract: a latency follow-up for a Snapclient that left the held state
/// between the drag and the send sends nothing and abandons its coalescing
/// slot (PR 1091 review, 2026-12-03): no request went out, so no response
/// will ever release the slot, and the client's next drag must not pend
/// forever behind the vanished value.
#[test]
fn a_latency_followup_for_a_vanished_client_sends_nothing_and_frees_the_slot() {
    let (mut app, rx, tag) = ready_app_with_tag();
    app.snapcast_set_client_latency("c1", 250);
    let [(latency_id, _, _)] = sent_with_id(&rx)[..] else {
        panic!("expected the drag's latency frame");
    };

    // The held state loses c1, as a report of the client leaving would.
    let state = mbv_snapcast::SnapState {
        server: serde_json::from_value(fixture_server_without_client("c1")).unwrap(),
    };
    app.snapcast_runtime
        .event_tx
        .send((tag, SnapcastEvent::Ready(state)))
        .unwrap();
    assert!(app.drain_snapcast_events());

    respond(&mut app, tag, latency_id, json!({ "latency": 250 }));
    assert_eq!(
        sent_frames(&rx),
        Vec::new(),
        "nothing is sent for a client that is gone"
    );

    // The client is back and its next drag goes out at once: the vanished
    // value's slot was abandoned, not left waiting behind the response that
    // never came.
    restate_from_fixture(&mut app);
    app.snapcast_set_client_latency("c1", 300);
    assert_eq!(
        sent_frames(&rx),
        vec![(
            "Client.SetLatency".to_owned(),
            json!({ "id": "c1", "latency": 300 })
        )]
    );
}
