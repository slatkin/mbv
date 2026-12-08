//! The edits that name a resting queue and the create and rename of a queue
//! (design D5 of `gui-named-queues`): an edit that names a resting queue lands in
//! that queue and leaves playback alone, an edit that names a queue the Owner no
//! longer holds is rejected, a new queue takes the lowest free number, and an
//! empty name is refused.

use super::*;

/// The item ids of a resting queue of `owner`.
fn resting_item_ids(owner: &DaemonPlayerOwner, index: usize) -> Vec<String> {
    owner
        .named_queues
        .resting
        .get(index)
        .map(|queue| {
            queue
                .queue
                .slots()
                .iter()
                .map(|slot| slot.item.id().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// names a resting queue lands in that queue, playback does not change, and the
/// edit is answered with the queue's own snapshot (design D5).
#[test]
fn append_to_a_resting_queue_edits_the_store() {
    let player = cold_player();
    let cmd_rx = player.spy_on_commands();
    let client = queue_client();
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, reply_tx, reply_rx) = {
        let (id, _rx) = connect_client(&mut registry.lock().unwrap());
        let (tx, reply_rx) = mpsc::channel();
        (id, tx, reply_rx)
    };
    let shared_queue = shared_queue_state();
    let mut owner = owner_with(vec![emby_qi("a", "Video", "Movie")], 0);
    let resting_id = add_resting_queue(&mut owner, "Kids");
    if let Some(kids) = owner.named_queues.resting.first_mut() {
        kids.queue.append(emby_qi("k", "Video", "Movie"));
    }

    let merged_rx = run_named_command(
        CtrlCmd::UnifiedQueueAppend {
            queue: Some(resting_id),
            items: vec![emby_qi("b", "Video", "Movie")],
            before: None,
            op: Some(mbv_ctrl::QueueOpId(70)),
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

    assert_eq!(resting_item_ids(&owner, 0), vec!["k", "b"]);
    assert_eq!(
        owner.core.queue.len(),
        1,
        "the current queue keeps its slots"
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "a resting queue's edit never reaches the player"
    );
    match recv_event(&reply_rx) {
        CtrlEvent::QueueOpResult {
            op: mbv_ctrl::QueueOpId(70),
            outcome: mbv_ctrl::QueueOpOutcome::Applied(data),
        } => {
            assert_eq!(data.queue, Some(resting_id));
            assert_eq!(
                data.slots
                    .iter()
                    .map(|slot| slot.item.id().to_string())
                    .collect::<Vec<_>>(),
                vec!["k", "b"]
            );
        }
        _ => panic!("expected the resting queue's snapshot as the op answer"),
    }
    let persisted = persisted_named_queues(&merged_rx, &owner, &shared_queue);
    assert_eq!(persisted.queues.len(), 2, "the whole store is persisted");
}

/// Contract: spec `unified-playback-queue` "A slot-run move is one queue edit",
/// scenario "A resting Named queue" — a slot-run move that names `Kids` gives
/// `Kids` the new order, and the queue that plays does not change.
#[test]
fn a_slot_run_move_that_names_a_resting_queue_edits_that_queue_only() {
    let player = cold_player();
    let cmd_rx = player.spy_on_commands();
    let client = queue_client();
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, reply_tx, reply_rx) = {
        let (id, _rx) = connect_client(&mut registry.lock().unwrap());
        let (tx, reply_rx) = mpsc::channel();
        (id, tx, reply_rx)
    };
    let shared_queue = shared_queue_state();
    let mut owner = owner_with(vec![emby_qi("a", "Video", "Movie")], 0);
    let resting_id = add_resting_queue(&mut owner, "Kids");
    let kids = owner
        .named_queues
        .resting
        .first_mut()
        .expect("the resting queue the test just added");
    let (k, l, m) = (
        kids.queue.append(emby_qi("k", "Video", "Movie")),
        kids.queue.append(emby_qi("l", "Video", "Movie")),
        kids.queue.append(emby_qi("m", "Video", "Movie")),
    );

    let merged_rx = run_named_command(
        CtrlCmd::UnifiedQueueMoveSlots {
            queue: Some(resting_id),
            runs: vec![mbv_ctrl::UnifiedQueueSlotRun {
                slot_ids: vec![m.raw(), l.raw()],
                before: Some(k.raw()),
            }],
            op: Some(mbv_ctrl::QueueOpId(74)),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &shared_queue,
        &registry,
    );

    assert_eq!(resting_item_ids(&owner, 0), vec!["m", "l", "k"]);
    assert_eq!(
        owner
            .core
            .queue
            .slots()
            .iter()
            .map(|slot| slot.item.id().to_string())
            .collect::<Vec<_>>(),
        vec!["a"],
        "the queue that plays keeps its slots"
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "a resting queue's edit never reaches the player"
    );
    match recv_event(&reply_rx) {
        CtrlEvent::QueueOpResult {
            op: mbv_ctrl::QueueOpId(74),
            outcome: mbv_ctrl::QueueOpOutcome::Applied(data),
        } => {
            assert_eq!(data.queue, Some(resting_id));
            assert_eq!(
                data.slots
                    .iter()
                    .map(|slot| slot.item.id().to_string())
                    .collect::<Vec<_>>(),
                vec!["m", "l", "k"]
            );
        }
        _ => panic!("expected the resting queue's snapshot as the op answer"),
    }
    assert_eq!(
        persisted_named_queues(&merged_rx, &owner, &shared_queue)
            .queues
            .len(),
        2,
        "the whole store is persisted"
    );
}

/// Contract: spec `named-queues` "Queue edits name their queue" — an edit that
/// names a queue the Owner no longer holds is rejected and no queue changes.
#[test]
fn an_edit_that_names_a_closed_queue_is_rejected() {
    let player = cold_player();
    let cmd_rx = player.spy_on_commands();
    let client = queue_client();
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let shared_queue = shared_queue_state();
    let mut owner = owner_with(vec![emby_qi("a", "Video", "Movie")], 0);
    add_resting_queue(&mut owner, "Kids");
    let slot_id = owner
        .named_queues
        .resting
        .first_mut()
        .map(|kids| kids.queue.append(emby_qi("k", "Video", "Movie")))
        .expect("the resting queue holds the removed slot");
    // The identity a Client still holds after another Client closed that queue.
    let closed = mbv_queue::NamedQueueId::from_raw(99);

    let merged_rx = run_named_command(
        CtrlCmd::UnifiedQueueRemoveSlot {
            queue: Some(closed),
            slot_id: slot_id.raw(),
            op: Some(mbv_ctrl::QueueOpId(71)),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &shared_queue,
        &registry,
    );

    assert_eq!(resting_item_ids(&owner, 0), vec!["k"], "no queue changed");
    assert_eq!(owner.core.queue.len(), 1);
    assert!(
        cmd_rx.try_recv().is_err(),
        "no player command on a rejection"
    );
    match recv_event(&reply_rx) {
        CtrlEvent::QueueOpResult {
            op: mbv_ctrl::QueueOpId(71),
            outcome: mbv_ctrl::QueueOpOutcome::Rejected(reason),
        } => assert_eq!(reason, "named queue not found; edit skipped"),
        _ => panic!("expected the edit to be rejected"),
    }
    assert!(
        merged_rx.try_recv().is_err(),
        "a rejected edit persists nothing"
    );
}

/// Contract: spec `named-queues` "A Client creates and renames queues" — a new
/// queue is named `Queue N` for the lowest N from 2 up that no queue uses.
#[rstest]
#[case::a_new_queue_is_made(&["Default", "Queue 2"], "Queue 3")]
#[case::the_first_new_queue(&["Default"], "Queue 2")]
#[case::a_freed_number_is_used_again(&["Default", "Queue 3"], "Queue 2")]
fn a_new_queue_takes_the_lowest_free_number(#[case] existing: &[&str], #[case] expected: &str) {
    let player = cold_player();
    let client = queue_client();
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, _reply_rx) = mpsc::channel();
    let shared_queue = shared_queue_state();
    let mut owner = owner_holding(existing);

    let merged_rx = run_named_command(
        CtrlCmd::NamedQueueCreate {
            op: mbv_ctrl::QueueOpId(72),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &shared_queue,
        &registry,
    );

    let new_queue = owner
        .named_queues
        .resting
        .last()
        .expect("the Owner holds the new queue");
    assert_eq!(new_queue.name, expected);
    assert!(new_queue.queue.is_empty(), "a new queue is empty");
    assert_ne!(
        owner.named_queues.current, new_queue.id,
        "a new queue rests; the current queue still holds the playhead"
    );
    assert_eq!(
        persisted_named_queues(&merged_rx, &owner, &shared_queue)
            .queues
            .len(),
        existing.len() + 1
    );
}

/// Contract: spec `named-queues` "A Client creates and renames queues" — a
/// rename to a name of only spaces is refused and the name does not change.
#[test]
fn an_empty_name_is_refused() {
    let player = cold_player();
    let client = queue_client();
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let shared_queue = shared_queue_state();
    let mut owner = owner_holding(&["Default"]);
    let current = owner.named_queues.current;

    let merged_rx = run_named_command(
        CtrlCmd::NamedQueueRename {
            queue: current,
            name: "   ".to_string(),
            op: mbv_ctrl::QueueOpId(73),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &shared_queue,
        &registry,
    );

    assert_eq!(owner.named_queues.current_name, "Default");
    match recv_event(&reply_rx) {
        CtrlEvent::QueueOpResult {
            op: mbv_ctrl::QueueOpId(73),
            outcome: mbv_ctrl::QueueOpOutcome::Rejected(reason),
        } => assert_eq!(reason, "queue name is empty; rename skipped"),
        _ => panic!("expected the rename to be rejected"),
    }
    assert!(
        merged_rx.try_recv().is_err(),
        "a refused rename persists nothing"
    );
}
