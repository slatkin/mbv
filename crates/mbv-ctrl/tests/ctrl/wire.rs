use super::*;

// ctrl-protocol-conformance: the `protocol/ctrl/v10` corpus owns every wire
// shape (tag pins, encode bytes, decode round-trips); the tests below keep
// only the contracts no fixture row owns — additive-decode tolerances,
// fail-closed refusals, and behavioral predicates.

// A command with no ctrl wire form is refused fail-closed (design A2): the
// caller receives the unencodable command back, nothing is delivered, and the
// calling process survives — no unreachable!() abort.
#[test]
fn local_only_command_is_refused_without_wire_encoding() {
    let cmd = PlayerCommand::JumpTo {
        slot_id: mbv_queue::QueueSlotId::from_raw(3),
        request_id: 9,
        generation: 9,
        resume_ticks: None,
    };

    // The transport refuses to encode it, returning the command.
    assert!(
        matches!(
            WireCommand::try_from_player_command(cmd),
            Err(PlayerCommand::JumpTo { slot_id, .. }) if slot_id.raw() == 3
        ),
        "JumpTo has no wire form and must be refused with the command returned"
    );
}

// queue-content-shuffle task 2.1: the shuffle command carries an optional
// queue operation id, so a peer that sends none still decodes and the owner
// answers it like any other queue edit. The corpus pins the canonical shape;
// this pins the missing-field decode tolerance.
#[test]
fn queue_shuffle_payload_without_op_decodes() {
    let decoded: CtrlCmd = serde_json::from_str(r#"{"UnifiedQueueShuffle":{}}"#).unwrap();
    let CtrlCmd::UnifiedQueueShuffle { op, .. } = decoded else {
        panic!("decoded to another command")
    };
    assert_eq!(op, None);
}

// gui-named-queues task 4.1: `queue` is additive on every queue edit — a
// payload from a peer that predates the field decodes with `None`, which
// means the current queue. The corpus pins the populated shape.
#[test]
fn queue_edit_payload_without_queue_decodes_as_the_current_queue() {
    let decoded: CtrlCmd =
        serde_json::from_str(r#"{"UnifiedQueueAppend":{"items":[],"before":null}}"#).unwrap();
    let CtrlCmd::UnifiedQueueAppend { queue, .. } = decoded else {
        panic!("decoded to another command")
    };
    assert_eq!(queue, None);
}

// The playback order left the wire (queue-content-shuffle task 5.2): a
// payload from a peer built before the change that still carries
// `play_order` decodes with the unknown field ignored.
#[test]
fn player_status_with_legacy_play_order_field_still_decodes() {
    let mut value = serde_json::to_value(PlayerStatus::default()).unwrap();
    value
        .as_object_mut()
        .unwrap()
        .insert("play_order".to_string(), serde_json::json!("Shuffle"));

    let decoded: PlayerStatus = serde_json::from_value(value).unwrap();
    assert!(!decoded.active);
    assert_eq!(decoded.queue_len, 0);
}

// gui-hero-design-polish task 1.4: the Emby person `id` and `primary_image_tag`
// are additive on the shared queue item payload (design D3); the conformance
// fixture pins the populated shape, and this pins the decode tolerance — a
// payload from a peer that predates the fields decodes both as empty.
#[test]
fn queue_item_person_payload_without_image_fields_decodes_empty() {
    use mbv_queue::QueueItem;

    let mut payload = serde_json::to_value(QueueItem::Emby(Box::new(stub_media_item()))).unwrap();
    payload["people"] = serde_json::json!([{"name": "Jane Doe", "role": "Lead", "kind": "Actor"}]);

    let decoded: QueueItem = serde_json::from_value(payload).unwrap();

    let QueueItem::Emby(emby) = decoded else {
        panic!("expected an Emby item")
    };
    assert_eq!(emby.people[0].id, "");
    assert_eq!(emby.people[0].primary_image_tag, "");
}

#[rstest::rstest]
#[case::report_pinned_window(
    CtrlCmd::ReportPinnedWindow {
        pinned: true,
        hidden: true,
    },
    false
)]
#[case::remove_slot(CtrlCmd::UnifiedQueueRemoveSlot { slot_id: 1, op: None, queue: None }, true)]
#[case::remove_slots(CtrlCmd::UnifiedQueueRemoveSlots { slot_ids: vec![1, 2], op: None, queue: None }, true)]
#[case::move_slot(CtrlCmd::UnifiedQueueMoveSlot { slot_id: 1, to_index: 0, op: None, queue: None }, true)]
#[case::move_slots(
    CtrlCmd::UnifiedQueueMoveSlots {
        runs: vec![UnifiedQueueSlotRun {
            slot_ids: vec![2, 3],
            before: Some(1),
        }],
        op: None,
        queue: None,
    },
    true
)]
#[case::shuffle(CtrlCmd::UnifiedQueueShuffle { op: None, queue: None }, true)]
#[case::clear(CtrlCmd::UnifiedQueueClear, true)]
#[case::clear_op(CtrlCmd::UnifiedQueueClearOp { op: QueueOpId(1), queue: None }, true)]
#[case::refresh(CtrlCmd::UnifiedQueueRefresh { op: QueueOpId(1) }, true)]
#[case::apply_progress(
    CtrlCmd::UnifiedQueueApplyProgress {
        op: QueueOpId(1),
        updates: vec![ProgressUpdate {
            content_id: mbv_queue::QueueItemContentId::Feed("feed-id".into()),
            position_ticks: 42,
            finished: false,
        }],
    },
    true
)]
#[case::play_slot(CtrlCmd::UnifiedQueuePlaySlot { slot_id: 1, op: None, queue: None }, false)]
#[case::stop(CtrlCmd::Stop, false)]
#[case::apply_snapclient_setup(CtrlCmd::ApplySnapclientSetup { revision: 1 }, false)]
#[case::shutdown(CtrlCmd::RequestShutdown, false)]
#[case::named_queue_show(
    CtrlCmd::NamedQueueShow {
        queue: mbv_queue::NamedQueueId::from_raw(2),
    },
    false
)]
#[case::window_video_route_offer(CtrlCmd::WindowVideoRouteOffer, false)]
#[case::window_video_route_withdraw(CtrlCmd::WindowVideoRouteWithdraw, false)]
#[case::window_video_route_switch(
    CtrlCmd::WindowVideoRouteSwitch { in_window: true },
    false
)]
#[case::window_video_core_ready(CtrlCmd::WindowVideoCoreReady { run: 6 }, false)]
#[case::window_video_core_failed(
    CtrlCmd::WindowVideoCoreFailed {
        run: 6,
        reason: "the window renderer is not active".to_owned(),
    },
    false
)]
#[case::focus_gui_window(
    CtrlCmd::FocusGuiWindow {
        activation_token: Some("activation-token".to_owned()),
        pin: true,
    },
    false
)]
fn owner_persists_only_after_queue_edits(#[case] cmd: CtrlCmd, #[case] persists: bool) {
    assert_eq!(cmd.mutates_owner_queue(), persists);
}

