//! Ctrl accept-path behaviour: Hello classification, admission, and the
//! per-connection seeds a newly-attaching Client receives.

use super::*;
use crate::ctrl::CtrlClients;
use mbv_ctrl::{
    CTRL_CAP_FILESYSTEM_SHARE, CTRL_CAP_QUEUE_CREDENTIALS, CTRL_CAP_QUEUE_MOVE_SLOTS,
    CTRL_CAP_SNAPCLIENT_HOST,
};
use rstest::rstest;

/// A peer that delivers one byte of its Hello line per read and never a
/// newline, with the read bounds it was given.
#[derive(Default)]
struct TricklingPeer {
    bounds: Vec<Duration>,
}

impl HelloRead for TricklingPeer {
    fn bound_read(&mut self, remaining: Duration) {
        self.bounds.push(remaining);
    }

    fn read_part(&mut self, line: &mut String) -> std::io::Result<usize> {
        line.push('7');
        Ok(1)
    }
}

/// A clock that steps `step` on every reading, so a stalled Hello takes no test
/// time to outlast the deadline.
struct SteppingClock {
    now: std::cell::Cell<Instant>,
    step: Duration,
}

impl HelloClock for SteppingClock {
    fn now(&self) -> Instant {
        let now = self.now.get();
        self.now.set(now + self.step);
        now
    }
}

/// Contract: spec `ctrl-protocol` "TCP listener is at its connection limit" —
/// one total deadline bounds the whole Hello line, measured across reads
/// (commit 9aa66707d capped slots, but a per-read timeout let a peer that
/// trickles bytes hold one).
#[test]
fn a_hello_that_trickles_past_the_total_deadline_is_dropped() {
    let mut peer = TricklingPeer::default();
    let clock = SteppingClock {
        now: std::cell::Cell::new(Instant::now()),
        step: CTRL_HELLO_DEADLINE / 3,
    };

    assert!(read_hello_line(&mut peer, &clock).is_none());
    assert!(
        peer.bounds.windows(2).all(|pair| pair[1] < pair[0]),
        "each read gets less of the deadline: {:?}",
        peer.bounds
    );
}

/// A classified Hello that advertised (or did not advertise)
/// `named-queues`.
fn classified_hello(named_queues: bool) -> HelloClassification {
    HelloClassification {
        abs_progress: false,
        abs_book_progress: false,
        capabilities: crate::ctrl::PeerHelloCapabilities {
            named_queues: crate::ctrl::NamedQueues::of(named_queues),
            ..Default::default()
        },
        role: CtrlConnectionRole::Client,
        swap_token: None,
        activation_token: None,
    }
}

/// A classified local Client Hello: a plain Client, carrying `swap_token` and
/// `activation_token`, and marking its window with `single-gui-window` when
/// `gui_window` asks.
fn client_hello(
    swap_token: Option<&str>,
    activation_token: Option<&str>,
    gui_window: bool,
) -> HelloClassification {
    HelloClassification {
        abs_progress: false,
        abs_book_progress: false,
        capabilities: crate::ctrl::PeerHelloCapabilities {
            single_gui_window: crate::ctrl::Capability::of(gui_window),
            ..Default::default()
        },
        role: CtrlConnectionRole::Client,
        swap_token: swap_token.map(str::to_string),
        activation_token: activation_token.map(str::to_string),
    }
}

/// The one event a seed sent.
fn recv_seed(rx: &mpsc::Receiver<CtrlOutbound>) -> CtrlEvent {
    match rx.try_recv().expect("the seed was sent") {
        CtrlOutbound::Event(json) => serde_json::from_str(&json).unwrap(),
        CtrlOutbound::Flush(_) => panic!("expected a seed event"),
    }
}

