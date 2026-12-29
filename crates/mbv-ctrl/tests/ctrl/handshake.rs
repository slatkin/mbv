use super::*;

// emby-session-output-followups task 4.1: `build_id` and `wire_id` are
// additive (design D2 keeps CTRL_PROTOCOL_VERSION at 10), so they must
// round-trip and a peer that predates the fields must decode empty values.
#[test]
fn hello_identity_fields_round_trip_and_missing_fields_decode_empty() {
    let hello = CtrlHello::current();

    let wire = serde_json::to_string(&hello).unwrap();
    let decoded: CtrlHello = serde_json::from_str(&wire).unwrap();
    assert_eq!(decoded.build_id, BUILD_ID);
    assert_eq!(decoded.wire_id, wire_id());

    let stale: CtrlHello =
        serde_json::from_str(r#"{"protocol_version":10,"app_version":"0.0.0","capabilities":[]}"#)
            .unwrap();
    assert_eq!(stale.build_id, "");
    assert_eq!(stale.wire_id, "");
}

#[test]
fn current_hello_validates() {
    CtrlHello::current().validate_peer().unwrap();
    assert_eq!(CtrlHello::current().protocol_version, CTRL_PROTOCOL_VERSION);
}

#[test]
fn hello_rejects_incompatible_protocol_version() {
    let mut hello = CtrlHello::current();
    hello.protocol_version += 1;
    assert!(hello.validate_peer().is_err());
}

/// A version mismatch is named apart from every other refusal, so a Client
/// can report it instead of treating the peer as merely unreachable.
#[test]
fn a_version_mismatch_is_the_only_refusal_that_reads_as_incompatible_protocol() {
    for version in [CTRL_PROTOCOL_VERSION - 1, CTRL_PROTOCOL_VERSION + 1] {
        let mut hello = CtrlHello::current();
        hello.protocol_version = version;
        let error = hello.validate_peer().unwrap_err();
        assert!(error.is_incompatible_protocol(), "version {version}");
    }

    let mut missing = CtrlHello::current();
    missing
        .capabilities
        .retain(|cap| cap != CTRL_CAP_START_INDEX);
    assert!(
        !missing
            .validate_peer()
            .unwrap_err()
            .is_incompatible_protocol()
    );
}

/// The Pin swap vocabulary was removed without a version bump: a peer that
/// still advertises the retired capabilities is compatible, and the
/// capabilities are ignored rather than refused.
#[test]
fn a_peer_advertising_the_retired_pin_swap_capabilities_is_compatible() {
    let mut hello = CtrlHello::current();
    hello.capabilities.push("pin-swap".to_string());
    hello.capabilities.push("pinned-surface".to_string());
    hello.validate_peer().unwrap();
    assert_eq!(hello.protocol_version, CTRL_PROTOCOL_VERSION);
}

#[test]
fn hello_rejects_missing_capability() {
    let mut hello = CtrlHello::current();
    hello.capabilities.retain(|cap| cap != CTRL_CAP_START_INDEX);
    assert!(hello.validate_peer().is_err());
}

// queue-content-shuffle task 2.2: the queue-shuffle capability is additive,
// so the current hello advertises it and a peer without it reads false.
#[test]
fn peer_without_queue_shuffle_capability_reads_false() {
    assert!(CtrlHello::current().supports(CTRL_CAP_QUEUE_SHUFFLE));

    let mut peer = CtrlHello::current();
    peer.capabilities
        .retain(|cap| cap != CTRL_CAP_QUEUE_SHUFFLE);
    assert!(!peer.supports(CTRL_CAP_QUEUE_SHUFFLE));
    peer.validate_peer().unwrap();
}

// gui-native-drag-and-drop task 2.1: the slot-run move is additive — the
// current hello advertises `queue-move-slots`, a peer without it reads false
// but still validates, and the protocol version stays 10 (design D15).
#[test]
fn peer_without_queue_move_slots_capability_reads_false() {
    assert_eq!(CTRL_PROTOCOL_VERSION, 10);
    assert!(CtrlHello::current().supports(CTRL_CAP_QUEUE_MOVE_SLOTS));

    let mut peer = CtrlHello::current();
    peer.capabilities
        .retain(|cap| cap != CTRL_CAP_QUEUE_MOVE_SLOTS);
    assert!(!peer.supports(CTRL_CAP_QUEUE_MOVE_SLOTS));
    peer.validate_peer().unwrap();
}

// queue-handoff-and-take task 2.1: the start-position capability is additive,
// so the current hello advertises it and a peer without it reads false — the
// Client must not send `start_position_secs` to that peer (design D4).
#[test]
fn peer_without_queue_replace_start_position_capability_reads_false() {
    assert!(CtrlHello::current().supports(CTRL_CAP_QUEUE_REPLACE_START_POSITION));

    let mut peer = CtrlHello::current();
    peer.capabilities
        .retain(|cap| cap != CTRL_CAP_QUEUE_REPLACE_START_POSITION);
    assert!(!peer.supports(CTRL_CAP_QUEUE_REPLACE_START_POSITION));
    peer.validate_peer().unwrap();
}

// gui-hero-design-polish task 1.3: the person-image capability is additive, so
// the current hello advertises it and a peer without it reads false but still
// validates (design D3).
#[test]
fn peer_without_emby_person_images_capability_reads_false() {
    assert!(CtrlHello::current().supports(CTRL_CAP_EMBY_PERSON_IMAGES));

    let mut peer = CtrlHello::current();
    peer.capabilities
        .retain(|cap| cap != CTRL_CAP_EMBY_PERSON_IMAGES);
    assert!(!peer.supports(CTRL_CAP_EMBY_PERSON_IMAGES));
    peer.validate_peer().unwrap();
}

// switch-output-without-hand-off task 1.1: the output-switch capability is
// additive, so a hello that lists it reads true and one that does not reads
// false — the Client must not send `SwitchPlaybackOutput` to that peer
// (design D4).
#[test]
fn supports_output_switch_follows_the_capability() {
    let mut advertised = CtrlHello::current();
    advertised
        .capabilities
        .push(CTRL_CAP_OUTPUT_SWITCH.to_string());
    assert!(advertised.supports(CTRL_CAP_OUTPUT_SWITCH));

    let mut absent = CtrlHello::current();
    absent
        .capabilities
        .retain(|cap| cap != CTRL_CAP_OUTPUT_SWITCH);
    assert!(!absent.supports(CTRL_CAP_OUTPUT_SWITCH));
}

#[test]
fn current_hello_has_no_service_credential_field() {
    let json = serde_json::to_string(&CtrlHello::current()).unwrap();
    assert!(!json.contains("auth_token"));
    assert!(!json.contains("token-123"));
}

#[test]
fn service_setup_reconciliation_wire_has_only_kind_and_revision() {
    let json = serde_json::to_string(&CtrlCmd::ApplyServiceSetup {
        kind: mbv_queue::ServiceKind::Emby,
        revision: 42,
    })
    .unwrap();
    assert_eq!(
        json,
        r#"{"ApplyServiceSetup":{"kind":"Emby","revision":42}}"#
    );
    assert!(!json.contains("setup"));
    assert!(!json.contains("token"));
    assert!(!json.contains("credential"));
}

#[test]
fn service_setup_reconciliation_responses_round_trip() {
    let applied = CtrlEvent::ServiceSetupApplied {
        kind: mbv_queue::ServiceKind::Emby,
        revision: 7,
    };
    let rejected = CtrlEvent::ServiceSetupRejected {
        kind: mbv_queue::ServiceKind::Emby,
        revision: 7,
        reason: ServiceSetupRejection::RevisionMismatch,
    };
    assert!(matches!(
        serde_json::from_str::<CtrlEvent>(&serde_json::to_string(&applied).unwrap()).unwrap(),
        CtrlEvent::ServiceSetupApplied { .. }
    ));
    assert!(matches!(
        serde_json::from_str::<CtrlEvent>(&serde_json::to_string(&rejected).unwrap()).unwrap(),
        CtrlEvent::ServiceSetupRejected {
            reason: ServiceSetupRejection::RevisionMismatch,
            ..
        }
    ));
}

#[test]
fn capable_client_hello_uses_control_credential_field() {
    let hello = CtrlHello::current_control_client("control-123".into());
    assert!(hello.supports(CTRL_CAP_CONTROL_AUTH));
    assert_eq!(hello.control_token.as_deref(), Some("control-123"));
}

// tray-pin-swap 1.1: older Clients never send `swap_token`; the field must
// stay optional so they remain admissible.
#[test]
fn hello_without_swap_token_parses_to_none() {
    let mut json = serde_json::to_value(CtrlHello::current()).unwrap();
    json.as_object_mut()
        .unwrap()
        .remove("swap_token")
        .expect("current hello serializes swap_token");
    let hello: CtrlHello = serde_json::from_value(json).unwrap();
    assert_eq!(hello.swap_token, None);
}

// add-gui-pin-window D12 (row 12.2): the GUI advertises `pinned-window` through
// the builder; the TUI's `current()` Hello never does.
#[test]
fn pinned_window_builder_advertises_capability_only_when_asked() {
    let hello = CtrlHello::current_control_client("control-123".into()).with_pinned_window();
    assert!(hello.supports(CTRL_CAP_PINNED_WINDOW));
    assert!(!CtrlHello::current().supports(CTRL_CAP_PINNED_WINDOW));
}

#[test]
fn owner_action_hello_advertises_owner_action_capability() {
    let hello = CtrlHello::current_owner_action("control-123".into());
    assert!(hello.supports(CTRL_CAP_OWNER_ACTION));
    assert!(!hello.supports(CTRL_CAP_SERVICE_SETUP_ADMIN));
}

#[test]
fn audio_only_capability_is_optional_and_unknown_capabilities_are_accepted() {
    let mut hello = CtrlHello::current();
    assert!(!hello.supports(CTRL_CAP_AUDIO_ONLY));
    hello.capabilities.push(CTRL_CAP_AUDIO_ONLY.to_string());
    hello.capabilities.push("future-capability".to_string());
    hello.validate_peer().unwrap();
    assert!(hello.supports(CTRL_CAP_AUDIO_ONLY));
    assert!(hello.compatibility().unwrap().supports(CTRL_CAP_AUDIO_ONLY));
}

#[test]
fn invalid_control_credential_is_rejected_without_emby_validation() {
    let hello = CtrlHello::current_control_client("not-the-control-secret".into());
    assert!(hello.validate_control_credential("control-secret").is_err());
}

// Guards for task 4.2: capability advertisement is static protocol support —
// it says a peer can decode the wire shapes, not that a daemon owner is
// eligible to bind or play an Audiobookshelf item (see daemon_admits in
// daemon_control_queue.rs, tested separately in daemon_tests_abs_queue.rs).

#[test]
fn hello_current_advertises_abs_capabilities() {
    let hello = CtrlHello::current();
    assert!(
        hello.supports(CTRL_CAP_ABS_QUEUE),
        "hello must advertise abs-queue"
    );
    assert!(
        hello.supports(CTRL_CAP_ABS_PROGRESS),
        "hello must advertise abs-progress"
    );
    assert!(hello.supports(CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE));
    assert!(hello.capabilities.iter().any(|c| c == CTRL_CAP_ABS_QUEUE));
    assert!(
        hello
            .capabilities
            .iter()
            .any(|c| c == CTRL_CAP_ABS_PROGRESS)
    );
}

// The per-item-kind queue transports are additive and static, so every
// capability `current()` advertises is a capability no peer has to opt into:
// twitch-url-playback task 4.1, add-subsonic-service design D10, and
// add-filesystem-service design D8. A peer that lacks one never receives that
// kind's slot, so each must be in the hello every binary sends.
#[rstest::rstest]
#[case::twitch(CTRL_CAP_TWITCH_QUEUE, "twitch-queue")]
#[case::subsonic(CTRL_CAP_SUBSONIC_QUEUE, "subsonic-queue")]
#[case::filesystem(CTRL_CAP_FILESYSTEM_QUEUE, "filesystem-queue")]
fn hello_current_advertises_each_queue_transport_capability(
    #[case] capability: &str,
    #[case] wire_name: &str,
) {
    assert_eq!(capability, wire_name);
    let hello = CtrlHello::current();
    assert!(hello.supports(capability));
    assert!(
        hello.capabilities.iter().any(|held| held == capability),
        "{capability} is advertised once"
    );
}

#[test]
fn ctrl_compatibility_current_supports_abs_capabilities() {
    let compat = CtrlCompatibility::current();
    assert!(compat.admits_service(mbv_queue::ServiceKind::Audiobookshelf));
    assert!(compat.supports(CTRL_CAP_ABS_PROGRESS));
}

/// A compatibility whose negotiated capability list is exactly `capabilities`.
fn compatibility_with(capabilities: &[&str]) -> CtrlCompatibility {
    let mut compatibility = CtrlCompatibility::default();
    for capability in capabilities {
        compatibility.set(capability, true);
    }
    compatibility
}

/// Contract: `CONTEXT.md` (*Owner admission / Service eligibility*) makes the
/// negotiated ctrl transport for an item kind part of admission. #1114: one
/// per-kind table answers for every Service, so the three Services cannot take
/// one shape each. A kind whose items every version decodes names nothing.
#[rstest::rstest]
#[case::emby(mbv_queue::ServiceKind::Emby, &[][..], true)]
#[case::audiobookshelf(
    mbv_queue::ServiceKind::Audiobookshelf,
    &[CTRL_CAP_ABS_QUEUE, CTRL_CAP_ABS_BOOK_QUEUE][..],
    false
)]
#[case::subsonic(mbv_queue::ServiceKind::Subsonic, &[CTRL_CAP_SUBSONIC_QUEUE][..], false)]
#[case::filesystem(
    mbv_queue::ServiceKind::Filesystem,
    &[CTRL_CAP_FILESYSTEM_QUEUE][..],
    false
)]
fn a_service_kind_names_the_capabilities_its_items_require(
    #[case] kind: mbv_queue::ServiceKind,
    #[case] required: &[&str],
    #[case] admitted_without_capabilities: bool,
) {
    assert_eq!(service_queue_capabilities(kind), required);
    assert_eq!(
        compatibility_with(&[]).admits_service(kind),
        admitted_without_capabilities
    );
    assert!(compatibility_with(required).admits_service(kind));
}