// switch-output-without-hand-off task 1.3: the new command's wire tag is
// pinned by an explicit `serde(rename)`, so a Rust-side rename cannot move it.
#[test]
fn switch_playback_output_tag_is_pinned() {
    let wire = serde_json::to_string(&CtrlCmd::SwitchPlaybackOutput(OutputSelection::Local))
        .expect("the command encodes");
    assert_eq!(wire, r#"{"SwitchPlaybackOutput":"Local"}"#);
}

// add-snapcast-service task 4.1: the command's wire tag is pinned by an
// explicit `serde(rename)`, so a Rust-side rename cannot move it. The
// command requires the owner and never mutates the queue.
#[test]
fn apply_snapclient_setup_tag_is_pinned() {
    let wire = serde_json::to_string(&CtrlCmd::ApplySnapclientSetup { revision: 42 })
        .expect("the command encodes");
    assert_eq!(wire, r#"{"ApplySnapclientSetup":{"revision":42}}"#);
}
// add-snapcast-service task 4.1: the applied answer round-trips.
#[test]
fn snapclient_setup_applied_round_trips() {
    let applied = CtrlEvent::SnapclientSetupApplied { revision: 7 };
    assert!(matches!(
        serde_json::from_str::<CtrlEvent>(&serde_json::to_string(&applied).unwrap()).unwrap(),
        CtrlEvent::SnapclientSetupApplied { revision: 7 }
    ));
}

// add-snapcast-service task 4.1: every rejection reason keeps its pinned
// wire tag across the round trip.
#[rstest::rstest]
#[case::revision_mismatch(SnapclientSetupRejection::RevisionMismatch, "RevisionMismatch")]
#[case::program_missing(SnapclientSetupRejection::ProgramMissing, "ProgramMissing")]
#[case::unsupported(SnapclientSetupRejection::Unsupported, "Unsupported")]
#[case::storage_unavailable(SnapclientSetupRejection::StorageUnavailable, "StorageUnavailable")]
fn snapclient_setup_rejected_round_trips(
    #[case] reason: SnapclientSetupRejection,
    #[case] tag: &str,
) {
    let rejected = CtrlEvent::SnapclientSetupRejected {
        revision: 7,
        reason,
    };
    let wire = serde_json::to_string(&rejected).unwrap();
    assert!(
        wire.contains(&format!(r#""reason":"{tag}""#)),
        "{wire} carries the pinned {tag} tag"
    );
    assert!(matches!(
        serde_json::from_str::<CtrlEvent>(&wire).unwrap(),
        CtrlEvent::SnapclientSetupRejected { revision: 7, reason: decoded } if decoded == reason
    ));
}

// mbvd-queue-credentials task 2.1: the `Debug` form of a Queue credential
// names its identity fields and no secret value, so a log line or an error
// text never carries one (design D9). The corpus pins the wire shape.
#[rstest::rstest]
#[case::audiobookshelf(
    QueueCredential::Audiobookshelf {
        server_url: "https://audiobookshelf.example".to_owned(),
        api_key: ServiceSecret::from("abs-api-key-secret"),
    },
    "abs-api-key-secret"
)]
#[case::subsonic_token(
    QueueCredential::Subsonic {
        server_url: "https://subsonic.example".to_owned(),
        username: "some-user".to_owned(),
        token: ServiceSecret::from("subsonic-token-secret"),
        salt: ServiceSecret::from("subsonic-salt"),
    },
    "subsonic-token-secret"
)]
#[case::subsonic_salt(
    QueueCredential::Subsonic {
        server_url: "https://subsonic.example".to_owned(),
        username: "some-user".to_owned(),
        token: ServiceSecret::from("subsonic-token"),
        salt: ServiceSecret::from("subsonic-salt-secret"),
    },
    "subsonic-salt-secret"
)]
fn queue_credential_debug_names_no_secret(
    #[case] credential: QueueCredential,
    #[case] secret: &str,
) {
    let debug = format!("{credential:?}");
    assert!(
        !debug.contains(secret),
        "{debug} must not hold a secret value"
    );
    assert!(debug.contains("<redacted>"), "{debug} must mark a secret");
}