/// Contract: design D3 of `gui-named-queues` (`named-queues`, "sent on
/// attach") — a Client that negotiated `named-queues` is handed the Owner's
/// list when it attaches, and a Client that did not receives nothing new.
#[test]
fn the_named_queue_list_reaches_a_client_that_attaches_with_the_capability() {
    let shared_queue = crate::tests::shared_queue_state();
    let current = mbv_queue::NamedQueueId::from_raw(1);
    shared_queue.note_named_queue_list(crate::core::NamedQueueListSeed {
        queues: vec![mbv_ctrl::NamedQueueEntry {
            id: current,
            name: "Default".to_string(),
            len: 0,
        }],
        current,
    });

    let (capable_tx, capable_rx) = mpsc::channel();
    seed_named_queue_list(&shared_queue, &classified_hello(true), &capable_tx);
    let (plain_tx, plain_rx) = mpsc::channel();
    seed_named_queue_list(&shared_queue, &classified_hello(false), &plain_tx);

    match recv_seed(&capable_rx) {
        CtrlEvent::NamedQueueList {
            queues,
            current: seed,
        } => {
            assert_eq!(seed, current);
            assert_eq!(queues.len(), 1);
        }
        other => panic!("expected the named-queue list, got {other:?}"),
    }
    assert!(
        plain_rx.try_recv().is_err(),
        "a Client without the capability receives nothing new"
    );
}

/// Contract: spec `named-queues` "Named queues are local-Owner only" and
/// design D3 — only the local Owner advertises `named-queues`. A Client
/// that connects to a packaged `mbvd` sees one queue and no create, rename,
/// or close of peer queues.
#[test]
fn only_the_local_owner_advertises_named_queues() {
    let packaged = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Packaged,
        CtrlTransport::Local,
        Some("control-token"),
    );
    let local = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );

    assert!(!packaged.supports(CTRL_CAP_NAMED_QUEUES));
    assert!(local.supports(CTRL_CAP_NAMED_QUEUES));
}

/// Contract: add-snapcast-service design D12 — only the local Owner
/// advertises `snapclient-host`. A Client that connects to a packaged
/// `mbvd` never sends it `ApplySnapclientSetup`.
#[test]
fn only_the_local_owner_advertises_snapclient_host() {
    let packaged = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Packaged,
        CtrlTransport::Local,
        Some("control-token"),
    );
    let local = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );

    assert!(!packaged.supports(CTRL_CAP_SNAPCLIENT_HOST));
    assert!(local.supports(CTRL_CAP_SNAPCLIENT_HOST));
}

/// Contract: add-gui-inline-video design D6 — only the local Owner advertises
/// `window-video-route`. A Client that connects to a packaged `mbvd` never
/// offers its window as the host of a run's mpv core.
#[test]
fn only_the_local_owner_advertises_the_window_video_route() {
    let packaged = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Packaged,
        CtrlTransport::Local,
        Some("control-token"),
    );
    let local = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );

    assert!(!packaged.supports(CTRL_CAP_WINDOW_VIDEO_ROUTE));
    assert!(local.supports(CTRL_CAP_WINDOW_VIDEO_ROUTE));
}

/// Contract: add-gui-inline-video design D16 — only the local Owner advertises
/// `single-gui-window`. A Client that connects to a packaged `mbvd` never asks
/// it for a GUI window and knows its launch check must open its own.
#[test]
fn only_the_local_owner_advertises_single_gui_window() {
    let packaged = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Packaged,
        CtrlTransport::Local,
        Some("control-token"),
    );
    let local = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );

    assert!(!packaged.supports(CTRL_CAP_SINGLE_GUI_WINDOW));
    assert!(local.supports(CTRL_CAP_SINGLE_GUI_WINDOW));
}

/// Contract: change `toggle-video-in-window` design D1 — only the local Owner
/// advertises `window-video-handoff`. A Client that connects to a packaged
/// `mbvd` falls back to the passive offer instead of a switch no run would
/// follow.
#[test]
fn only_the_local_owner_advertises_the_window_video_handoff() {
    let packaged = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Packaged,
        CtrlTransport::Local,
        Some("control-token"),
    );
    let local = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );

    assert!(!packaged.supports(CTRL_CAP_WINDOW_VIDEO_HANDOFF));
    assert!(local.supports(CTRL_CAP_WINDOW_VIDEO_HANDOFF));
}