// Guards for task 3.3: prove that the Audiobookshelf ctrl wire types contain
// exactly their expected fields — no api key, authorization header, resolved
// URL, or playback sessionId can be added without breaking these tests.

#[test]
fn audiobookshelf_progress_event_wire_fields_exact() {
    let event = AudiobookshelfProgressEvent {
        library_item_id: "li_abc".to_string(),
        episode_id: "ep_123".to_string(),
        position_ticks: 5_000_000,
        is_finished: false,
        setup_generation: 1,
    };
    let json = serde_json::to_value(&event).unwrap();
    let obj = json.as_object().unwrap();
    let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "episode_id",
            "is_finished",
            "library_item_id",
            "position_ticks",
            "setup_generation"
        ],
        "AudiobookshelfProgressEvent must contain exactly these wire fields — \
         adding any credential, session id, or resolved url will break this guard"
    );
}

#[test]
fn audiobookshelf_queue_item_wire_fields_exact() {
    use mbv_queue::AudiobookshelfQueueItem;
    let item = AudiobookshelfQueueItem {
        library_item_id: "li_abc".to_string(),
        episode_id: "ep_123".to_string(),
        title: "Episode 1".to_string(),
        show_title: Some("My Podcast".to_string()),
        author: Some("Author".to_string()),
        description: None,
        duration_ticks: Some(600_000_000),
        position_ticks: 0,
        played: false,
        pub_date_secs: None,
        is_finished: false,
        cover_path: None,
    };
    let json = serde_json::to_value(&item).unwrap();
    let obj = json.as_object().unwrap();
    let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "author",
            "cover_path",
            "description",
            "duration_ticks",
            "episodeId",
            "is_finished",
            "libraryItemId",
            "played",
            "position_ticks",
            "pub_date_secs",
            "show_title",
            "title"
        ],
        "AudiobookshelfQueueItem must contain exactly these wire fields — \
         adding any credential, session id, or resolved url will break this guard"
    );
}