// add-subsonic-service task 6.3: the capability's wire string is pinned so a
// constant rename cannot move it, and a hello that carries it round-trips —
// the corpus pins the hello shapes it builds, and `current()` is not one.
#[test]
fn subsonic_queue_capability_wire_string_is_pinned() {
    assert_eq!(CTRL_CAP_SUBSONIC_QUEUE, "subsonic-queue");
    let hello = CtrlHello::current();
    let wire = serde_json::to_string(&hello).expect("the hello encodes");
    assert!(
        wire.contains(r#""subsonic-queue""#),
        "{wire} carries the pinned subsonic-queue capability"
    );
    let decoded: CtrlHello = serde_json::from_str(&wire).unwrap();
    assert!(decoded.supports(CTRL_CAP_SUBSONIC_QUEUE));
}

// add-gui-inline-video task 3.2: the window video route vocabulary is additive
// within protocol version 10, so every tag is pinned by an explicit
// `serde(rename)` and every payload round-trips. toggle-video-in-window task
// 1.1 adds the handoff command in both directions.
#[rstest::rstest]
#[case::offer(CtrlCmd::WindowVideoRouteOffer, r#""window_video_route_offer""#)]
#[case::withdraw(CtrlCmd::WindowVideoRouteWithdraw, r#""window_video_route_withdraw""#)]
#[case::switch_in_window(
    CtrlCmd::WindowVideoRouteSwitch { in_window: true },
    r#"{"window_video_route_switch":{"in_window":true}}"#
)]
#[case::switch_to_child(
    CtrlCmd::WindowVideoRouteSwitch { in_window: false },
    r#"{"window_video_route_switch":{"in_window":false}}"#
)]
#[case::core_ready(
    CtrlCmd::WindowVideoCoreReady { run: 6 },
    r#"{"window_video_core_ready":{"run":6}}"#
)]
#[case::core_failed(
    CtrlCmd::WindowVideoCoreFailed {
        run: 6,
        reason: "renderer inactive".to_owned(),
    },
    r#"{"window_video_core_failed":{"run":6,"reason":"renderer inactive"}}"#
)]
fn window_video_route_commands_keep_their_pinned_tags(#[case] cmd: CtrlCmd, #[case] wire: &str) {
    assert_eq!(
        serde_json::to_string(&cmd).expect("the command encodes"),
        wire
    );
    let decoded: CtrlCmd = serde_json::from_str(wire).expect("the command decodes");
    assert_eq!(
        serde_json::to_string(&decoded).expect("the decoded command encodes"),
        wire
    );
}

