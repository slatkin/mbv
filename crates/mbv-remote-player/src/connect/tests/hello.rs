//! The Client Hello's claims: the window launch token, `named-queues`,
//! `pinned-window`, and `window-video-route`; and the follower Hello's one
//! claim (`owner-publishes-remote-mpris` design D9).

use super::*;

/// A swap token no other Hello field can contain.
const OPEN_LAUNCH_TOKEN: &str = "open-launch-token-7f3a";

/// An activation token no other Hello field can contain (`add-gui-inline-video`
/// design D17 to D19).
const ACTIVATION_TOKEN: &str = "activation-token-4c81";

/// The Hello advertisement follows the connect's claims
/// (`extract-client-core` EDGE-1 fix; gui-named-queues design D7): the GUI
/// Client's local link advertises `named-queues`. The swap token goes out so
/// the GUI Client the Owner starts for Open completes that launch. A Client
/// with a pinned window advertises `pinned-window` (add-gui-pin-window D12),
/// and one whose window can host a video run's mpv core advertises
/// `window-video-route` (add-gui-inline-video D6, D7). The one GUI window
/// advertises `single-gui-window` and presents the launch's activation token
/// (design D16, D17). The `named-queues` gate is the daemon's
/// `broadcast_named_queue_event`.
#[rstest]
#[case::gui_local_link(
    crate::ClientHelloClaims {
        named_queues: true,
        swap_token: None,
        window: crate::WindowClaims {
            pinned: false,
            video_route: false,
        },
        ..crate::ClientHelloClaims::default()
    },
    (true, false, false, false, false)
)]
#[case::gui_open_launch(
    crate::ClientHelloClaims {
        named_queues: true,
        swap_token: Some(OPEN_LAUNCH_TOKEN.to_string()),
        window: crate::WindowClaims {
            pinned: false,
            video_route: false,
        },
        ..crate::ClientHelloClaims::default()
    },
    (true, true, false, false, false)
)]
#[case::gui_pinned_window(
    crate::ClientHelloClaims {
        named_queues: false,
        swap_token: None,
        window: crate::WindowClaims {
            pinned: true,
            video_route: false,
        },
        ..crate::ClientHelloClaims::default()
    },
    (false, false, true, false, false)
)]
#[case::gui_window_video_route(
    crate::ClientHelloClaims {
        named_queues: false,
        swap_token: None,
        window: crate::WindowClaims {
            pinned: false,
            video_route: true,
        },
        ..crate::ClientHelloClaims::default()
    },
    (false, false, false, true, false)
)]
#[case::gui_single_window(
    crate::ClientHelloClaims {
        gui_window: crate::GuiWindowClaim::Single(Some(ACTIVATION_TOKEN.to_string())),
        ..crate::ClientHelloClaims::default()
    },
    (false, false, false, false, true)
)]
fn the_client_hello_advertisement_follows_the_connect_claims(
    #[case] claims: crate::ClientHelloClaims,
    #[case] advertised: (bool, bool, bool, bool, bool),
) {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;

    let (client, daemon) = UnixStream::pair().unwrap();
    let (hello_tx, hello_rx) = mpsc::channel::<String>();
    let peer = std::thread::spawn(move || {
        let mut writer = daemon.try_clone().unwrap();
        let mut reader = BufReader::new(daemon);
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::Hello(CtrlHello::current())).unwrap()
        )
        .unwrap();
        let mut client_hello = String::new();
        reader.read_line(&mut client_hello).unwrap();
        hello_tx.send(client_hello).unwrap();
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::UnifiedQueueState(UnifiedQueueStateData {
                queue: None,
                start_slot: None,
                status: PlayerStatus::default(),
                slots: Vec::new(),
                active_slot: None,
                revision: 0,
                source: QueueSource::Unknown,
                lineage: mbv_queue::QueueLineage::default(),
                in_flight_transition: None,
                queued_latest_transition: None,
            }))
            .unwrap()
        )
        .unwrap();
    });

    perform_handshake_with_role(
        SocketStream::Unix(client),
        || Ok("unused".to_string()),
        HandshakeRole::Client,
        &claims,
    )
    .unwrap();
    peer.join().unwrap();

    let client_hello = hello_rx.recv().unwrap();
    let (named_queues, swap_token, pinned_window, window_video_route, single_gui_window) =
        advertised;
    assert_eq!(
        client_hello.contains(mbv_ctrl::CTRL_CAP_NAMED_QUEUES),
        named_queues,
        "the Hello's named-queues capability must follow the connect's named-queues claim"
    );
    assert_eq!(
        client_hello.contains(OPEN_LAUNCH_TOKEN),
        swap_token,
        "the Hello's swap token must follow the connect's swap-token claim"
    );
    assert_eq!(
        client_hello.contains(mbv_ctrl::CTRL_CAP_PINNED_WINDOW),
        pinned_window,
        "the Hello's pinned-window capability must follow the connect's pinned-window claim"
    );
    assert_eq!(
        client_hello.contains(mbv_ctrl::CTRL_CAP_WINDOW_VIDEO_ROUTE),
        window_video_route,
        "the Hello's window-video-route capability must follow the connect's window-video-route claim"
    );
    assert_eq!(
        client_hello.contains(mbv_ctrl::CTRL_CAP_SINGLE_GUI_WINDOW),
        single_gui_window,
        "the Hello's single-gui-window capability must follow the connect's single-gui-window claim"
    );
    assert_eq!(
        client_hello.contains(ACTIVATION_TOKEN),
        single_gui_window,
        "the Hello's activation token goes out with the single-gui-window claim"
    );
}