/// Contract: spec `ctrl-protocol` *Queue credential transport is additively
/// negotiated* — only packaged `mbvd` advertises `queue-credentials`, so the
/// Local Owner never receives a Queue credential it would reject.
#[test]
fn only_the_packaged_owner_advertises_queue_credentials() {
    let packaged = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Packaged,
        CtrlTransport::Local,
        Some("control-token"),
    );
    let local = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );

    assert!(packaged.supports(CTRL_CAP_QUEUE_CREDENTIALS));
    assert!(!local.supports(CTRL_CAP_QUEUE_CREDENTIALS));
}

/// Contract: output-priority design D6 — only a runtime that supplies the
/// Local output hooks advertises `output-devices`, and it advertises the
/// capability also when those hooks hold no host: a Client never asks the
/// packaged `mbvd` for this machine's output devices.
#[test]
fn only_the_local_output_hooks_advertise_output_devices() {
    let with_hooks = daemon_hello(
        DaemonHelloCaps {
            local_hooks: crate::ctrl::Capability::Supported,
            ..Default::default()
        },
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );
    let without_hooks = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );

    assert!(with_hooks.supports(CTRL_CAP_OUTPUT_DEVICES));
    assert!(!without_hooks.supports(CTRL_CAP_OUTPUT_DEVICES));
}

/// Contract: add-subsonic-service design D10 — `subsonic-queue` is a static
/// transport capability of the build, so every role advertises it, with no
/// stored Subsonic setup and no runtime hook. A Client never meets a current
/// Owner that cannot play a Subsonic item.
#[test]
fn every_daemon_role_advertises_subsonic_queue() {
    let packaged = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Packaged,
        CtrlTransport::Local,
        Some("control-token"),
    );
    let local = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );
    assert!(packaged.supports(CTRL_CAP_SUBSONIC_QUEUE));
    assert!(local.supports(CTRL_CAP_SUBSONIC_QUEUE));
}

/// Contract: spec `ctrl-protocol` *The Filesystem share request is Owner-only
/// and additively negotiated* — only the per-user Owner advertises
/// `filesystem-share`, and only on a Unix connection. The Owner's TCP hello and
/// every packaged `mbvd` hello leave it out, so no Client asks a peer Owner or
/// a packaged daemon to serve a file it does not hold (design D8).
#[rstest]
#[case::local_unix(DaemonRole::Local, CtrlTransport::Local, true)]
#[case::local_tcp(DaemonRole::Local, CtrlTransport::Tcp, false)]
#[case::packaged_unix(DaemonRole::Packaged, CtrlTransport::Local, false)]
#[case::packaged_tcp(DaemonRole::Packaged, CtrlTransport::Tcp, false)]
fn only_the_local_owner_advertises_filesystem_share(
    #[case] role: DaemonRole,
    #[case] transport: CtrlTransport,
    #[case] advertised: bool,
) {
    let hello = daemon_hello(
        DaemonHelloCaps::default(),
        role,
        transport,
        Some("control-token"),
    );

    assert_eq!(hello.supports(CTRL_CAP_FILESYSTEM_SHARE), advertised);
}

/// Contract: gui-native-drag-and-drop design D15 — `queue-move-slots` is a
/// static capability of the daemon build, so every role that dispatches
/// `UnifiedQueueMoveSlots` advertises it. A Client never sends the one-command
/// move to an Owner whose Hello leaves it out.
#[test]
fn every_daemon_role_advertises_queue_move_slots() {
    let packaged = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Packaged,
        CtrlTransport::Local,
        Some("control-token"),
    );
    let local = daemon_hello(
        DaemonHelloCaps::default(),
        DaemonRole::Local,
        CtrlTransport::Local,
        Some("control-token"),
    );

    assert!(packaged.supports(CTRL_CAP_QUEUE_MOVE_SLOTS));
    assert!(local.supports(CTRL_CAP_QUEUE_MOVE_SLOTS));
}

