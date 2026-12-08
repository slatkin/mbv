// A slot-run move applies as one edit: one snapshot and one `QueueReorder`
// carry the new order, and a move that names a slot the queue no longer holds
// changes nothing (gui-native-drag-and-drop task 3.1, design D15).

use super::*;

/// The item ids of `owner`'s current queue, in canonical order.
fn item_ids(owner: &DaemonPlayerOwner) -> Vec<String> {
    owner
        .core
        .queue
        .slots()
        .iter()
        .map(|slot| slot.item.id().to_string())
        .collect()
}

/// A five-slot queue of `a` to `e`, playing the first slot.
fn five_slot_owner() -> DaemonPlayerOwner {
    owner_with(
        ["a", "b", "c", "d", "e"]
            .into_iter()
            .map(|id| emby_qi(id, "Video", "Movie"))
            .collect(),
        0,
    )
}

/// Contract: spec `unified-playback-queue` "A slot-run move is one queue edit",
/// scenario "Two slots move before an anchor" — one run of two slots publishes
/// one snapshot with the new order and forwards one `QueueReorder`, never a
/// per-slot command, so no output observes a half-applied order.
#[test]
fn a_two_slot_move_publishes_one_snapshot_with_the_new_order() {
    let player = cold_player();
    let cmd_rx = player.spy_on_commands();
    let client = queue_op_client("test-token");
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _op_client_rx) = connect_client(&mut registry.lock().unwrap());
    let (_observer_id, observer_rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let mut owner = five_slot_owner();
    let slots = owner.core.queue.slots();
    let (a, b, e) = (slots[0].slot_id, slots[1].slot_id, slots[4].slot_id);

    run_queue_cmd(
        CtrlCmd::UnifiedQueueMoveSlots {
            queue: None,
            runs: vec![mbv_ctrl::UnifiedQueueSlotRun {
                slot_ids: vec![b.raw(), e.raw()],
                before: Some(a.raw()),
            }],
            op: Some(mbv_ctrl::QueueOpId(81)),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &registry,
    );

    assert_eq!(item_ids(&owner), vec!["b", "e", "a", "c", "d"]);

    // Exactly one snapshot, and it holds the whole new order.
    match recv_event(&observer_rx) {
        CtrlEvent::UnifiedQueueState(state) => {
            assert_eq!(
                state
                    .slots
                    .iter()
                    .map(|slot| slot.item.id().to_string())
                    .collect::<Vec<_>>(),
                vec!["b", "e", "a", "c", "d"]
            );
        }
        other => panic!("expected one UnifiedQueueState, got {other:?}"),
    }
    assert!(observer_rx.try_recv().is_err(), "no second snapshot");

    // The op is answered with the applied state through the dispatcher.
    match recv_event(&reply_rx) {
        CtrlEvent::QueueOpResult {
            op: mbv_ctrl::QueueOpId(81),
            outcome: mbv_ctrl::QueueOpOutcome::Applied(state),
        } => assert_eq!(state.slots.len(), 5),
        other => panic!("expected an applied QueueOpResult, got {other:?}"),
    }

    // The player receives one reorder carrying the applied order, and no
    // per-slot move.
    let applied: Vec<_> = owner
        .core
        .queue
        .slots()
        .iter()
        .map(|slot| slot.slot_id)
        .collect();
    assert_one_queue_reorder(&cmd_rx, &applied);
}

/// Contract: spec `unified-playback-queue` "A slot-run move is one queue edit",
/// scenario "A moved slot is gone" — a move that names a slot the queue no
/// longer holds is rejected whole: no slot moves, no revision, no snapshot, and
/// no player command.
#[test]
fn a_move_that_names_a_gone_slot_is_rejected_and_changes_nothing() {
    let player = cold_player();
    let cmd_rx = player.spy_on_commands();
    let client = queue_op_client("test-token");
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _op_client_rx) = connect_client(&mut registry.lock().unwrap());
    let (_observer_id, observer_rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let mut owner = five_slot_owner();
    let before_revision = owner.core.queue.revision().raw();
    let b = owner.core.queue.slots()[1].slot_id;
    let gone = u64::MAX;

    run_queue_cmd(
        CtrlCmd::UnifiedQueueMoveSlots {
            queue: None,
            runs: vec![mbv_ctrl::UnifiedQueueSlotRun {
                slot_ids: vec![b.raw(), gone],
                before: None,
            }],
            op: Some(mbv_ctrl::QueueOpId(82)),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &registry,
    );

    assert_eq!(item_ids(&owner), vec!["a", "b", "c", "d", "e"]);
    assert_eq!(owner.core.queue.revision().raw(), before_revision);
    assert!(
        observer_rx.try_recv().is_err(),
        "a rejected move publishes no snapshot"
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "a rejected move forwards no player command"
    );
    match recv_event(&reply_rx) {
        CtrlEvent::QueueOpResult {
            op: mbv_ctrl::QueueOpId(82),
            outcome: mbv_ctrl::QueueOpOutcome::Rejected(reason),
        } => assert_eq!(
            reason,
            format!("the move names slot {gone}, which is not here"),
            "the reason names the rule's own refusal, not a fixed 'slot not found'"
        ),
        other => panic!("expected the move to be rejected, got {other:?}"),
    }
}
