//! The Snapcast screen's core state (`add-snapcast-service` design D8): the
//! frame it paints, this machine's mark, the screen exclusivity, and its setup
//! action. The frames are built from a held Snapserver snapshot, as the core
//! holds it, so the fixtures are the server's objects; the labels, controls,
//! and metadata rules are `mbv_snapcast`'s and are tested there.

use super::*;
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::gui_core::gui_snapcast::neutral;
use mbv_core::service_runtime::ServiceState;
use mbv_snapcast::SnapServer;
use serde_json::{Value, json};

/// The machine id a case marks, standing in for `mbv_snapcast::host_id`.
const THIS_MACHINE: &str = "mbv-crest";

/// One Snapclient as the server reports it: its id, its configured name, its
/// connected flag, and the volume and latency its row paints.
fn snapclient(id: &str, name: &str, connected: bool) -> Value {
    json!({
        "id": id,
        "connected": connected,
        "config": {
            "name": name,
            "volume": { "percent": 40, "muted": false },
            "latency": 10,
        },
    })
}

/// One group as the server reports it: its id, its configured name, the stream
/// it listens to, and the Snapclients the case lists.
fn snapgroup(id: &str, name: &str, clients: &[Value]) -> Value {
    json!({
        "id": id,
        "name": name,
        "muted": false,
        "stream_id": "s1",
        "clients": clients,
    })
}

/// One stream as the server reports it: a playing stream whose properties allow
/// play and next, with the metadata the row paints.
fn stream() -> Value {
    json!({
        "id": "s1",
        "status": "playing",
        "properties": {
            "canControl": true,
            "canPlay": true,
            "canPause": false,
            "canGoNext": true,
            "canGoPrevious": false,
            "metadata": {
                "title": "Song",
                "artist": "Artist",
                "album": "Album",
                "artUrl": "http://art",
            },
        },
    })
}

/// The held Snapserver snapshot the case names.
fn server(groups: &[Value], streams: &[Value]) -> SnapServer {
    serde_json::from_value(json!({ "groups": groups, "streams": streams }))
        .expect("a Snapserver fixture")
}

/// The Ready snapshot: the Kitchen group with one connected and one
/// disconnected Snapclient, a second group whose only Snapclient is
/// disconnected, and one stream.
fn ready_server() -> SnapServer {
    server(
        &[
            snapgroup(
                "g1",
                "Kitchen",
                &[
                    snapclient("c1", "One", true),
                    snapclient("c-off", "Attic", false),
                ],
            ),
            snapgroup("g2", "Bedroom", &[snapclient("c2", "Two", false)]),
        ],
        &[stream()],
    )
}

/// The frame the Ready snapshot and this machine's id paint.
fn ready_frame() -> GuiSnapcastFrame {
    neutral::frame(
        ServiceState::Ready,
        Some(&ready_server()),
        Some("music.local".to_owned()),
        Some(1780),
        true,
        THIS_MACHINE,
    )
}

/// Contract: the Ready frame lists each group that has a connected Snapclient
/// with its connected Snapclient rows, and the streams (spec
/// `gui-snapcast-screen`, "The screen lists each group with its Snapclients").
#[test]
fn the_ready_frame_lists_the_groups_and_the_streams() {
    let frame = ready_frame();
    assert_eq!(frame.state, ServiceState::Ready);
    assert_eq!(frame.state_label, "Ready");
    assert_eq!(frame.host.as_deref(), Some("music.local:1780"));
    assert_eq!(frame.groups.len(), 1);
    assert_eq!(frame.groups[0].name, "Kitchen");
    assert_eq!(frame.groups[0].clients.len(), 1);
    assert_eq!(frame.groups[0].clients[0].id, "c1");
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
    let frame = neutral::frame(
        ServiceState::Unavailable,
        None,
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
    assert!(frame.this_machine.is_none());
}

/// The frame of a machine whose Snapclient the server lists as `connected`,
/// with play-here `play_here`.
fn this_machine_frame(play_here: bool, connected: bool) -> GuiSnapcastFrame {
    let snapshot = server(
        &[snapgroup(
            "g1",
            "Kitchen",
            &[snapclient(THIS_MACHINE, "Crest", connected)],
        )],
        &[],
    );
    neutral::frame(
        ServiceState::Ready,
        Some(&snapshot),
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
        .any(|client| client.this_machine)
}

/// Contract: this machine's Snapclient row is marked while play-here is on, and
/// the screen says it is not connected when the server lists none (spec
/// `gui-snapcast-screen`, "The screen marks this machine's Snapclient").
#[rstest::rstest]
#[case::connected(true, true, Some(true), true)]
#[case::not_connected(true, false, Some(false), false)]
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

/// Contract: the Not-configured state's setup action opens the Settings screen
/// at the Snapcast Service's page under the Services header (spec
/// `gui-snapcast-screen`,
/// "Snapcast is not set up"; change `per-source-settings-pages`, design D6).
#[test]
fn the_setup_action_opens_settings_at_the_snapcast_page() {
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());

    core.apply_gui_snapcast_command(GuiSnapcastCommand::OpenSetup);

    assert_eq!(
        core.gui_settings().map(|state| state.section),
        Some(GuiSettingsSection::ServiceSnapcast)
    );
}

/// Contract: the Snapcast icon's right-click opens the Snapcast screen, and a
/// second one closes it; Playlists opening closes it (change
/// `per-source-settings-pages`, revision 2026-12-05). A `Close` closes it, and
/// repeating one changes nothing: the pinned Queue view's close effect may run
/// again while the screen still reads open (code review of PR 1150, finding 3).
#[test]
fn the_toggle_command_opens_and_closes_the_snapcast_screen() {
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());

    core.apply_gui_snapcast_command(GuiSnapcastCommand::Toggle);
    assert!(core.gui_snapcast_frame().screen_open);

    core.apply_gui_snapcast_command(GuiSnapcastCommand::Toggle);
    assert!(!core.gui_snapcast_frame().screen_open);

    core.apply_gui_snapcast_command(GuiSnapcastCommand::Toggle);
    core.open_gui_playlists();
    assert!(!core.gui_snapcast_frame().screen_open);

    core.apply_gui_snapcast_command(GuiSnapcastCommand::Toggle);
    core.apply_gui_snapcast_command(GuiSnapcastCommand::Close);
    assert!(!core.gui_snapcast_frame().screen_open);

    core.apply_gui_snapcast_command(GuiSnapcastCommand::Close);
    assert!(!core.gui_snapcast_frame().screen_open);
}