// add-filesystem-service task 6.1: `filesystem-share` is additive and only the
// per-user Owner advertises it, on its Unix socket, so `current()` never does.
// A Client that reads it off the peer asks that Owner to share a Filesystem
// track (design D8); one that does not finds nothing to ask.
#[test]
fn supports_filesystem_share_follows_the_capability() {
    assert_eq!(CTRL_CAP_FILESYSTEM_SHARE, "filesystem-share");

    let advertised = CtrlHello::current().with_filesystem_share();
    assert!(advertised.supports(CTRL_CAP_FILESYSTEM_SHARE));
    advertised.validate_peer().unwrap();

    assert!(!CtrlHello::current().supports(CTRL_CAP_FILESYSTEM_SHARE));
}

// add-snapcast-service task 4.1: the snapclient-host capability is additive,
// so a hello that lists it reads true and one that does not reads false —
// the Client must not send `ApplySnapclientSetup` to that peer. Only the
// Stay-alive owner advertises it, through `with_snapclient_host`.
#[test]
fn supports_snapclient_host_follows_the_capability() {
    let advertised = CtrlHello::current().with_snapclient_host();
    assert!(advertised.supports(CTRL_CAP_SNAPCLIENT_HOST));

    let absent = CtrlHello::current();
    assert!(!absent.supports(CTRL_CAP_SNAPCLIENT_HOST));
    absent.validate_peer().unwrap();
}

