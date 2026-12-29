// Queue replacements and source updates publish lineage-consistent snapshots.

use super::*;

#[test]
fn unified_queue_replace_publishes_the_start_slot_as_active() {
    let player = cold_player();
    let _cmd_rx = player.spy_on_commands();
    let client = queue_op_client("test-token");
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, client_rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, _reply_rx) = mpsc::channel();
    let shared_queue = shared_queue_state();
    let mut owner = owner_with(vec![emby_qi("a", "Video", "Movie")], 0);

    run_queue_cmd_with_shared(
        CtrlCmd::UnifiedQueueReplace {
            queue: None,
            items: vec![],
            slots: vec![
                mbv_ctrl::UnifiedQueueSlot {
                    slot_id: 11,
                    item: emby_qi("a", "Video", "Movie"),
                },
                mbv_ctrl::UnifiedQueueSlot {
                    slot_id: 22,
                    item: emby_qi("b", "Video", "Movie"),
                },
            ],
            start_idx: Some(1),
            source: QueueSource::Album,
            start_position_secs: None,
            op: None,
            credentials: Vec::new(),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &shared_queue,
        &registry,
    );
    assert_eq!(owner.core.source, QueueSource::Album);

    // The publish the client receives must already name the new queue's start
    // slot: publishing before the submit handed a cold daemon's client a queue
    // with no active slot at all, and its now-playing projection then fell back
    // to a stale index — the queue's first row — until the next broadcast.
    match recv_event(&client_rx) {
        CtrlEvent::UnifiedQueueState(state) => {
            assert_eq!(state.active_slot, Some(22));
            assert_eq!(state.status.current_idx, 1);
        }
        _ => panic!("expected a queue-state publish"),
    }
}

#[test]
fn unified_queue_replace_clears_observed_active_slot() {
    let player = cold_player();
    let _cmd_rx = player.spy_on_commands();
    let client = queue_op_client("test-token");
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, _reply_rx) = mpsc::channel();
    let shared_queue = shared_queue_state();

    let mut owner = owner_with(
        vec![
            emby_qi("a", "Video", "Movie"),
            emby_qi("b", "Video", "Movie"),
        ],
        0,
    );
    // A genuine playback observation advances the observed active slot on the
    // owner and is mirrored into the shared snapshot (daemon_run precedent).
    let old_slot = owner.core.queue.slots()[1].slot_id;
    assert_eq!(
        owner.core.observe_track_change(old_slot),
        Some((1, old_slot))
    );
    shared_queue.publish_observed(&owner.core);
    assert_eq!(owner.core.observed_active_slot(), Some(old_slot));

    run_queue_cmd_with_shared(
        CtrlCmd::UnifiedQueueReplace {
            queue: None,
            items: vec![],
            slots: vec![mbv_ctrl::UnifiedQueueSlot {
                slot_id: 77,
                item: emby_qi("c", "Video", "Movie"),
            }],
            start_idx: Some(0),
            source: QueueSource::Unknown,
            start_position_secs: None,
            op: None,
            credentials: Vec::new(),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &shared_queue,
        &registry,
    );

    // The replacement queue is in place and the stale observation is gone
    // from both the owner core and the shared snapshot (design D2): a
    // momentary None is correct; navigation falls back to the new queue's
    // active slot until the first TrackChanged arrives.
    assert_eq!(owner.core.queue.len(), 1);
    assert_eq!(owner.core.queue.slots()[0].slot_id.raw(), 77);
    assert_eq!(
        owner
            .core
            .queue
            .active_slot_id()
            .map(mbv_queue::QueueSlotId::raw),
        Some(77)
    );
    assert_eq!(owner.core.observed_active_slot(), None);
    assert_eq!(*shared_queue.observed_active_slot.lock().unwrap(), None);
    // The spy receiver stays attached so the submit path's cold-start branch
    // keeps the spy installed, mirroring `replace_queue_succeeds_unconditionally`.
}

/// Shared wiring for the source-update tests: a cold player with a command
/// spy, one registered local client, and an owner holding one loaded video
/// slot. Both tests dispatch through the same local-role context.
struct SourceUpdateFixture {
    player: Player,
    commands: mpsc::Receiver<PlayerCommand>,
    client: Arc<Mutex<EmbyClient>>,
    registry: Arc<Mutex<CtrlClients>>,
    client_id: u64,
    client_rx: mpsc::Receiver<CtrlOutbound>,
    reply_tx: mpsc::Sender<CtrlOutbound>,
    reply_rx: mpsc::Receiver<CtrlOutbound>,
    shared_queue: SharedQueueState,
    merged_tx: mpsc::Sender<DaemonEvent>,
    owner: DaemonPlayerOwner,
}

