//! The Snapserver display labels and metadata text, the facts the screen paints
//! under the spec's empty-name fallbacks (spec `gui-snapcast-screen`, "A
//! Snapclient has no name" and "A group has no name").

use mbv_snapcast::{SnapGroup, Snapclient, client_label, group_label, stream_text};
use rstest::rstest;
use serde_json::{Value, json};

/// A Snapclient as the server reports it: id c1, the configured name, an
/// optional host name, and its connected flag.
fn snapclient(name: &str, host: Option<&str>, connected: bool) -> Snapclient {
    let host = host.map(|name| json!({ "name": name }));
    serde_json::from_value(json!({
        "id": "c1",
        "connected": connected,
        "config": { "name": name },
        "host": host,
    }))
    .expect("a Snapclient fixture")
}

/// A group fixture: the id g1, the configured name the case names, and the
/// Snapclients the case lists.
fn snapgroup(name: Option<&str>, clients: Vec<Snapclient>) -> SnapGroup {
    SnapGroup {
        id: "g1".to_owned(),
        clients,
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
    assert_eq!(client_label(&snapclient(name, host, true)), expected);
}

/// Contract: a group shows its configured name, else its first connected
/// Snapclient's label, else its id.
#[rstest]
#[case::configured_name(Some("Kitchen"), vec![snapclient("One", None, true)], "Kitchen")]
#[case::empty_name_from_the_first_client(Some(""), vec![snapclient("One", None, true)], "One")]
#[case::absent_name_from_the_first_client(None, vec![snapclient("One", None, true)], "One")]
#[case::no_connected_client(None, vec![snapclient("Attic", None, false)], "g1")]
fn a_group_falls_back_from_its_name_to_its_first_connected_snapclient(
    #[case] name: Option<&str>,
    #[case] clients: Vec<Snapclient>,
    #[case] expected: &str,
) {
    assert_eq!(group_label(&snapgroup(name, clients)), expected);
}

/// Contract: the metadata's artist arrives as an array (the Snapserver's own
/// shape), and its first string is the one the screen paints.
#[rstest]
#[case::a_string_value(json!({ "title": "Song" }), "title", Some("Song"))]
#[case::an_array_value(json!({ "artist": ["First", "Second"] }), "artist", Some("First"))]
#[case::an_empty_string(json!({ "album": "" }), "album", None)]
#[case::an_absent_key(json!({}), "title", None)]
fn stream_text_reads_the_first_string_a_key_carries(
    #[case] metadata: Value,
    #[case] key: &str,
    #[case] expected: Option<&str>,
) {
    assert_eq!(stream_text(&metadata, key).as_deref(), expected);
}