// mbvd-queue-credentials task 2.3: the Queue credential capability is
// additive, so a hello that lists it reads true and one that does not reads
// false. Only packaged `mbvd` advertises it, so `current()` never does
// (design D1).
#[test]
fn supports_queue_credentials_follows_the_capability() {
    let mut advertised = CtrlHello::current();
    advertised
        .capabilities
        .push(CTRL_CAP_QUEUE_CREDENTIALS.to_string());
    assert!(advertised.supports(CTRL_CAP_QUEUE_CREDENTIALS));

    let absent = CtrlHello::current();
    assert!(!absent.supports(CTRL_CAP_QUEUE_CREDENTIALS));
    absent.validate_peer().unwrap();
}

// add-gui-inline-video task 3.2: the window video route capability is additive
// within protocol version 10 (design D6). Only the local Owner's
// `DaemonHelloCaps` and the GUI Client's hello advertise it — task 5.1 adds the
// Owner's site in `mbv-daemon` — so the default hello never carries it, and a
// Client reads a peer without it as unable to host the route.
#[test]
fn window_video_route_capability_is_advertised_only_on_request() {
    assert_eq!(CTRL_PROTOCOL_VERSION, 10);
    assert_eq!(CTRL_CAP_WINDOW_VIDEO_ROUTE, "window-video-route");
    assert!(!CtrlHello::current().supports(CTRL_CAP_WINDOW_VIDEO_ROUTE));

    let mut advertising = CtrlHello::current();
    advertising
        .capabilities
        .push(CTRL_CAP_WINDOW_VIDEO_ROUTE.to_string());
    advertising.validate_peer().unwrap();
    assert!(advertising.supports(CTRL_CAP_WINDOW_VIDEO_ROUTE));
    assert!(
        advertising
            .compatibility()
            .unwrap()
            .supports(CTRL_CAP_WINDOW_VIDEO_ROUTE)
    );
}

