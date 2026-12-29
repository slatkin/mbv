// The `filesystem-queue` transport gates (add-filesystem-service task 3.4,
// spec `ctrl-protocol` *Filesystem item transport is additively negotiated*):
// which peers receive a Filesystem slot, and which peers may submit one. What
// the Owner admits is a separate rule (task 4.1), so a peer holding the
// capability still reaches admission.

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

/// A queue of a Filesystem, an Emby, and a Feed slot, started at the Emby one.
fn mixed_queue() -> PlaybackQueue {
    PlaybackQueue::from_queue_items(
        vec![
            filesystem_qi("Album/track-1.flac"),
            emby_qi("movie1", "Video", "Movie"),
            video_feed_qi("feed-1"),
        ],
        Some(1),
        revision_mint(),
    )
}

/// Contract: spec *Filesystem item transport is additively negotiated*,
/// "Capable peers exchange a Filesystem slot" — a peer that advertised
/// `filesystem-queue` receives the Filesystem slot in queue state.
#[test]
fn a_filesystem_slot_reaches_a_peer_that_negotiated_the_capability() {
    let queue = mixed_queue();
    let data = projection(
        &queue,
        QueueTransport {
            filesystem: FilesystemQueueTransport::Supported,
            ..Default::default()
        },
    );

    assert_eq!(data.slots.len(), queue.len(), "no slot is dropped");
    assert!(
        data.slots
            .iter()
            .any(|slot| matches!(&slot.item, QueueItem::Filesystem(_))),
        "a capable peer receives the Filesystem slot"
    );
}

/// Contract: spec *Filesystem item transport is additively negotiated*, "Older
/// peer receives queue state" — the Filesystem slot is omitted for a peer
/// without the capability and every other slot arrives unchanged.
#[test]
fn a_filesystem_slot_is_omitted_for_a_peer_without_the_capability() {
    let queue = mixed_queue();
    let data = projection(&queue, QueueTransport::default());

    let expected: Vec<u64> = queue
        .slots()
        .iter()
        .filter(|slot| !matches!(&slot.item, QueueItem::Filesystem(_)))
        .map(|slot| mbv_ctrl::slot_id_to_u64(slot.slot_id))
        .collect();
    assert_eq!(
        data.slots
            .iter()
            .map(|slot| slot.slot_id)
            .collect::<Vec<_>>(),
        expected,
        "an incapable peer loses only the Filesystem slot"
    );
}

/// Contract: spec *Filesystem item transport is additively negotiated*, "Peer
/// without the capability submits a Filesystem item" — the Owner rejects the
/// operation with a reason and the queue does not change.
#[test]
fn an_incapable_peer_submitting_a_filesystem_item_is_transport_rejected() {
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
            items: vec![filesystem_qi("Album/track-1.flac")],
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
            subsonic: None,
            snapclient: None,
            merged_tx: &dummy_merged_tx,
            owner_settings: crate::owner_settings::fixed_reader(false),
            role: crate::DaemonRole::Packaged,
            op: std::cell::Cell::new(None),
            filesystem_share: None,
        },
    );

    assert!(
        owner.core.queue.is_empty(),
        "queue must not be mutated by transport-rejected submission"
    );

    match recv_event(&reply_rx) {
        CtrlEvent::CommandRejected(reason) => assert!(
            reason.contains("did not negotiate Filesystem queue transport"),
            "rejection must name the missing capability, got: {reason}"
        ),
        _ => panic!("expected CommandRejected"),
    }

    assert!(
        old_rx.try_recv().is_err(),
        "old peer must not receive a broadcast when transport rejection fires"
    );
}
