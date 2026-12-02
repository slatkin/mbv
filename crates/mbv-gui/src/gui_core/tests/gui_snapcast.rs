//! The Snapcast screen's core state (`add-snapcast-service` design D8): the
//! frame it paints, this machine's mark, the screen exclusivity, its setup
//! action, and the row acts its rows resolve.

use super::*;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::intent::GuiListAct;
use crate::gui_core::gui_snapcast::neutral;
use crate::gui_core::gui_snapcast::resolve;
use mbv_core::service_runtime::ServiceState;

/// The machine id a case marks, standing in for `mbv_snapcast::host_id`.
const THIS_MACHINE: &str = "mbv-crest";

/// One Snapclient's projection entry.
fn client(id: &str, name: &str, connected: bool) -> SnapClientView {
    SnapClientView {
        id: id.to_owned(),
        group_id: "g1".to_owned(),
        name: name.to_owned(),
        connected,
        volume_percent: Some(40),
        muted: false,
        latency_ms: Some(10),
        last_seen_sec: (!connected).then_some(1_700_000_000),
    }
}

/// A group's projection entry with the clients a case names.
fn group(id: &str, name: &str, clients: Vec<SnapClientView>) -> SnapGroupView {
    SnapGroupView {
        id: id.to_owned(),
        name: name.to_owned(),
        muted: false,
        stream_id: Some("s1".to_owned()),
        volume: Some(40),
        clients,
    }
}

/// A stream's projection entry.
fn stream() -> SnapStreamView {
    SnapStreamView {
        id: "s1".to_owned(),
        status: Some("playing".to_owned()),
        art_url: Some("http://art".to_owned()),
        title: Some("Song".to_owned()),
        artist: Some("Artist".to_owned()),
        album: Some("Album".to_owned()),
        controls: vec![StreamControlCommand::Play, StreamControlCommand::Next],
    }
}

/// The Ready projection: the Kitchen group with one connected and one offline
/// Snapclient, a second group whose only Snapclient is offline, and one stream.
fn ready_view() -> SnapcastView {
    SnapcastView {
        state: ServiceState::Ready,
        groups: vec![
            group(
                "g1",
                "Kitchen",
                vec![client("c1", "One", true), client("c-off", "Attic", false)],
            ),
            group("g2", "Bedroom", vec![client("c2", "Two", false)]),
        ],
        streams: vec![stream()],
        offline_clients: vec![client("c-off", "Attic", false), client("c2", "Two", false)],
    }
}

/// The frame the Ready projection and this machine's id paint.
fn ready_frame() -> GuiSnapcastFrame {
    neutral::frame(
        &ready_view(),
        Some("music.local".to_owned()),
        Some(1780),
        true,
        THIS_MACHINE,
    )
}

/// Contract: the Ready frame lists each group that has a connected Snapclient
/// with its connected Snapclient rows, the streams, and the Offline section
/// (spec `gui-snapcast-screen`, "The screen lists each group with its
/// Snapclients" and "Offline Snapclients fold into their own section").
#[test]
fn the_ready_frame_lists_the_groups_the_streams_and_the_offline_section() {
    let frame = ready_frame();
    assert_eq!(frame.state, ServiceState::Ready);
    assert_eq!(frame.state_label, "Ready");
    assert_eq!(frame.host.as_deref(), Some("music.local:1780"));
    assert_eq!(frame.groups.len(), 1);
    assert_eq!(frame.groups[0].name, "Kitchen");
    assert_eq!(frame.groups[0].clients.len(), 1);
    assert_eq!(frame.groups[0].clients[0].id, "c1");
    assert_eq!(frame.offline.count, 2);
    assert_eq!(frame.offline.clients[0].id, "c-off");
    assert_eq!(frame.offline.clients[0].last_seen_sec, Some(1_700_000_000));
    assert_eq!(frame.streams.len(), 1);
    assert_eq!(frame.streams[0].title.as_deref(), Some("Song"));
    assert_eq!(frame.streams[0].artist.as_deref(), Some("Artist"));
    assert_eq!(frame.streams[0].album.as_deref(), Some("Album"));
    assert_eq!(frame.streams[0].art_url.as_deref(), Some("http://art"));
    assert_eq!(
        frame.streams[0].controls,
        vec![StreamControlCommand::Play, StreamControlCommand::Next]
    );
}

/// Contract: a not-Ready screen shows the Service state and the host it tries
/// in place of its content (spec `gui-snapcast-screen`, "The screen shows the
/// Service state when it is not Ready").
#[test]
fn the_not_ready_frame_carries_the_state_and_the_host_only() {
    let view = SnapcastView {
        state: ServiceState::Unavailable,
        groups: Vec::new(),
        streams: Vec::new(),
        offline_clients: Vec::new(),
    };
    let frame = neutral::frame(
        &view,
        Some("music.local".to_owned()),
        Some(1780),
        false,
        THIS_MACHINE,
    );
    assert_eq!(frame.state, ServiceState::Unavailable);
    assert_eq!(frame.state_label, "Unavailable");
    assert_eq!(frame.host.as_deref(), Some("music.local:1780"));
    assert_eq!(frame.groups.len(), 0);
    assert_eq!(frame.streams.len(), 0);
    assert_eq!(frame.offline.count, 0);
    assert!(frame.this_machine.is_none());
}

/// The frame of a machine whose Snapclient the server lists as `connected`,
/// with play-here `play_here`.
fn this_machine_frame(play_here: bool, connected: bool) -> GuiSnapcastFrame {
    let entry = client(THIS_MACHINE, "Crest", connected);
    let view = SnapcastView {
        state: ServiceState::Ready,
        groups: vec![group(
            "g1",
            "Kitchen",
            connected.then(|| entry.clone()).into_iter().collect(),
        )],
        streams: Vec::new(),
        offline_clients: (!connected).then_some(entry).into_iter().collect(),
    };
    neutral::frame(
        &view,
        Some("music.local".to_owned()),
        Some(1780),
        play_here,
        THIS_MACHINE,
    )
}