// toggle-video-in-window task 1.1: the window video handoff capability is
// additive within protocol version 10 (design D1). Only the local Owner
// advertises it, so the default hello never carries it and a Client reads a
// peer without it as one that keeps the route offer passive — the toggle then
// takes effect on the next run instead of handing an active one over.
#[test]
fn window_video_handoff_capability_is_advertised_only_on_request() {
    assert_eq!(CTRL_PROTOCOL_VERSION, 10);
    assert_eq!(CTRL_CAP_WINDOW_VIDEO_HANDOFF, "window-video-handoff");
    assert!(!CtrlHello::current().supports(CTRL_CAP_WINDOW_VIDEO_HANDOFF));

    let mut advertising = CtrlHello::current();
    advertising
        .capabilities
        .push(CTRL_CAP_WINDOW_VIDEO_HANDOFF.to_string());
    advertising.validate_peer().unwrap();
    assert!(advertising.supports(CTRL_CAP_WINDOW_VIDEO_HANDOFF));
    assert!(
        advertising
            .compatibility()
            .unwrap()
            .supports(CTRL_CAP_WINDOW_VIDEO_HANDOFF)
    );
}

// add-gui-inline-video task 10.1: the single-GUI-window capability is additive
// within protocol version 10 (design D16). Only the local Owner's hello and a
// GUI Client's hello advertise it, so the default hello never carries it and a
// launch reads a peer without it as one that opens a window as before.
#[test]
fn single_gui_window_capability_is_advertised_only_on_request() {
    assert_eq!(CTRL_PROTOCOL_VERSION, 10);
    assert_eq!(CTRL_CAP_SINGLE_GUI_WINDOW, "single-gui-window");
    assert!(!CtrlHello::current().supports(CTRL_CAP_SINGLE_GUI_WINDOW));

    let mut advertising = CtrlHello::current();
    advertising
        .capabilities
        .push(CTRL_CAP_SINGLE_GUI_WINDOW.to_string());
    advertising.validate_peer().unwrap();
    assert!(advertising.supports(CTRL_CAP_SINGLE_GUI_WINDOW));
    assert!(
        advertising
            .compatibility()
            .unwrap()
            .supports(CTRL_CAP_SINGLE_GUI_WINDOW)
    );
}