/// Contract: `owner-publishes-remote-mpris` design D9 — the follower hello
/// claims `playback-follower` and no window capability, so the Owner admits it
/// as a restricted transport peer that holds no Client place. It keeps the plain
/// Client hello's queue-transport capabilities, so every item kind arrives.
#[test]
fn the_follower_hello_claims_playback_follower_and_no_window_capability() {
    let (client, daemon) = UnixStream::pair().unwrap();
    let (hello_tx, hello_rx) = mpsc::channel::<String>();
    let peer = std::thread::spawn(move || {
        let mut writer = daemon.try_clone().unwrap();
        let mut reader = BufReader::new(daemon);
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::Hello(CtrlHello::current())).unwrap()
        )
        .unwrap();
        let mut client_hello = String::new();
        reader.read_line(&mut client_hello).unwrap();
        hello_tx.send(client_hello).unwrap();
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::UnifiedQueueState(UnifiedQueueStateData {
                queue: None,
                start_slot: None,
                status: PlayerStatus::default(),
                slots: Vec::new(),
                active_slot: None,
                revision: 0,
                source: QueueSource::Unknown,
                lineage: mbv_queue::QueueLineage::default(),
                in_flight_transition: None,
                queued_latest_transition: None,
            }))
            .unwrap()
        )
        .unwrap();
    });

    let (_player, _events) = connect_stream_as(
        SocketStream::Unix(client),
        HandshakeRole::Follower,
        &crate::ClientHelloClaims::default(),
        PLAYBACK_OUTPUT_SEED_READ_TIMEOUT,
    )
    .unwrap();
    peer.join().unwrap();

    let client_hello = hello_rx.recv().unwrap();
    assert!(
        client_hello.contains(mbv_ctrl::CTRL_CAP_PLAYBACK_FOLLOWER),
        "the follower hello claims playback-follower — the claim is what the Owner \
         classifies the connection by"
    );
    for window_capability in [
        mbv_ctrl::CTRL_CAP_PINNED_WINDOW,
        mbv_ctrl::CTRL_CAP_WINDOW_VIDEO_ROUTE,
        mbv_ctrl::CTRL_CAP_SINGLE_GUI_WINDOW,
    ] {
        assert!(
            !client_hello.contains(window_capability),
            "a follower has no window, so its hello claims no {window_capability}"
        );
    }
    for transport in [
        mbv_ctrl::CTRL_CAP_ABS_QUEUE,
        mbv_ctrl::CTRL_CAP_ABS_BOOK_QUEUE,
        mbv_ctrl::CTRL_CAP_TWITCH_QUEUE,
        mbv_ctrl::CTRL_CAP_SUBSONIC_QUEUE,
    ] {
        assert!(
            client_hello.contains(transport),
            "the follower hello keeps the {transport} queue transport, so a queue of \
             that kind arrives whole"
        );
    }
}

/// The Owner's build identity is reported, never compared (issue #949 item 3):
/// a stand-along build-id difference never refuses, and `owner_build()` returns
/// the values the Owner's Hello carried, as Settings shows them.
#[test]
fn local_handshake_accepts_an_owner_with_a_different_build_id() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;

    let (client, daemon) = UnixStream::pair().unwrap();
    let peer = std::thread::spawn(move || {
        let mut writer = daemon.try_clone().unwrap();
        let mut reader = BufReader::new(daemon);
        let mut hello = CtrlHello::current();
        hello.build_id = "owner-build-other".to_string();
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::Hello(hello)).unwrap()
        )
        .unwrap();
        let mut client_hello = String::new();
        reader.read_line(&mut client_hello).unwrap();
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::UnifiedQueueState(UnifiedQueueStateData {
                queue: None,
                start_slot: None,
                status: PlayerStatus::default(),
                slots: Vec::new(),
                active_slot: None,
                revision: 0,
                source: QueueSource::Unknown,
                lineage: mbv_queue::QueueLineage::default(),
                in_flight_transition: None,
                queued_latest_transition: None,
            }))
            .unwrap()
        )
        .unwrap();
    });

    let (remote, _events) = connect_stream(
        SocketStream::Unix(client),
        &crate::ClientHelloClaims::default(),
    )
    .unwrap();
    peer.join().unwrap();

    let expected = BuildInfo {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        build_id: "owner-build-other".to_string(),
        wire_id: mbv_ctrl::wire_id().to_string(),
    };
    assert_eq!(remote.owner_build(), &expected);
}

/// A daemon on another ctrl protocol version is refused outright: the
/// handshake fails with an error that reads as incompatible, and this
/// Client sends nothing (no Hello, no credential) before it closes.
#[test]
fn a_daemon_on_another_protocol_version_is_refused_before_the_client_sends_anything() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;

    let (client, daemon) = UnixStream::pair().unwrap();
    let (sent_tx, sent_rx) = mpsc::channel::<usize>();
    let peer = std::thread::spawn(move || {
        let mut writer = daemon.try_clone().unwrap();
        let mut reader = BufReader::new(daemon);
        let mut hello = CtrlHello::current();
        hello.protocol_version = mbv_ctrl::CTRL_PROTOCOL_VERSION - 1;
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::Hello(hello)).unwrap()
        )
        .unwrap();
        // The refused Client drops its end; what it sent first, if anything,
        // is what this read returns.
        let mut received = String::new();
        let bytes = reader.read_line(&mut received).unwrap();
        sent_tx.send(bytes).unwrap();
    });

    let error = perform_handshake_with_role(
        SocketStream::Unix(client),
        || Ok("unused".to_string()),
        HandshakeRole::Client,
        &crate::ClientHelloClaims::default(),
    )
    .unwrap_err();
    peer.join().unwrap();

    assert!(
        error.is_incompatible_protocol(),
        "the refusal must read as incompatible, got: {error}"
    );
    assert_eq!(
        sent_rx.recv().unwrap(),
        0,
        "a refused Client sends nothing to the daemon"
    );
}