// add-gui-inline-video task 3.2: the Owner's core request keeps its pinned tag
// and round-trips; the run counter, the IPC socket path, and the mpv options
// are its whole payload.
#[test]
fn window_video_core_request_keeps_its_pinned_tag_and_round_trips() {
    let request = CtrlEvent::WindowVideoCoreRequest {
        run: 6,
        socket_path: "/tmp/mbv-window-video.sock".to_owned(),
        options: vec!["--no-config".to_owned(), "--vo=gpu".to_owned()],
    };
    assert_eq!(
        serde_json::to_value(&request).expect("the event encodes"),
        serde_json::json!({
            "window_video_core_request": {
                "run": 6,
                "socket_path": "/tmp/mbv-window-video.sock",
                "options": ["--no-config", "--vo=gpu"],
            }
        })
    );
    let wire = serde_json::to_string(&request).expect("the event encodes");
    let decoded: CtrlEvent = serde_json::from_str(&wire).expect("the event decodes");
    assert_eq!(
        serde_json::to_string(&decoded).expect("the decoded event encodes"),
        wire
    );
}

// change `toggle-video-in-window` review finding 4: the Owner's withdrawal of a
// core request keeps its pinned tag and round-trips; the run it withdrew is its
// whole payload.
#[test]
fn window_video_core_stop_keeps_its_pinned_tag_and_round_trips() {
    let stop = CtrlEvent::WindowVideoCoreStop { run: 6 };
    assert_eq!(
        serde_json::to_value(&stop).expect("the event encodes"),
        serde_json::json!({ "window_video_core_stop": { "run": 6 } })
    );
    let wire = serde_json::to_string(&stop).expect("the event encodes");
    let decoded: CtrlEvent = serde_json::from_str(&wire).expect("the event decodes");
    assert_eq!(
        serde_json::to_string(&decoded).expect("the decoded event encodes"),
        wire
    );
}

// add-gui-inline-video task 10.1: the launch's focus request keeps its pinned
// tag and round-trips, with and without an activation token and with either
// pin flag (design D17).
#[rstest::rstest]
#[case(
    CtrlCmd::FocusGuiWindow {
        activation_token: Some("activation-token".to_owned()),
        pin: true,
    },
    r#"{"focus_gui_window":{"activation_token":"activation-token","pin":true}}"#
)]
#[case(
    CtrlCmd::FocusGuiWindow {
        activation_token: None,
        pin: false,
    },
    r#"{"focus_gui_window":{"activation_token":null,"pin":false}}"#
)]
fn focus_gui_window_keeps_its_pinned_tag(#[case] cmd: CtrlCmd, #[case] wire: &str) {
    assert_eq!(
        serde_json::to_string(&cmd).expect("the command encodes"),
        wire
    );
    let decoded: CtrlCmd = serde_json::from_str(wire).expect("the command decodes");
    assert_eq!(
        serde_json::to_string(&decoded).expect("the decoded command encodes"),
        wire
    );
}

// add-gui-inline-video task 10.1: the Owner's answers to a launch and its
// focus request to the attached window keep their pinned tags and round-trip
// (design D16, D18).
#[rstest::rstest]
#[case(CtrlEvent::GuiWindowFocused, r#""gui_window_focused""#)]
#[case(CtrlEvent::NoGuiWindow, r#""no_gui_window""#)]
#[case(
    CtrlEvent::FocusWindow {
        activation_token: Some("activation-token".to_owned()),
    },
    r#"{"focus_window":{"activation_token":"activation-token"}}"#
)]
#[case(
    CtrlEvent::FocusWindow {
        activation_token: None,
    },
    r#"{"focus_window":{"activation_token":null}}"#
)]
fn single_gui_window_events_keep_their_pinned_tags(#[case] event: CtrlEvent, #[case] wire: &str) {
    assert_eq!(
        serde_json::to_string(&event).expect("the event encodes"),
        wire
    );
    let decoded: CtrlEvent = serde_json::from_str(wire).expect("the event decodes");
    assert_eq!(
        serde_json::to_string(&decoded).expect("the decoded event encodes"),
        wire
    );
}