/// Contract: add-snapcast-service design D12 — a service-setup admin
/// connection carries both setup rereads, `ApplyServiceSetup` and
/// `ApplySnapclientSetup`; every other command stays rejected on the
/// restricted role.
#[test]
fn the_service_setup_admin_role_admits_both_setup_rereads() {
    let service = CtrlCmd::ApplyServiceSetup {
        kind: mbv_queue::ServiceKind::Audiobookshelf,
        revision: 1,
    };
    let snapclient = CtrlCmd::ApplySnapclientSetup { revision: 1 };
    let other = CtrlCmd::Stop;

    assert_eq!(
        restricted_command_rejection(CtrlConnectionRole::ServiceSetupAdmin, &service),
        None
    );
    assert_eq!(
        restricted_command_rejection(CtrlConnectionRole::ServiceSetupAdmin, &snapclient),
        None
    );
    assert!(restricted_command_rejection(CtrlConnectionRole::ServiceSetupAdmin, &other).is_some());
}

/// Contract: design D9 — a follower connection sends this Owner's transport
/// commands and nothing else. A transport command is admitted, and a queue
/// edit that would change what the Owner holds is rejected with a reason,
/// including a `Play` intent, which starts a run from item ids.
#[rstest]
#[case(CtrlCmd::PlayerCmd(mbv_ctrl::WireCommand::TogglePause), true)]
#[case(
    CtrlCmd::PlaybackIntent(mbv_ctrl::PlaybackIntent {
        request_id: 1,
        generation: 1,
        action: mbv_ctrl::PlaybackIntentAction::Play {
            item_ids: vec!["a".into()],
            start_idx: 0,
            start_ticks: 0,
            source: mbv_queue::QueueSource::Album,
        },
    }),
    false
)]
#[case(
    CtrlCmd::UnifiedQueueRemoveSlot {
        slot_id: 7,
        op: None,
        queue: None,
    },
    false
)]
fn a_follower_sends_transport_commands_and_nothing_else(
    #[case] cmd: CtrlCmd,
    #[case] admitted: bool,
) {
    let rejection = restricted_command_rejection(CtrlConnectionRole::Follower, &cmd);

    assert_eq!(
        rejection.is_none(),
        admitted,
        "rejection reason: {rejection:?}"
    );
}

/// A registry with one local Client attached, so `has_driver` is true and
/// the `ExclusiveOwner` refusal fires under Stay-alive off.
fn registry_with_driver() -> (CtrlClients, mpsc::Receiver<CtrlOutbound>) {
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut clients = CtrlClients::new(
        merged_tx,
        Arc::new(mbv_ctrl::AttachedClientsCell::default()),
        Arc::new(crate::PendingOpenToken::default()),
    );
    let (client_tx, client_rx) = mpsc::channel::<CtrlOutbound>();
    clients.connect_with_role(
        client_tx,
        CtrlTransport::Local,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities::default(),
        CtrlConnectionRole::Client,
    );
    (clients, client_rx)
}

/// Contract: spec daemon-lifecycle "Pin swap with Stay Alive off" /
/// design D4 — a Hello carrying the pending one-shot swap token is the
/// replacement Client the Owner itself started, so it is admitted
/// despite `ExclusiveOwner`, and the refusal event is not sent.
#[test]
fn matching_swap_token_is_admitted_despite_exclusive_owner() {
    let (clients, _client_rx) = registry_with_driver();
    clients.pending_open().publish("token-1".to_string());
    let (ev_tx, ev_rx) = mpsc::channel::<CtrlOutbound>();

    let outcome = send_admission_refusal(
        &clients,
        DaemonRole::Local,
        CtrlTransport::Local,
        false,
        &client_hello(Some("token-1"), None, false),
        &ev_tx,
    );

    assert!(matches!(outcome, AdmissionOutcome::AdmittedOpen(_)));
    assert!(ev_rx.try_recv().is_err());
}