// output-priority task 5.1: the output-devices capability is additive within
// protocol version 10 (design D6). Only the local Owner and the GUI Client on
// its link to that Owner advertise it, so the default hello never carries it;
// a peer that advertises it through the builder is seen as supporting it.
#[test]
fn output_devices_capability_is_advertised_only_on_request() {
    assert_eq!(CTRL_PROTOCOL_VERSION, 10);
    assert_eq!(CTRL_CAP_OUTPUT_DEVICES, "output-devices");
    assert!(!CtrlHello::current().supports(CTRL_CAP_OUTPUT_DEVICES));

    let advertising = CtrlHello::current().with_output_devices();
    advertising.validate_peer().unwrap();
    assert!(advertising.supports(CTRL_CAP_OUTPUT_DEVICES));
    assert!(
        advertising
            .compatibility()
            .unwrap()
            .supports(CTRL_CAP_OUTPUT_DEVICES)
    );
}

// add-gui-inline-video task 10.1: the activation token is an additive hello
// field (recipe step 1), so it round-trips and a peer that predates the field
// decodes `None`.
#[test]
fn hello_activation_token_round_trips_and_missing_field_decodes_none() {
    let mut hello = CtrlHello::current();
    hello.activation_token = Some("conformance-activation-token".to_string());
    let wire = serde_json::to_string(&hello).unwrap();
    let decoded: CtrlHello = serde_json::from_str(&wire).unwrap();
    assert_eq!(
        decoded.activation_token.as_deref(),
        Some("conformance-activation-token")
    );

    let stale: CtrlHello =
        serde_json::from_str(r#"{"protocol_version":10,"app_version":"0.0.0","capabilities":[]}"#)
            .unwrap();
    assert_eq!(stale.activation_token, None);
}
