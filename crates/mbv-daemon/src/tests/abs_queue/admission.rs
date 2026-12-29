use super::*;

#[test]
fn abs_queue_projection_includes_abs_slots_for_capable_peer_only() {
    let abs = abs_qi("li_1", "ep_1");
    let emby = emby_qi("movie1", "Video", "Movie");
    let twitch = twitch_qi("somechannel");
    let queue = PlaybackQueue::from_queue_items(
        vec![abs, emby, twitch],
        Some(0),
        crate::tests::revision_mint(),
    );
    let status = mbv_ctrl::player::PlayerStatus::default();
    let source = mbv_queue::QueueSource::Unknown;

    let CtrlEvent::UnifiedQueueState(capable_data) = super::unified_queue_state_for_peer(
        None,
        &status,
        &queue,
        &source,
        mbv_queue::QueueLineage::default(),
        None,
        None,
        None,
        None,
        QueueTransport {
            abs_episode: true,
            abs_book: false,
            twitch: true,
            subsonic: SubsonicQueueTransport::Supported,
            filesystem: FilesystemQueueTransport::Supported,
        },
    ) else {
        panic!("expected UnifiedQueueState");
    };
    // twitch-url-playback task 4.2: a peer with the ABS transports but
    // without `twitch-queue` keeps the ABS slots and loses the Twitch slot.
    let CtrlEvent::UnifiedQueueState(no_twitch_data) = super::unified_queue_state_for_peer(
        None,
        &status,
        &queue,
        &source,
        mbv_queue::QueueLineage::default(),
        None,
        None,
        None,
        None,
        QueueTransport {
            abs_episode: true,
            abs_book: false,
            twitch: false,
            subsonic: SubsonicQueueTransport::Supported,
            filesystem: FilesystemQueueTransport::Supported,
        },
    ) else {
        panic!("expected UnifiedQueueState");
    };
    let CtrlEvent::UnifiedQueueState(old_data) = super::unified_queue_state_for_peer(
        None,
        &status,
        &queue,
        &source,
        mbv_queue::QueueLineage::default(),
        None,
        None,
        None,
        None,
        QueueTransport::default(),
    ) else {
        panic!("expected UnifiedQueueState");
    };

    assert_eq!(
        capable_data.slots.len(),
        3,
        "capable peer sees ABS+Emby+Twitch"
    );
    assert_eq!(
        no_twitch_data.slots.len(),
        2,
        "peer without twitch-queue sees ABS+Emby only"
    );
    assert!(
        no_twitch_data
            .slots
            .iter()
            .all(|slot| !matches!(&slot.item, QueueItem::Twitch(_))),
        "no Twitch slot may reach a peer without twitch-queue"
    );
    assert_eq!(old_data.slots.len(), 1, "old peer sees Emby only");
    assert!(
        old_data.slots[0].item.is_emby(),
        "old peer's sole slot must be Emby"
    );
}

// When the active slot is ABS, old peers must receive no active_slot (not a
// dangling ID pointing at a missing slot).
#[test]
fn abs_queue_projection_clears_active_slot_for_old_peer_when_abs_is_active() {
    let abs = abs_qi("li_1", "ep_1");
    let emby = emby_qi("movie1", "Video", "Movie");
    // active index 0 = ABS
    let queue =
        PlaybackQueue::from_queue_items(vec![abs, emby], Some(0), crate::tests::revision_mint());
    let status = mbv_ctrl::player::PlayerStatus::default();
    let source = mbv_queue::QueueSource::Unknown;

    let CtrlEvent::UnifiedQueueState(old_data) = super::unified_queue_state_for_peer(
        None,
        &status,
        &queue,
        &source,
        mbv_queue::QueueLineage::default(),
        None,
        None,
        None,
        None,
        QueueTransport::default(),
    ) else {
        panic!("expected UnifiedQueueState");
    };

    assert_eq!(old_data.slots.len(), 1);
    assert_eq!(
        old_data.active_slot, None,
        "active_slot must be cleared for old peer when ABS slot is active"
    );
}