/// Contract: design D4 — the token is consumed at once, so it works for
/// one connection only; a second Hello presenting the same token is
/// refused with the exclusive-owner reason like any user-started Client.
#[test]
fn a_swap_token_is_spent_on_first_use() {
    let (clients, _client_rx) = registry_with_driver();
    clients.pending_open().publish("token-1".to_string());
    let (ev_tx, ev_rx) = mpsc::channel::<CtrlOutbound>();

    let first = send_admission_refusal(
        &clients,
        DaemonRole::Local,
        CtrlTransport::Local,
        false,
        &client_hello(Some("token-1"), None, false),
        &ev_tx,
    );
    let second = send_admission_refusal(
        &clients,
        DaemonRole::Local,
        CtrlTransport::Local,
        false,
        &client_hello(Some("token-1"), None, false),
        &ev_tx,
    );

    assert!(matches!(first, AdmissionOutcome::AdmittedOpen(_)));
    assert!(matches!(second, AdmissionOutcome::Refused));
    // The second Hello was refused with the exclusive-owner reason.
    ev_rx.try_recv().unwrap();
}

/// Contract: design D4 — the token is consumed whatever the admission
/// outcome. Under Stay-alive on nothing refuses the replacement, but the
/// swap must still complete when it attaches (it guards against the
/// machine waiting out its deadline after a successful attach).
#[test]
fn the_swap_token_is_consumed_when_stay_alive_admits_normally() {
    let (clients, _client_rx) = registry_with_driver();
    clients.pending_open().publish("token-1".to_string());
    let (ev_tx, _ev_rx) = mpsc::channel::<CtrlOutbound>();

    let outcome = send_admission_refusal(
        &clients,
        DaemonRole::Local,
        CtrlTransport::Local,
        true,
        &client_hello(Some("token-1"), None, false),
        &ev_tx,
    );

    assert!(matches!(outcome, AdmissionOutcome::AdmittedOpen(_)));
    assert!(
        !clients.pending_open().take_matching(Some("token-1")),
        "the first Hello spent the token"
    );
}

/// Contract: design D4 — the shutting-down refusal still wins, even for
/// a Hello that carries the pending swap token.
#[test]
fn shutting_down_refusal_wins_over_the_swap_token() {
    let (mut clients, _client_rx) = registry_with_driver();
    clients.shutting_down = true;
    clients.pending_open().publish("token-1".to_string());
    let (ev_tx, ev_rx) = mpsc::channel::<CtrlOutbound>();

    let outcome = send_admission_refusal(
        &clients,
        DaemonRole::Local,
        CtrlTransport::Local,
        false,
        &client_hello(Some("token-1"), None, false),
        &ev_tx,
    );

    assert!(matches!(outcome, AdmissionOutcome::Refused));
    // The shutting-down refusal event was sent to the Hello.
    ev_rx.try_recv().unwrap();
    // The token stays pending: a refused Hello does not spend it.
    assert!(clients.pending_open().take_matching(Some("token-1")));
}

/// A registry with one local GUI window attached, so a second GUI window is
/// the one thing the admission refuses. Returns the registry and the receiver
/// of the events the Owner sends the attached window.
fn registry_with_gui_window() -> (CtrlClients, mpsc::Receiver<CtrlOutbound>) {
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut clients = CtrlClients::new(
        merged_tx,
        Arc::new(mbv_ctrl::AttachedClientsCell::default()),
        Arc::new(crate::PendingOpenToken::default()),
    );
    let (gui_tx, gui_rx) = mpsc::channel::<CtrlOutbound>();
    clients.connect_with_role(
        gui_tx,
        CtrlTransport::Local,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities {
            single_gui_window: crate::ctrl::Capability::Supported,
            ..crate::ctrl::PeerHelloCapabilities::default()
        },
        CtrlConnectionRole::Client,
    );
    (clients, gui_rx)
}