impl SourceUpdateFixture {
    fn new() -> Self {
        let player = cold_player();
        let commands = player.spy_on_commands();
        let client = queue_op_client("test-token");
        let registry = Arc::new(Mutex::new(CtrlClients::default()));
        let (client_id, client_rx) = connect_client(&mut registry.lock().unwrap());
        let (reply_tx, reply_rx) = mpsc::channel();
        let shared_queue = shared_queue_state();
        let (merged_tx, _merged_rx) = mpsc::channel();
        let owner = owner_with(vec![emby_qi("old", "Video", "Movie")], 0);
        Self {
            player,
            commands,
            client,
            registry,
            client_id,
            client_rx,
            reply_tx,
            reply_rx,
            shared_queue,
            merged_tx,
            owner,
        }
    }

    /// Dispatch one command under `role`, the owner-role gate's subject.
    fn dispatch_with_role(&mut self, client_id: u64, cmd: CtrlCmd, role: crate::DaemonRole) {
        handle_ctrl_for_role(
            cmd,
            CtrlContext {
                reply_tx: &self.reply_tx,
                client_id,
                client: &self.client,
                player: &self.player,
                audio_only: false,
                owner: &mut self.owner,
                shared_queue: &self.shared_queue,
                ctrl_clients: &self.registry,
                audiobookshelf: None,
                subsonic: None,
                snapclient: None,
                merged_tx: &self.merged_tx,
                owner_settings: crate::owner_settings::fixed_reader(true),
                role,
                op: std::cell::Cell::new(None),
                filesystem_share: None,
            },
        );
    }

    /// Dispatch one command as a registered local client.
    fn dispatch(&mut self, client_id: u64, cmd: CtrlCmd) {
        self.dispatch_with_role(client_id, cmd, crate::DaemonRole::Local);
    }
}

