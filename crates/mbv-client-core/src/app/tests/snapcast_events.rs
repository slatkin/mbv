use super::*;
use mbv_core::service_runtime::ServiceState;
use mbv_snapcast::{
    Inbound, Notification, PendingRequest, RpcId, SnapServer, SnapState, SnapcastEvent,
};

/// A stub whose Snapcast worker reads as started at the current generation,
/// so the drain's generation gate passes and injected events apply.
fn app_with_started_worker() -> App {
    let mut app = tests::make_app_stub();
    app.snapcast_runtime.record_worker_start();
    app
}

fn send(app: &mut App, event: SnapcastEvent) {
    app.snapcast_runtime.event_tx.send(event).unwrap();
    assert!(app.drain_snapcast_events());
}

fn snap_state(server: serde_json::Value) -> SnapState {
    SnapState {
        server: serde_json::from_value(server).unwrap(),
    }
}

fn client(id: &str, name: &str) -> serde_json::Value {
    serde_json::json!({ "id": id, "config": { "name": name } })
}

fn two_group_server(group_for_c1: &str) -> SnapState {
    let (g1_clients, g2_clients) = if group_for_c1 == "g1" {
        (vec![client("c1", "Speaker")], Vec::new())
    } else {
        (Vec::new(), vec![client("c1", "Speaker")])
    };
    snap_state(serde_json::json!({
        "groups": [
            { "id": "g1", "name": "Kitchen", "clients": g1_clients, "stream_id": "s1" },
            { "id": "g2", "name": "Bedroom", "clients": g2_clients, "stream_id": "s1" }
        ],
        "streams": [ { "id": "s1" }, { "id": "s2" } ]
    }))
}

/// Owns the connection-lost contract (design D3): a `Lost` sets the Service
/// Unavailable and drops the held state, because the worker reconnects
/// itself and only its next `Ready` restores a trustworthy snapshot.
#[test]
fn lost_sets_unavailable_and_drops_state() {
    let mut app = app_with_started_worker();
    send(&mut app, SnapcastEvent::Ready(two_group_server("g1")));
    assert_eq!(app.snapcast_runtime.state, ServiceState::Ready);

    send(
        &mut app,
        SnapcastEvent::Lost(mbv_snapcast::SnapcastError::ConnectionLost),
    );

    assert_eq!(app.snapcast_runtime.state, ServiceState::Unavailable);
    assert!(app.snapcast_runtime.snap_state.is_none());
}

/// Owns the loss contract's request bookkeeping (design D3): the worker
/// restarts its connection after a loss, so no in-flight request is ever
/// answered and a slider value that waited on one must not go out against
/// the state the next `Ready` replaces. Both drop with the loss.
#[test]
fn lost_drops_pending_requests_and_coalescing_sliders() {
    let mut app = app_with_started_worker();
    send(&mut app, SnapcastEvent::Ready(two_group_server("g1")));
    app.snapcast_runtime.pending.insert(
        7,
        PendingRequest {
            method: "Client.SetVolume",
            ids: vec!["c1".into()],
        },
    );
    let key = ("c1".to_string(), "volume");
    assert_eq!(
        app.snapcast_runtime.sliders.submit(key.clone(), 40),
        Some(40)
    );
    assert_eq!(app.snapcast_runtime.sliders.submit(key.clone(), 55), None);

    send(
        &mut app,
        SnapcastEvent::Lost(mbv_snapcast::SnapcastError::ConnectionLost),
    );

    assert!(app.snapcast_runtime.pending.is_empty());
    // An empty machine accepts a value as its in-flight one; the cleared
    // machine answers with the value itself.
    assert_eq!(app.snapcast_runtime.sliders.submit(key, 70), Some(70));
}

/// Owns the error-response contract (design D3): an error removes its
/// pending entry, leaves the held state untouched, and flashes the error.
#[test]
fn error_response_keeps_state_and_flashes() {
    let mut app = app_with_started_worker();
    send(&mut app, SnapcastEvent::Ready(two_group_server("g1")));
    app.snapcast_runtime.pending.insert(
        7,
        PendingRequest {
            method: "Client.SetVolume",
            ids: vec!["c1".into()],
        },
    );

    send(
        &mut app,
        SnapcastEvent::Inbound(Inbound::Error {
            id: RpcId::Number(7),
            code: -32000,
            message: "boom".into(),
        }),
    );

    assert!(app.snapcast_runtime.snap_state.is_some());
    assert!(app.snapcast_runtime.pending.is_empty());
    assert!(app.newest_toast_text().contains("boom"));
}

/// Owns the stream-change toast (design D3): a `Group.OnStreamChanged`
/// comes from another control client, so it flashes "<group> now plays
/// <stream>" besides applying to the held state.
#[test]
fn group_stream_change_applies_and_flashes() {
    let mut app = app_with_started_worker();
    send(&mut app, SnapcastEvent::Ready(two_group_server("g1")));

    send(
        &mut app,
        SnapcastEvent::Inbound(Inbound::Notification(Notification::GroupOnStreamChanged {
            id: "g1".into(),
            stream_id: "s2".into(),
        })),
    );

    assert_eq!(app.newest_toast_text(), "Kitchen now plays s2");
    let state = app.snapcast_runtime.snap_state.as_ref().unwrap();
    assert_eq!(state.server.groups[0].stream_id.as_deref(), Some("s2"));
}

/// Owns the membership-change toast (design D3): a `Server.OnUpdate` is
/// compared with the held state by group membership, and each Snapclient
/// whose group changed flashes "<Snapclient> moved to <group>".
#[test]
fn server_update_membership_change_flashes() {
    let mut app = app_with_started_worker();
    send(&mut app, SnapcastEvent::Ready(two_group_server("g1")));

    let new_server: SnapServer =
        serde_json::from_value(serde_json::json!({
            "groups": [
                { "id": "g1", "name": "Kitchen", "clients": [], "stream_id": "s1" },
                { "id": "g2", "name": "Bedroom", "clients": [client("c1", "Speaker")], "stream_id": "s1" }
            ],
            "streams": [ { "id": "s1" } ]
        }))
        .unwrap();
    send(
        &mut app,
        SnapcastEvent::Inbound(Inbound::Notification(Notification::ServerOnUpdate {
            server: new_server,
        })),
    );

    assert_eq!(app.newest_toast_text(), "Speaker moved to Bedroom");
}

/// Owns the toast silence of every other notification (design D3): a
/// volume change applies to the held state and flashes nothing, because it
/// is not one of the two changes a user must see.
#[test]
fn volume_notification_flashes_nothing() {
    let mut app = app_with_started_worker();
    send(&mut app, SnapcastEvent::Ready(two_group_server("g1")));
    let before = app.newest_toast_text().to_owned();

    send(
        &mut app,
        SnapcastEvent::Inbound(Inbound::Notification(Notification::ClientOnVolumeChanged {
            id: "c1".into(),
            volume: mbv_snapcast::SnapVolume {
                percent: 42,
                muted: false,
            },
        })),
    );

    assert_eq!(app.newest_toast_text(), before);
    let state = app.snapcast_runtime.snap_state.as_ref().unwrap();
    let volume = state.server.groups[0].clients[0]
        .config
        .as_ref()
        .unwrap()
        .volume
        .as_ref()
        .unwrap();
    assert_eq!(volume.percent, 42);
}
