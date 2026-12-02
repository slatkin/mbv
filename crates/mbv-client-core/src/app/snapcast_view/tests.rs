//! The Snapcast projection's display labels and metadata, the facts the screen
//! paints under the spec's empty-name fallbacks (spec `gui-snapcast-screen`, "A
//! Snapclient has no name" and "A group has no name").

use rstest::rstest;
use serde_json::{Value, json};

use super::{SnapClientView, client_label, group_label, metadata_text};
use mbv_snapcast::{SnapGroup, Snapclient};

/// A Snapclient as the server reports it, with the configured and host names
/// the case names.
fn snapclient(name: &str, host: Option<&str>) -> Snapclient {
    let host = host.map(|name| json!({ "name": name }));
    serde_json::from_value(json!({
        "id": "c1",
        "connected": true,
        "config": { "name": name },
        "host": host,
    }))
    .expect("a Snapclient fixture")
}

/// One Snapclient's projection entry, as the group label reads it.
fn client_view(id: &str, name: &str, connected: bool) -> SnapClientView {
    SnapClientView {
        id: id.to_owned(),
        group_id: "g1".to_owned(),
        name: name.to_owned(),
        connected,
        volume_percent: None,
        muted: false,
        latency_ms: None,
        last_seen_sec: None,
    }
}

/// A group fixture: the id g1 and the configured name the case names.
fn snapgroup(name: Option<&str>) -> SnapGroup {
    SnapGroup {
        id: "g1".to_owned(),
        clients: Vec::new(),
        muted: None,
        name: name.map(str::to_owned),
        stream_id: None,
    }
}

/// Contract: a Snapclient shows its configured name, else its host name, else
/// its id.
#[rstest]
#[case::configured_name("Kitchen", None, "Kitchen")]
#[case::host_name("", Some("kitchen-pi"), "kitchen-pi")]
#[case::id_without_a_host_name("", None, "c1")]
fn a_snapclient_falls_back_from_its_name_to_its_host_name(
    #[case] name: &str,
    #[case] host: Option<&str>,
    #[case] expected: &str,
) {
    assert_eq!(client_label(&snapclient(name, host)), expected);
}

/// Contract: a group shows its configured name, else its first connected
/// Snapclient's label, else its id.
#[rstest]
#[case::configured_name(Some("Kitchen"), vec![client_view("c1", "One", true)], "Kitchen")]
#[case::empty_name_from_the_first_client(Some(""), vec![client_view("c1", "One", true)], "One")]
#[case::absent_name_from_the_first_client(None, vec![client_view("c1", "One", true)], "One")]
#[case::no_connected_client(None, vec![client_view("c1", "Attic", false)], "g1")]
fn a_group_falls_back_from_its_name_to_its_first_connected_snapclient(
    #[case] name: Option<&str>,
    #[case] clients: Vec<SnapClientView>,
    #[case] expected: &str,
) {
    assert_eq!(group_label(&snapgroup(name), &clients), expected);
}

/// Contract: the metadata's artist arrives as an array (the Snapserver's own
/// shape), and its first string is the one the screen paints.
#[rstest]
#[case::a_string_value(json!({ "title": "Song" }), "title", Some("Song"))]
#[case::an_array_value(json!({ "artist": ["First", "Second"] }), "artist", Some("First"))]
#[case::an_empty_string(json!({ "album": "" }), "album", None)]
#[case::an_absent_key(json!({}), "title", None)]
fn metadata_text_reads_the_first_string_a_key_carries(
    #[case] metadata: Value,
    #[case] key: &str,
    #[case] expected: Option<&str>,
) {
    assert_eq!(metadata_text(&metadata, key).as_deref(), expected);
}
