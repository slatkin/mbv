//! The close of a queue (design D5 of `gui-named-queues`): closing the playing
//! queue stops playback and installs the first remaining queue without playing,
//! and the last queue does not close.

use super::*;

/// Contract: spec `named-queues` "A Client closes queues" — closing the playing
/// current queue stops playback, deletes it, and makes the first remaining
/// queue in queue order current without playing.
#[test]
fn close_the_playing_queue_stops_and_installs_the_first_remaining_queue() {
    let player = cold_player();
    player.status.lock().unwrap().active = true;
    let cmd_rx = player.spy_on_commands();
    let client = queue_client();
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let shared_queue = shared_queue_state();
    let mut owner = owner_with(vec![emby_qi("kids", "Video", "Movie")], 0);
    owner.named_queues.current_name = "Kids".to_string();
    let default_id = add_resting_queue(&mut owner, "Default");
    let default_slot = {
        let default = owner
            .named_queues
            .resting
            .first_mut()
            .expect("the resting queue exists");
        let slot = default.queue.append(emby_qi("default", "Video", "Movie"));
        default.note_start_slot(mbv_queue::StartSlotObservation::Active(slot));
        slot
    };
    let closed = owner.named_queues.current;

    let merged_rx = run_named_command(
        CtrlCmd::NamedQueueClose {
            queue: closed,
            op: mbv_ctrl::QueueOpId(74),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &shared_queue,
        &registry,
    );

    assert_eq!(
        owner.named_queues.current, default_id,
        "Default is current now"
    );
    assert_eq!(owner.named_queues.current_name, "Default");
    assert_eq!(owner.named_queues.resting.len(), 0, "Kids is gone");
    assert_eq!(
        owner
            .core
            .queue
            .slots()
            .iter()
            .map(|slot| slot.item.id().to_string())
            .collect::<Vec<_>>(),
        vec!["default"],
        "the installed queue's slots keep their identities"
    );
    assert_eq!(owner.core.queue.slots()[0].slot_id, default_slot);
    assert_eq!(
        shared_queue.start_slot(),
        Some(default_slot),
        "the installed queue's own start slot becomes the current one"
    );
    match cmd_rx.recv().expect("the run's queue is emptied") {
        PlayerCommand::SubmitQueue { items, .. } => assert!(items.is_empty()),
        _ => panic!("expected the run's queue to be emptied"),
    }
    match recv_event(&reply_rx) {
        CtrlEvent::QueueOpResult {
            op: mbv_ctrl::QueueOpId(74),
            outcome: mbv_ctrl::QueueOpOutcome::Applied(data),
        } => {
            assert_eq!(data.queue, None, "the answer describes the current queue");
            assert_eq!(data.slots[0].item.id(), "default");
        }
        _ => panic!("expected the close to be answered"),
    }
    let persisted = persisted_named_queues(&merged_rx, &owner, &shared_queue);
    assert_eq!(persisted.current, default_id);
    assert_eq!(persisted.queues.len(), 1);
}

/// Contract: spec `named-queues` "A Client closes queues" — the last queue does
/// not close.
#[test]
fn the_last_queue_does_not_close() {
    let player = cold_player();
    let client = queue_client();
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _rx) = connect_client(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let shared_queue = shared_queue_state();
    let mut owner = owner_holding(&["Default"]);
    let current = owner.named_queues.current;

    let merged_rx = run_named_command(
        CtrlCmd::NamedQueueClose {
            queue: current,
            op: mbv_ctrl::QueueOpId(75),
        },
        client_id,
        &reply_tx,
        &client,
        &player,
        &mut owner,
        &shared_queue,
        &registry,
    );

    assert_eq!(owner.named_queues.current, current);
    assert_eq!(owner.named_queues.current_name, "Default");
    match recv_event(&reply_rx) {
        CtrlEvent::QueueOpResult {
            op: mbv_ctrl::QueueOpId(75),
            outcome: mbv_ctrl::QueueOpOutcome::Rejected(reason),
        } => assert_eq!(reason, "the last named queue does not close"),
        _ => panic!("expected the close to be rejected"),
    }
    assert!(
        merged_rx.try_recv().is_err(),
        "a refused close persists nothing"
    );
}
