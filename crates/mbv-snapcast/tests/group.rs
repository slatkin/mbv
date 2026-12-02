//! The group planners: the proportional group-volume change in one batch,
//! and the two regroup forms as `Group.SetClients`.

use mbv_snapcast::{
    RpcRequests, SnapGroup, SnapServer, SnapState, move_clients_to_own_groups, move_into_group,
    move_to_own_group, set_group_volume,
};
use rstest::rstest;
use serde_json::Value;

// c1 at 20 unmuted and c2 at 40 muted, both connected, mean 30; c3 sits alone
// in the second group.
const TWO_GROUPS: &str = r#"{
    "groups": [
        {
            "id": "g1",
            "clients": [
                {"id": "c1", "config": {"name": "One", "volume": {"muted": false, "percent": 20}}, "connected": true},
                {"id": "c2", "config": {"name": "Two", "volume": {"muted": true, "percent": 40}}, "connected": true}
            ],
            "muted": false,
            "stream_id": "stream 1"
        },
        {
            "id": "g2",
            "clients": [
                {"id": "c3", "config": {"name": "Three", "volume": {"muted": false, "percent": 80}}, "connected": true}
            ],
            "muted": false,
            "stream_id": "stream 1"
        }
    ],
    "streams": []
}"#;

fn state() -> SnapState {
    let server: SnapServer = serde_json::from_str(TWO_GROUPS).expect("server fixture parses");
    SnapState { server }
}

fn group() -> SnapGroup {
    state().server.groups[0].clone()
}

// Each `(id, percent, muted)` the batch's `Client.SetVolume` frames carry,
// sorted by id.
fn volumes(batch: &Value) -> Vec<(String, i64, bool)> {
    let mut rows: Vec<(String, i64, bool)> = batch
        .as_array()
        .expect("the group volume change is one batch")
        .iter()
        .map(|frame| {
            assert_eq!(frame["method"], "Client.SetVolume");
            (
                frame["params"]["id"].as_str().expect("id").to_owned(),
                frame["params"]["volume"]["percent"]
                    .as_i64()
                    .expect("percent"),
                frame["params"]["volume"]["muted"].as_bool().expect("muted"),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[rstest]
#[case::rise(60, vec![("c1".to_owned(), 54, false), ("c2".to_owned(), 66, true)])]
#[case::fall(10, vec![("c1".to_owned(), 7, false), ("c2".to_owned(), 13, true)])]
#[case::fall_to_zero(0, vec![("c1".to_owned(), 0, false), ("c2".to_owned(), 0, true)])]
#[case::clamped_at_100(150, vec![("c1".to_owned(), 100, false), ("c2".to_owned(), 100, true)])]
fn set_group_volume_scales_each_connected_client_proportionally(
    #[case] new_percent: i64,
    #[case] expected: Vec<(String, i64, bool)>,
) {
    let mut rpc = RpcRequests::new();
    let batch = set_group_volume(&mut rpc, &group(), new_percent);
    assert_eq!(volumes(&batch), expected);
}

#[test]
fn move_into_group_adds_the_snapclient_to_the_target_members() {
    let mut rpc = RpcRequests::new();
    let request = move_into_group(&mut rpc, &state(), "c3", "g1").expect("the move plans");
    assert_eq!(request.method(), "Group.SetClients");
    assert_eq!(
        request.params().expect("params")["clients"],
        serde_json::json!(["c1", "c2", "c3"])
    );
    assert_eq!(request.params().expect("params")["id"], "g1");
}

#[test]
fn move_to_own_group_drops_the_snapclient_from_its_current_members() {
    let mut rpc = RpcRequests::new();
    let request = move_to_own_group(&mut rpc, &state(), "c1").expect("the move plans");
    assert_eq!(request.method(), "Group.SetClients");
    assert_eq!(
        request.params().expect("params")["clients"],
        serde_json::json!(["c2"])
    );
    assert_eq!(request.params().expect("params")["id"], "g1");
}

/// A group whose every member leaves gets the empty member list, which the
/// Snapserver reads as one new group per removed Snapclient; only the group
/// no named Snapclient leaves is skipped.
#[test]
fn move_clients_to_own_groups_empties_a_group_whose_members_all_leave() {
    let mut rpc = RpcRequests::new();
    let requests =
        move_clients_to_own_groups(&mut rpc, &state(), &["c1".to_owned(), "c2".to_owned()]);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method(), "Group.SetClients");
    assert_eq!(
        requests[0].params().expect("params")["clients"],
        serde_json::json!([])
    );
    assert_eq!(requests[0].params().expect("params")["id"], "g1");
}