/// Whether the frame marks any row as this machine's.
fn marks_this_machine(frame: &GuiSnapcastFrame) -> bool {
    frame
        .groups
        .iter()
        .flat_map(|group| group.clients.iter())
        .chain(frame.offline.clients.iter())
        .any(|client| client.this_machine)
}

/// Contract: this machine's Snapclient row is marked while play-here is on, and
/// the screen says it is not connected when the server lists none (spec
/// `gui-snapcast-screen`, "The screen marks this machine's Snapclient").
#[rstest::rstest]
#[case::connected(true, true, Some(true), true)]
#[case::not_connected(true, false, Some(false), true)]
#[case::play_here_off(false, true, None, false)]
fn the_frame_marks_this_machines_row(
    #[case] play_here: bool,
    #[case] connected: bool,
    #[case] expected_connected: Option<bool>,
    #[case] expected_marked: bool,
) {
    let frame = this_machine_frame(play_here, connected);
    assert_eq!(
        frame
            .this_machine
            .as_ref()
            .map(|this_machine| this_machine.connected),
        expected_connected
    );
    assert_eq!(marks_this_machine(&frame), expected_marked);
}

/// Contract: the Snapcast and Playlists screens never show together, so
/// opening either closes the other (spec `gui-snapcast-screen`, "The screen
/// takes the Library slot").
#[test]
fn opening_one_screen_closes_the_other() {
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());

    core.open_gui_snapcast();
    core.open_gui_playlists();
    assert!(!core.gui_snapcast_is_open());

    core.open_gui_snapcast();
    assert!(!core.gui_playlists_is_open());
    assert!(core.gui_snapcast_is_open());
}

/// Contract: a press on a destination tab or on the Home control closes the
/// Snapcast screen (spec `gui-snapcast-screen`, "A tab press closes the
/// screen").
#[test]
fn a_destination_press_closes_the_snapcast_screen() {
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());

    core.open_gui_snapcast();
    core.open_gui_library_position(0);

    assert!(!core.gui_snapcast_is_open());
}

/// Contract: the Not-configured screen's setup action opens the Settings screen
/// at Services, over the Snapcast screen (spec `gui-snapcast-screen`, "Snapcast
/// is not set up").
#[test]
fn the_setup_action_opens_settings_at_services_over_the_screen() {
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());

    core.open_gui_snapcast();
    core.apply_gui_snapcast_command(GuiSnapcastCommand::OpenSetup);

    assert_eq!(
        core.gui_settings().map(|state| state.section),
        Some(GuiSettingsSection::Services)
    );
    assert!(core.gui_snapcast_is_open());
}

/// One kind of row the Ready frame paints.
#[derive(Clone, Copy)]
enum Row {
    Group,
    Client,
    Offline,
    Stream,
}

/// The key the Ready frame paints for `row`.
fn key_of(frame: &GuiSnapcastFrame, row: Row) -> GuiRowKey {
    match row {
        Row::Group => frame.groups[0].key.clone(),
        Row::Client => frame.groups[0].clients[0].key.clone(),
        Row::Offline => frame.offline.clients[0].key.clone(),
        Row::Stream => frame.streams[0].key.clone(),
    }
}

/// Contract: a rename act renames the group or the Snapclient its row names,
/// and a stream row takes no rename (spec `gui-snapcast-screen`, "Groups and
/// Snapclients are renamed in place").
#[rstest::rstest]
#[case::a_group_row(Row::Group, Some(rename_group("Kitchen Shelf")))]
#[case::a_connected_snapclient_row(Row::Client, Some(rename_client("c1", "Kitchen Shelf")))]
#[case::an_offline_snapclient_row(Row::Offline, Some(rename_client("c-off", "Kitchen Shelf")))]
#[case::a_stream_row(Row::Stream, None)]
fn a_rename_act_renames_the_row_it_names(
    #[case] row: Row,
    #[case] expected: Option<GuiSnapcastCommand>,
) {
    let frame = ready_frame();
    let act = GuiListAct::Rename(key_of(&frame, row), "Kitchen Shelf".to_owned());
    assert_eq!(resolve::resolve(&frame, &act), expected);
}

/// Contract: Delete removes an offline Snapclient and no connected one (spec
/// `gui-snapcast-screen`, "An offline Snapclient can be deleted").
#[rstest::rstest]
#[case::an_offline_snapclient_row(Row::Offline, Some(GuiSnapcastCommand::DeleteClient {
    id: "c-off".to_owned(),
}))]
#[case::a_connected_snapclient_row(Row::Client, None)]
#[case::a_group_row(Row::Group, None)]
fn only_an_offline_row_offers_delete(
    #[case] row: Row,
    #[case] expected: Option<GuiSnapcastCommand>,
) {
    let frame = ready_frame();
    let act = GuiListAct::RowAction(key_of(&frame, row), GuiRowActionId::Delete);
    assert_eq!(resolve::resolve(&frame, &act), expected);
}

/// The command a group rename names.
fn rename_group(name: &str) -> GuiSnapcastCommand {
    GuiSnapcastCommand::RenameGroup {
        group_id: "g1".to_owned(),
        name: name.to_owned(),
    }
}

/// The command a Snapclient rename names.
fn rename_client(id: &str, name: &str) -> GuiSnapcastCommand {
    GuiSnapcastCommand::RenameClient {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}
