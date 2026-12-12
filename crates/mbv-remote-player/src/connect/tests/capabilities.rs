//! The compatibility a Client negotiates from the Owner's Hello: what each
//! capability flag records, and which setup signal it gates.

use super::*;

/// Run a handshake against a fake Owner whose Hello `mutate` shapes on top of
/// [`CtrlHello::current`], and return the compatibility this Client
/// negotiated from it.
fn negotiated_compatibility(
    mutate: impl FnOnce(&mut CtrlHello) + Send + 'static,
) -> CtrlCompatibility {
    let (client, daemon) = UnixStream::pair().unwrap();
    let peer = std::thread::spawn(move || {
        let mut writer = daemon.try_clone().unwrap();
        let mut reader = BufReader::new(daemon);
        let mut hello = CtrlHello::current();
        mutate(&mut hello);
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::Hello(hello)).unwrap()
        )
        .unwrap();
        let mut client_hello = String::new();
        reader.read_line(&mut client_hello).unwrap();
        let state = CtrlEvent::UnifiedQueueState(UnifiedQueueStateData {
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
        });
        writeln!(writer, "{}", serde_json::to_string(&state).unwrap()).unwrap();
    });

    let (_reader, _state, compatibility, _) =
        perform_handshake(SocketStream::Unix(client), || Ok("unused".to_string())).unwrap();
    peer.join().unwrap();
    compatibility
}

#[test]
fn handshake_records_audio_only_capability_and_ignores_unknown_capability() {
    let compatibility = negotiated_compatibility(|hello| {
        hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_AUDIO_ONLY.to_string());
        hello.capabilities.push("future-capability".to_string());
    });

    assert!(compatibility.supports(mbv_ctrl::CTRL_CAP_AUDIO_ONLY));
    assert!(compatibility.supports(mbv_ctrl::CTRL_CAP_ANSWERED_QUEUE_OPS));
}

#[test]
fn handshake_without_audio_only_capability_defaults_to_video_capable() {
    let compatibility = negotiated_compatibility(|hello| {
        hello
            .capabilities
            .retain(|cap| cap != mbv_ctrl::CTRL_CAP_ANSWERED_QUEUE_OPS);
    });

    assert!(!compatibility.supports(mbv_ctrl::CTRL_CAP_AUDIO_ONLY));
    assert!(!compatibility.supports(mbv_ctrl::CTRL_CAP_ANSWERED_QUEUE_OPS));
}

/// switch-output-without-hand-off design D6: the Client's compatibility
/// records the Owner's `output-switch` capability, which is the gate the
/// continue-playback prompt reads. An Owner that predates the capability
/// leaves the flag clear, so the Client keeps today's prompt.
#[rstest]
#[case::advertised(true)]
#[case::absent(false)]
fn handshake_records_output_switch_capability(#[case] advertised: bool) {
    let compatibility = negotiated_compatibility(move |hello| {
        hello
            .capabilities
            .extend(advertised.then(|| mbv_ctrl::CTRL_CAP_OUTPUT_SWITCH.to_string()));
    });

    assert_eq!(
        compatibility.supports(mbv_ctrl::CTRL_CAP_OUTPUT_SWITCH),
        advertised
    );
}

/// add-subsonic-service task 8.2 (design D10): the Client's compatibility
/// records the Owner's `subsonic-queue` capability, which the Subsonic setup
/// signal gates on. An Owner that does not advertise it leaves the flag clear.
#[rstest]
#[case::advertised(true)]
#[case::absent(false)]
fn handshake_records_subsonic_queue_capability(#[case] advertised: bool) {
    let compatibility = negotiated_compatibility(move |hello| {
        hello
            .capabilities
            .retain(|cap| advertised || cap != mbv_ctrl::CTRL_CAP_SUBSONIC_QUEUE);
    });

    assert_eq!(
        compatibility.supports(mbv_ctrl::CTRL_CAP_SUBSONIC_QUEUE),
        advertised
    );
}

/// gui-native-drag-and-drop design D15: the Client's compatibility records
/// the Owner's `queue-move-slots` capability, which decides whether a group
/// move crosses as one `UnifiedQueueMoveSlots` or falls back to one
/// `MoveSlot` per single-slot move. An Owner that predates the capability
/// leaves the flag clear.
#[rstest]
#[case::advertised(true)]
#[case::absent(false)]
fn handshake_records_queue_move_slots_capability(#[case] advertised: bool) {
    let compatibility = negotiated_compatibility(move |hello| {
        hello
            .capabilities
            .retain(|cap| advertised || cap != mbv_ctrl::CTRL_CAP_QUEUE_MOVE_SLOTS);
    });

    assert_eq!(
        compatibility.supports(mbv_ctrl::CTRL_CAP_QUEUE_MOVE_SLOTS),
        advertised
    );
}

/// add-subsonic-service task 8.2 (spec `ctrl-protocol` *Subsonic owner-service
/// reconciliation is capability-gated*, design D10): the Subsonic setup signal
/// reaches only an Owner that advertised `subsonic-queue`. An Owner without it
/// never decodes the command, so the signal reports a restart requirement
/// instead of sending it. Emby names no capability, and Audiobookshelf's two
/// are ones every current peer advertises.
#[test]
fn the_subsonic_setup_signal_requires_the_subsonic_queue_capability() {
    let without = CtrlCompatibility::current();
    assert_eq!(
        missing_setup_capability(mbv_queue::ServiceKind::Subsonic, &without),
        Some("the running mbv cannot hold Subsonic items; restart it".to_owned())
    );

    let mut with = without.clone();
    with.set(mbv_ctrl::CTRL_CAP_SUBSONIC_QUEUE, true);
    assert_eq!(
        missing_setup_capability(mbv_queue::ServiceKind::Subsonic, &with),
        None
    );
    assert_eq!(
        missing_setup_capability(mbv_queue::ServiceKind::Emby, &without),
        None
    );
    assert_eq!(
        missing_setup_capability(mbv_queue::ServiceKind::Audiobookshelf, &without),
        None
    );
}
