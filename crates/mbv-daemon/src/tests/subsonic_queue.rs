// The `subsonic-queue` transport gates (add-subsonic-service task 6.4, spec
// `ctrl-protocol` *Subsonic item transport is additively negotiated*): which
// peers receive a Subsonic slot, which peers may submit one, and the daemon
// Hello a Client reads the capability off.

use super::*;

/// One unified-queue projection of `queue` for a peer with `queue_transport`.
fn projection(
    queue: &PlaybackQueue,
    queue_transport: QueueTransport,
) -> mbv_ctrl::UnifiedQueueStateData {
    let status = PlayerStatus::default();
    let CtrlEvent::UnifiedQueueState(data) = unified_queue_state_for_peer(
        None,
        &status,
        queue,
        &QueueSource::Unknown,
        mbv_queue::QueueLineage::default(),
        None,
        None,
        None,
        None,
        queue_transport,
    ) else {
        panic!("expected UnifiedQueueState");
    };
    data
}

/// A queue of a Subsonic, an Emby, and a Feed slot, started at the Emby one.
fn mixed_queue() -> PlaybackQueue {
    PlaybackQueue::from_queue_items(
        vec![
            subsonic_qi("track-1"),
            emby_qi("movie1", "Video", "Movie"),
            video_feed_qi("feed-1"),
        ],
        Some(1),
        revision_mint(),
    )
}

/// Contract: spec *Subsonic item transport is additively negotiated*,
/// "Capable peers exchange a Subsonic slot" — a peer that advertised
/// `subsonic-queue` receives the Subsonic slot in queue state.
#[test]
fn a_subsonic_slot_reaches_a_peer_that_negotiated_the_capability() {
    let queue = mixed_queue();
    let data = projection(
        &queue,
        QueueTransport {
            subsonic: SubsonicQueueTransport::Supported,
            ..Default::default()
        },
    );

    assert_eq!(data.slots.len(), queue.len(), "no slot is dropped");
    assert!(
        data.slots
            .iter()
            .any(|slot| matches!(&slot.item, QueueItem::Subsonic(_))),
        "a capable peer receives the Subsonic slot"
    );
}

/// Contract: spec *Subsonic item transport is additively negotiated*, "Older
/// peer receives queue state" — the Subsonic slot is omitted for a peer
/// without the capability and every other slot arrives unchanged.
#[test]
fn a_subsonic_slot_is_omitted_for_a_peer_without_the_capability() {
    let queue = mixed_queue();
    let data = projection(&queue, QueueTransport::default());

    let expected: Vec<u64> = queue
        .slots()
        .iter()
        .filter(|slot| !matches!(&slot.item, QueueItem::Subsonic(_)))
        .map(|slot| mbv_ctrl::slot_id_to_u64(slot.slot_id))
        .collect();
    assert_eq!(
        data.slots
            .iter()
            .map(|slot| slot.slot_id)
            .collect::<Vec<_>>(),
        expected,
        "an incapable peer loses only the Subsonic slot"
    );
}

/// Contract: the gate reads the peer's capability, not the item kind — a
/// capable peer's Subsonic item passes, an incapable peer's is refused with a
/// reason (spec *Subsonic item transport is additively negotiated*, "Peer
/// without the capability submits a Subsonic item": never dropped silently).
#[rstest]
#[case::capable(true, None)]
#[case::incapable(false, Some("peer did not negotiate Subsonic queue transport"))]
fn the_subsonic_transport_gate_follows_the_peer_capability(
    #[case] advertised: bool,
    #[case] expected: Option<&str>,
) {
    let items = vec![subsonic_qi("track-1"), emby_qi("movie1", "Video", "Movie")];

    let rejection = crate::control_queue::subsonic_queue_transport_rejection(
        &items,
        QueueTransport {
            subsonic: SubsonicQueueTransport::of(advertised),
            ..Default::default()
        },
    );

    assert_eq!(rejection.as_deref(), expected);
}

/// Contract: spec *Subsonic item transport is additively negotiated*, "Peer
/// without the capability submits a Subsonic item" — the Owner rejects the
/// operation with a reason and the queue does not change.
#[test]
fn an_incapable_peer_submitting_a_subsonic_item_is_transport_rejected() {
    let player = cold_player();
    let client = Arc::new(Mutex::new(mbv_emby::EmbyClient::new(Config::default())));
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (old_id, old_rx) =
        super::abs_queue::connect_old_unified_peer(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let (dummy_merged_tx, _dummy_rx) = mpsc::channel::<DaemonEvent>();

    let mut owner = DaemonPlayerOwner {
        core: PlayerOwnerState::new(empty_queue(), QueueSource::Unknown),
        ..Default::default()
    };
    handle_ctrl_for_role(
        CtrlCmd::UnifiedAdoptQueue {
            items: vec![subsonic_qi("track-1")],
            cursor: 0,
            source: QueueSource::Remote,
        },
        CtrlContext {
            reply_tx: &reply_tx,
            client_id: old_id,
            client: &client,
            player: &player,
            audio_only: false,
            owner: &mut owner,
            shared_queue: &shared_queue_state(),
            ctrl_clients: &registry,
            audiobookshelf: None,
            snapclient: None,
            merged_tx: &dummy_merged_tx,
            owner_settings: crate::owner_settings::fixed_reader(false),
            role: crate::DaemonRole::Packaged,
            op: std::cell::Cell::new(None),
        },
    );

    assert!(
        owner.core.queue.is_empty(),
        "queue must not be mutated by transport-rejected submission"
    );

    match recv_event(&reply_rx) {
        CtrlEvent::CommandRejected(reason) => assert!(
            reason.contains("did not negotiate Subsonic queue transport"),
            "rejection must name the missing capability, got: {reason}"
        ),
        _ => panic!("expected CommandRejected"),
    }

    assert!(
        old_rx.try_recv().is_err(),
        "old peer must not receive a broadcast when transport rejection fires"
    );
}