// Broadcast fan-out: capable and old peers both connected; after a queue
// mutation the broadcast sends each peer its correctly projected snapshot.
// The cold PlaySlot half of this test also pins the cold-start projection
// contract (queue-owner-process #857): the broadcast must resolve the
// requested slot as active even though the jump targeted a slot the queue's
// own active marker did not name. The cold-start submission contract itself
// (status seeding, no lingering in-flight transition) is owned by
// tests/queue_ops/queue_play_slot.rs.
#[test]
fn broadcast_projects_abs_slots_per_connection_capability() {
    let player = cold_player();
    // The mixed queue cold-submits through the player's ABS admission gate,
    // so the cold player carries a locally constructed owner context; it
    // opens no connection at construction.
    player.update_audiobookshelf_context(Some(
        mbv_player::AudiobookshelfPlayerContext::new(
            mbv_core::service_runtime::SetupGeneration::default(),
            mbv_config::AudiobookshelfSetup {
                server_url: "http://abs.test".into(),
                revision: 1,
            },
            "test-key".into(),
            "test-device".into(),
        )
        .expect("locally constructed context resolves"),
    ));
    let client = Arc::new(Mutex::new(mbv_emby::EmbyClient::new(Config::default())));
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (capable_id, capable_rx) = connect_client(&mut registry.lock().unwrap());
    let (_old_id, old_rx) = connect_old_unified_peer(&mut registry.lock().unwrap());
    let (reply_tx, _reply_rx) = mpsc::channel();
    let (dummy_merged_tx, _dummy_rx) = mpsc::channel::<DaemonEvent>();

    // Build a mixed queue directly (bypasses daemon_admits so ABS stays in).
    // The active marker names the ABS slot, not the jump target, so the
    // broadcast can only carry the requested slot if the cold-start path
    // moved the marker to it.
    let queue = PlaybackQueue::from_queue_items(
        vec![
            abs_qi("li_1", "ep_1"),
            emby_qi("movie1", "Video", "Movie"),
            // twitch-url-playback task 4.2: the broadcast gate also filters
            // Twitch slots per peer capability.
            twitch_qi("somechannel"),
        ],
        Some(0),
        crate::tests::revision_mint(),
    );
    let source = QueueSource::Unknown;

    // Trigger broadcast via UnifiedQueuePlaySlot on the Emby slot (index 1).
    let emby_slot_id = mbv_ctrl::slot_id_to_u64(queue.slots()[1].slot_id);

    let mut owner = DaemonPlayerOwner {
        core: PlayerOwnerState::new(queue, source),
        ..Default::default()
    };
    handle_ctrl_for_role(
        CtrlCmd::UnifiedQueuePlaySlot {
            queue: None,
            slot_id: emby_slot_id,
            op: None,
        },
        CtrlContext {
            reply_tx: &reply_tx,
            client_id: capable_id,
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
            role: crate::DaemonRole::Local,
            op: std::cell::Cell::new(None),
            filesystem_share: None,
        },
    );
    let _queue = owner.core.queue;

    let capable_data = recv_unified_queue(&capable_rx);
    let old_data = recv_unified_queue(&old_rx);

    assert_eq!(
        capable_data.slots.len(),
        3,
        "capable peer broadcast includes ABS+Emby+Twitch"
    );
    assert_eq!(
        old_data.slots.len(),
        1,
        "old peer broadcast includes Emby only"
    );
    assert!(old_data.slots[0].item.is_emby());
    assert!(
        old_data
            .slots
            .iter()
            .all(|slot| !matches!(&slot.item, QueueItem::Twitch(_))),
        "old peer broadcast must not include the Twitch slot"
    );

    // A cold owner has no live run to jump: the fallback submission
    // cold-starts playback at the requested slot, and the cold-start
    // bookkeeping moves the queue's active marker to it, so the broadcast
    // publishes the requested slot as the active slot even though the queue's
    // marker named the ABS slot before the jump.
    assert_eq!(
        capable_data.active_slot,
        Some(emby_slot_id),
        "cold PlaySlot publishes the requested slot as the active slot"
    );
}