/// Contract: spec gui-single-window "Two launches race" and design D16 — a
/// second GUI window's Hello is refused as an already-open window, even under
/// Stay-alive off where a second Client meets `ExclusiveOwner`, and the
/// attached window comes forward with the refused launch's token.
#[test]
fn a_second_gui_window_is_refused_and_the_attached_one_comes_forward() {
    let (clients, gui_rx) = registry_with_gui_window();
    let (ev_tx, ev_rx) = mpsc::channel::<CtrlOutbound>();

    let outcome = send_admission_refusal(
        &clients,
        DaemonRole::Local,
        CtrlTransport::Local,
        false,
        &client_hello(None, Some("token-second"), true),
        &ev_tx,
    );

    assert!(matches!(outcome, AdmissionOutcome::Refused));
    assert!(matches!(
        recv_seed(&ev_rx),
        CtrlEvent::Disconnected {
            reason: mbv_ctrl::DisconnectReason::GuiWindowAlreadyOpen
        }
    ));
    let focus = recv_seed(&gui_rx);
    let CtrlEvent::FocusWindow { activation_token } = focus else {
        panic!("expected a focus request, got {focus:?}");
    };
    assert_eq!(activation_token.as_deref(), Some("token-second"));
}

/// Contract: design D16 — the local Owner keeps one GUI window. A second GUI
/// window under Stay-alive on meets the same refusal, so a launch never opens
/// a second window.
#[test]
fn a_second_gui_window_is_refused_under_stay_alive_too() {
    let (clients, _gui_rx) = registry_with_gui_window();
    let (ev_tx, ev_rx) = mpsc::channel::<CtrlOutbound>();

    let outcome = send_admission_refusal(
        &clients,
        DaemonRole::Local,
        CtrlTransport::Local,
        true,
        &client_hello(None, None, true),
        &ev_tx,
    );

    assert!(matches!(outcome, AdmissionOutcome::Refused));
    assert!(matches!(
        recv_seed(&ev_rx),
        CtrlEvent::Disconnected {
            reason: mbv_ctrl::DisconnectReason::GuiWindowAlreadyOpen
        }
    ));
}

/// The secret value that the malformed payload below carries.
const CREDENTIAL_SECRET: &str = "subsonic-token-6f1c2a";

/// Contract: spec `packaged-queue-credentials` "Queue credentials never leave
/// packaged mbvd", scenario "Malformed credential payload", and design D9 — a
/// control command that does not decode is logged and rejected with no value
/// from its payload. Serde's own text quotes the string value that it
/// rejected, so the daemon reports the error class, the line, and the column
/// only.
#[test]
fn a_malformed_credential_value_reaches_neither_the_log_nor_the_rejection_reason() {
    // A replacement whose credential list holds the bare secret where one
    // credential object belongs: a Client that encoded only the value.
    let line = serde_json::json!({
        "UnifiedQueueReplace": {
            "items": [],
            "start_idx": null,
            "credentials": [CREDENTIAL_SECRET],
        }
    })
    .to_string();
    let error = decode_ctrl_cmd(&line).expect_err("the credential list does not decode");
    assert!(
        error.to_string().contains(CREDENTIAL_SECRET),
        "the serde text quotes a rejected string value, or this test proves nothing"
    );

    let failure = CtrlParseFailure::of(&error);

    // The parse-failure log line carries these fields, and the request echo
    // carries the reason.
    let logged = format!("{failure:?}");
    assert!(!logged.contains(CREDENTIAL_SECRET), "logged {logged}");
    let reason = failure.reason();
    assert!(
        !reason.contains(CREDENTIAL_SECRET),
        "rejected with {reason}"
    );
}