/// Contract: followups task 2.3 — a source update still requires the
/// Stay-alive owner (regression, PR 966 review): the retired idle-load test
/// family was the last to pin this gate, so a Packaged owner rejects the
/// command with the gate's reason and applies nothing.
#[test]
fn packaged_role_rejects_a_source_update_without_applying_it() {
    let mut fx = SourceUpdateFixture::new();

    fx.dispatch_with_role(
        fx.client_id,
        CtrlCmd::UnifiedQueueSourceUpdate {
            queue: None,
            source: QueueSource::Album,
            lineage: mbv_queue::QueueLineage(1),
            op: None,
        },
        crate::DaemonRole::Packaged,
    );

    assert!(
        matches!(recv_event(&fx.reply_rx), CtrlEvent::CommandRejected(reason)
        if reason.contains("only by the Stay-alive owner")),
        "the Packaged owner rejects the source update"
    );
    assert_eq!(fx.owner.core.source, QueueSource::Unknown);
    assert_eq!(fx.owner.core.queue.slots().len(), 1);
    assert!(matches!(
        fx.commands.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
}

#[test]
fn matching_source_update_publishes_without_replacing_queue_or_playback() {
    let mut fx = SourceUpdateFixture::new();

    fx.dispatch(
        fx.client_id,
        CtrlCmd::UnifiedQueueReplace {
            queue: None,
            items: vec![],
            slots: vec![mbv_ctrl::UnifiedQueueSlot {
                slot_id: 81,
                item: emby_qi("loaded", "Video", "Movie"),
            }],
            start_idx: Some(0),
            source: QueueSource::Album,
            start_position_secs: None,
            op: None,
            credentials: Vec::new(),
        },
    );
    assert!(matches!(
        recv_event(&fx.client_rx),
        CtrlEvent::UnifiedQueueState(_)
    ));
    // The replacement's cold start plays; the spy records its commands. Drain
    // them so the assertion below stays about the source update alone.
    while fx.commands.try_recv().is_ok() {}
    let lineage = *fx.shared_queue.lineage.lock().unwrap();
    let slots_before: Vec<_> = fx
        .owner
        .core
        .queue
        .slots()
        .iter()
        .map(|slot| (slot.slot_id, slot.item.id().to_string()))
        .collect();
    fx.player.status.lock().unwrap().active = true;
    let status_before = {
        let status = fx.player.status.lock().unwrap();
        (
            status.active,
            status.sequence_generation,
            status.current_idx,
            status.queue_len,
        )
    };

    fx.dispatch(
        fx.client_id,
        CtrlCmd::UnifiedQueueSourceUpdate {
            queue: None,
            source: QueueSource::Playlist {
                id: Some("playlist-1".to_string()),
                name: "Saved playlist".to_string(),
            },
            lineage,
            op: None,
        },
    );

    let CtrlEvent::UnifiedQueueState(snapshot) = recv_event(&fx.client_rx) else {
        panic!("source-only update must publish the owner snapshot");
    };
    assert_eq!(*fx.shared_queue.lineage.lock().unwrap(), lineage);
    assert_eq!(snapshot.lineage, lineage);
    assert_eq!(snapshot.source, fx.owner.core.source);
    assert_eq!(
        snapshot.source,
        QueueSource::Playlist {
            id: Some("playlist-1".to_string()),
            name: "Saved playlist".to_string(),
        }
    );
    assert_eq!(
        fx.owner
            .core
            .queue
            .slots()
            .iter()
            .map(|slot| (slot.slot_id, slot.item.id().to_string()))
            .collect::<Vec<_>>(),
        slots_before,
    );
    let status = fx.player.status.lock().unwrap();
    assert_eq!(
        (
            status.active,
            status.sequence_generation,
            status.current_idx,
            status.queue_len
        ),
        status_before,
    );
    // The source update itself sends no command (queue-content-shuffle task
    // 5.2: the queue's order reset stays owner-local).
    assert!(matches!(
        fx.commands.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
}

#[test]
fn delayed_source_update_is_rejected_after_another_client_replaces_queue() {
    let mut fx = SourceUpdateFixture::new();
    let (client_b, rx_b) = connect_client(&mut fx.registry.lock().unwrap());
    let client_a = fx.client_id;

    for (slot_id, client_id, item_id, playlist_name) in [
        (72, client_a, "first", "First"),
        (73, client_b, "second", "Second"),
    ] {
        fx.dispatch(
            client_id,
            CtrlCmd::UnifiedQueueReplace {
                queue: None,
                items: vec![],
                slots: vec![mbv_ctrl::UnifiedQueueSlot {
                    slot_id,
                    item: emby_qi(item_id, "Video", "Movie"),
                }],
                start_idx: Some(0),
                source: QueueSource::Playlist {
                    id: Some(slot_id.to_string()),
                    name: playlist_name.to_string(),
                },
                start_position_secs: None,
                op: None,
                credentials: Vec::new(),
            },
        );
    }
    let stale_lineage = mbv_queue::QueueLineage(1);
    assert_eq!(
        *fx.shared_queue.lineage.lock().unwrap(),
        mbv_queue::QueueLineage(2)
    );
    // Drain both replacement broadcasts before asserting the rejection result.
    for rx in [&fx.client_rx, &rx_b] {
        let _ = recv_event(rx);
        let _ = recv_event(rx);
    }
    // Drain the replacements' cold-start commands so the assertion below
    // stays about the source update alone.
    while fx.commands.try_recv().is_ok() {}
    let slots_before: Vec<_> = fx
        .owner
        .core
        .queue
        .slots()
        .iter()
        .map(|slot| (slot.slot_id, slot.item.id().to_string()))
        .collect();
    let source_before = fx.owner.core.source.clone();

    fx.dispatch(
        client_a,
        CtrlCmd::UnifiedQueueSourceUpdate {
            queue: None,
            source: QueueSource::Playlist {
                id: Some("stale".to_string()),
                name: "Stale save".to_string(),
            },
            lineage: stale_lineage,
            op: None,
        },
    );

    assert!(
        matches!(recv_event(&fx.reply_rx), CtrlEvent::CommandRejected(reason)
        if reason.contains("lineage changed"))
    );
    assert!(
        matches!(recv_event(&fx.reply_rx), CtrlEvent::UnifiedQueueState(snapshot)
        if snapshot.lineage == mbv_queue::QueueLineage(2) && snapshot.source == source_before)
    );
    assert_eq!(fx.owner.core.source, source_before);
    assert_eq!(
        *fx.shared_queue.lineage.lock().unwrap(),
        mbv_queue::QueueLineage(2)
    );
    assert_eq!(
        fx.owner
            .core
            .queue
            .slots()
            .iter()
            .map(|slot| (slot.slot_id, slot.item.id().to_string()))
            .collect::<Vec<_>>(),
        slots_before,
    );
    // The source update itself sends no command (queue-content-shuffle task
    // 5.2: the queue's order reset stays owner-local).
    assert!(matches!(
        fx.commands.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
}