// Inbound mutation from an old peer containing ABS items is transport-rejected
// before the canonical queue is touched.
#[test]
fn old_peer_submitting_abs_items_is_transport_rejected() {
    let player = cold_player();
    let client = Arc::new(Mutex::new(mbv_emby::EmbyClient::new(Config::default())));
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (old_id, old_rx) = connect_old_unified_peer(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let (dummy_merged_tx, _dummy_rx) = mpsc::channel::<DaemonEvent>();
    let queue = crate::tests::empty_queue();
    let source = QueueSource::Unknown;

    let mut owner = DaemonPlayerOwner {
        core: PlayerOwnerState::new(queue, source),
        ..Default::default()
    };
    handle_ctrl_for_role(
        CtrlCmd::UnifiedAdoptQueue {
            items: vec![abs_qi("li_1", "ep_1")],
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
    let queue = owner.core.queue;

    assert!(
        queue.is_empty(),
        "queue must not be mutated by transport-rejected submission"
    );

    match recv_event(&reply_rx) {
        CtrlEvent::CommandRejected(reason) => assert!(
            reason.contains("did not negotiate"),
            "rejection must name the missing capability, got: {reason}"
        ),
        _ => panic!("expected CommandRejected"),
    }

    // No broadcast goes out — the rejection short-circuits before broadcast_queue_state.
    assert!(
        old_rx.try_recv().is_err(),
        "old peer must not receive a broadcast when transport rejection fires"
    );
}

// twitch-url-playback task 4.2 (spec *Twitch item transport is additively
// negotiated*, "Peer without the capability submits a Twitch item"): an
// inbound mutation from a peer without `twitch-queue` carrying a Twitch item
// is transport-rejected before the canonical queue is touched — the item is
// refused with a reason, never dropped silently.
#[test]
fn old_peer_submitting_a_twitch_item_is_transport_rejected() {
    let player = cold_player();
    let client = Arc::new(Mutex::new(mbv_emby::EmbyClient::new(Config::default())));
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (old_id, old_rx) = connect_old_unified_peer(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let (dummy_merged_tx, _dummy_rx) = mpsc::channel::<DaemonEvent>();
    let queue = crate::tests::empty_queue();
    let source = QueueSource::Unknown;

    let mut owner = DaemonPlayerOwner {
        core: PlayerOwnerState::new(queue, source),
        ..Default::default()
    };
    handle_ctrl_for_role(
        CtrlCmd::UnifiedAdoptQueue {
            items: vec![twitch_qi("somechannel")],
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
    let queue = owner.core.queue;

    assert!(
        queue.is_empty(),
        "queue must not be mutated by transport-rejected submission"
    );

    match recv_event(&reply_rx) {
        CtrlEvent::CommandRejected(reason) => assert!(
            reason.contains("did not negotiate Twitch queue transport"),
            "rejection must name the missing Twitch capability, got: {reason}"
        ),
        _ => panic!("expected CommandRejected"),
    }

    // No broadcast goes out — the rejection short-circuits before broadcast_queue_state.
    assert!(
        old_rx.try_recv().is_err(),
        "old peer must not receive a broadcast when transport rejection fires"
    );
}

// Task 4.2: a capable peer's ABS item clears the transport gate but stays
// ineligible for daemon admission: the packaged owner holds no Audiobookshelf
// Queue credential. Proves the resulting canonical queue never contains the ABS
// item and never reaches player.set_initial_queue with it — i.e. no source
// preparation is ever attempted for it. The Emby item that travels with it is
// admitted from the Emby runtime, which no Queue credential gates (design D4 of
// `mbvd-emby-stored-setup`).
#[test]
fn capable_peer_abs_item_is_admission_ineligible_with_no_queue_credential() {
    let player = cold_player();
    let mut emby_client = mbv_emby::EmbyClient::new(Config::default());
    emby_client.token = "test-token".to_string();
    let client = Arc::new(Mutex::new(emby_client));
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (capable_id, _capable_rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, _reply_rx) = mpsc::channel();
    let (dummy_merged_tx, _dummy_rx) = mpsc::channel::<DaemonEvent>();
    let queue = crate::tests::empty_queue();
    let source = QueueSource::Unknown;

    let mut owner = DaemonPlayerOwner {
        core: PlayerOwnerState::new(queue, source),
        ..Default::default()
    };
    handle_ctrl_for_role(
        CtrlCmd::UnifiedAdoptQueue {
            items: vec![abs_qi("li_1", "ep_1"), emby_qi("movie1", "Video", "Movie")],
            cursor: 0,
            source: QueueSource::Remote,
        },
        CtrlContext {
            reply_tx: &reply_tx,
            client_id: capable_id,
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
    let queue = owner.core.queue;

    // Transport gate passed (peer is capable), but the canonical queue must
    // never hold the ABS item — admission is a separate, always-active gate.
    assert_eq!(
        queue.len(),
        1,
        "only the admissible Emby item should reach the canonical queue"
    );
    assert!(
        queue.slots()[0].item.is_emby(),
        "the surviving slot must be the Emby item, not Audiobookshelf"
    );
    assert!(
        queue.slots().iter().all(|s| !s.item.is_audiobookshelf()),
        "no Audiobookshelf slot may reach the canonical queue regardless of transport capability"
    );
}

// Inbound mutation from a capable peer passes the transport gate — any later
// filtering is from daemon_admits (not an abs-queue transport rejection).
#[test]
fn capable_peer_submitting_abs_items_passes_transport_gate() {
    let player = cold_player();
    let client = Arc::new(Mutex::new(mbv_emby::EmbyClient::new(Config::default())));
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (capable_id, _capable_rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let (dummy_merged_tx, _dummy_rx) = mpsc::channel::<DaemonEvent>();
    let queue = crate::tests::empty_queue();
    let source = QueueSource::Unknown;

    let mut owner = DaemonPlayerOwner {
        core: PlayerOwnerState::new(queue, source),
        ..Default::default()
    };
    handle_ctrl_for_role(
        CtrlCmd::UnifiedAdoptQueue {
            items: vec![abs_qi("li_1", "ep_1")],
            cursor: 0,
            source: QueueSource::Remote,
        },
        CtrlContext {
            reply_tx: &reply_tx,
            client_id: capable_id,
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
    let _queue = owner.core.queue;

    // Transport gate passed. If a CommandRejected arrives, it must not name
    // the abs-queue transport capability — that would mean the capable peer
    // was incorrectly blocked at the transport layer.
    if let Ok(CtrlOutbound::Event(json)) = reply_rx.try_recv()
        && let CtrlEvent::CommandRejected(reason) =
            serde_json::from_str::<CtrlEvent>(&json).unwrap()
    {
        assert!(
            !reason.contains("did not negotiate"),
            "capable peer must not receive transport rejection, got: {reason}"
        );
    }
}

// A capable peer admits ABS items into the canonical queue while the packaged
// owner holds an Audiobookshelf Queue credential. Mirrors the two-condition
// gate: a held credential AND the client negotiated abs-queue (transport gate
// already passed). The Emby item beside it comes from the Emby runtime the
// client carries, not from any credential (design D4 of
// `mbvd-emby-stored-setup`).
#[test]
fn capable_peer_abs_item_is_admitted_with_a_held_credential() {
    let player = cold_player();
    let mut emby_client = mbv_emby::EmbyClient::new(Config::default());
    emby_client.token = "test-token".to_string();
    let client = Arc::new(Mutex::new(emby_client));
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (capable_id, _capable_rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, _reply_rx) = mpsc::channel();
    let (dummy_merged_tx, _dummy_rx) = mpsc::channel::<DaemonEvent>();
    let queue = crate::tests::empty_queue();
    let source = QueueSource::Unknown;

    let mut owner = DaemonPlayerOwner {
        core: PlayerOwnerState::new(queue, source),
        ..Default::default()
    };
    // The held credential is the gate the installed runtime used to stand in for
    // (design D4 of `mbvd-queue-credentials`).
    owner
        .queue_credentials
        .install(abs_credential("https://abs.test", "test-key"));
    // The runtime stays installed so the adopted queue's Audiobookshelf
    // enrichment path has its context; the default setup's empty server URL
    // keeps the spawned refresh hermetic (no client, no request).
    let abs_runtime = AudiobookshelfOwnerContext {
        setup: mbv_config::AudiobookshelfSetup::default(),
        api_key: "test-key".into(),
        device_id: "test-device".into(),
        generation: SetupGeneration::new(1),
    };
    handle_ctrl_for_role(
        CtrlCmd::UnifiedAdoptQueue {
            items: vec![abs_qi("li_1", "ep_1"), emby_qi("movie1", "Video", "Movie")],
            cursor: 0,
            source: QueueSource::Remote,
        },
        CtrlContext {
            reply_tx: &reply_tx,
            client_id: capable_id,
            client: &client,
            player: &player,
            audio_only: false,
            owner: &mut owner,
            shared_queue: &shared_queue_state(),
            ctrl_clients: &registry,
            audiobookshelf: Some(&abs_runtime),
            subsonic: None,
            snapclient: None,
            merged_tx: &dummy_merged_tx,
            owner_settings: crate::owner_settings::fixed_reader(false),
            role: crate::DaemonRole::Packaged,
            op: std::cell::Cell::new(None),
            filesystem_share: None,
        },
    );
    let queue = owner.core.queue;

    assert_eq!(
        queue.len(),
        2,
        "capable peer with installed runtime admits ABS and Emby"
    );
    assert!(
        queue
            .slots()
            .iter()
            .any(|slot| slot.item.is_audiobookshelf()),
        "the ABS item must reach the canonical queue"
    );
}
