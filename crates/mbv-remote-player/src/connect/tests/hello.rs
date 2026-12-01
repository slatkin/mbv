//! The Client Hello's claims: the pinned-surface advertisement, the window
//! launch token, `named-queues`, and `pinned-window`.

use super::*;

/// A swap token no other Hello field can contain.
const OPEN_LAUNCH_TOKEN: &str = "open-launch-token-7f3a";

/// The Hello advertisement follows the connect's claims
/// (`extract-client-core` EDGE-1 fix; gui-named-queues design D7): a TUI in a
/// pinned panel advertises `pinned-surface` and never `named-queues`, and the
/// GUI Client's local link advertises `named-queues`. The swap token goes out
/// with or without the pinned-surface claim, so the GUI Client the Owner
/// starts for Open completes that launch. A Client with a pinned window
/// advertises `pinned-window` (add-gui-pin-window D12). The `named-queues`
/// gate is the daemon's `broadcast_named_queue_event`.
#[rstest]
#[case::tui_in_a_pinned_panel(
    crate::ClientHelloClaims {
        pinned_surface: true,
        named_queues: false,
        swap_token: None,
        pinned_window: false,
    },
    (true, false, false, false)
)]
#[case::gui_local_link(
    crate::ClientHelloClaims {
        pinned_surface: false,
        named_queues: true,
        swap_token: None,
        pinned_window: false,
    },
    (false, true, false, false)
)]
#[case::gui_open_launch(
    crate::ClientHelloClaims {
        pinned_surface: false,
        named_queues: true,
        swap_token: Some(OPEN_LAUNCH_TOKEN.to_string()),
        pinned_window: false,
    },
    (false, true, true, false)
)]
#[case::gui_pinned_window(
    crate::ClientHelloClaims {
        pinned_surface: false,
        named_queues: false,
        swap_token: None,
        pinned_window: true,
    },
    (false, false, false, true)
)]
fn the_client_hello_advertisement_follows_the_connect_claims(
    #[case] claims: crate::ClientHelloClaims,
    #[case] advertised: (bool, bool, bool, bool),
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
        PeerBuild::MustMatch,
        &claims,
    )
    .unwrap();
    peer.join().unwrap();

    let client_hello = hello_rx.recv().unwrap();
    let (pinned_surface, named_queues, swap_token, pinned_window) = advertised;
    assert_eq!(
        client_hello.contains(mbv_ctrl::CTRL_CAP_PINNED_SURFACE),
        pinned_surface,
        "the Hello's pinned-surface capability must follow the connect's pinned-surface claim"
    );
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
}
