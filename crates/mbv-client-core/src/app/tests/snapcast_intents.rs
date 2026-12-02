//! The Snapcast intent requests (`add-snapcast-service` design D3): one
//! table pinning the method and params each intent sends through the
//! sender. The sender is the worker's test channel — no socket, no worker
//! thread — and its receiver observes every queued frame.

use super::*;
use mbv_snapcast::{SnapcastEvent, SnapcastSender, StreamControlCommand};
use mbv_ui_model::overlay::OverlayRequest;
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};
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
    DeleteClientConfirmed {
        id: &'static str,
    },
}

/// The fixture server: g1 "Kitchen" holds c1 (20 unmuted, latency 10), c2
/// (40 muted), and the offline c-off; g2 "Bedroom" holds c3 alone. Two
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
        // The removal raises the confirmation; answering Enter is part of
        // the intent, because the request goes out only on the confirm.
        Intent::DeleteClientConfirmed { id } => {
            app.snapcast_delete_client(id);
            let action = match app.pending_overlay.as_ref() {
                Some(OverlayRequest::Confirm(modal)) => modal.on_confirm.clone(),
                _ => panic!("Snapclient removal confirmation missing"),
            };
            app.apply_confirm_action(action, KeyEvent::new(Key::Enter, KeyModifiers::NONE));
        }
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
#[case::delete_client(
    Intent::DeleteClientConfirmed { id: "c-off" },
    vec![("Server.DeleteClient", json!({ "id": "c-off" }))]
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
