//! The group move a Queue drop resolves (`gui-native-drag-and-drop` design
//! D13): the marked rows reach a capable Owner as one slot-run move, an Owner
//! that moves one row at a time takes the one-row fallback or refuses the run,
//! and a run that leaves the order as it is sends nothing.

use super::*;
use crate::app::state::link_events::{LinkEventSender, LinkEvents};
use mbv_ctrl::CtrlCmd;
use mbv_queue::{QueueSlotId, SlotRun};
use mbv_ui_msg::{QueueInsertAt, QueueRequest};

/// The slot ids the shown queue holds: `emby_unified_state` numbers them from
/// 100, so a case can name a moved row and its neighbour by value.
const SLOT_A: u64 = 100;
const SLOT_B: u64 = 101;
const SLOT_C: u64 = 102;

/// The widget id of a raw slot value.
fn slot(raw: u64) -> QueueSlotId {
    QueueSlotId::from_raw(raw)
}

/// The runs one sent command carries, as `(moving slots, anchor)`: the shape a
/// slot-run move puts on the wire.
///
/// # Panics
/// Panics when `cmd` is not a slot-run move: a test reads only the move it
/// asked for.
fn sent_runs(cmd: &CtrlCmd) -> Vec<(Vec<u64>, Option<u64>)> {
    match cmd {
        CtrlCmd::UnifiedQueueMoveSlots { runs, .. } => runs
            .iter()
            .map(|run| (run.slot_ids.clone(), run.before))
            .collect(),
        other => panic!("not a slot-run move: {other:?}"),
    }
}

/// An App whose shown queue holds three local slots, with an Owner that
/// answers queue edits and advertises `queue-move-slots` or not. The answer to
/// the Client's own op reaches it through [`inject_local_events`].
fn app_with_three_slots(
    move_slots_capable: bool,
) -> (App, std::sync::mpsc::Receiver<CtrlCmd>, LinkEventSender) {
    let mut compat = mbv_ctrl::CtrlCompatibility::current();
    compat.set(mbv_ctrl::CTRL_CAP_ANSWERED_QUEUE_OPS, true);
    compat.set(mbv_ctrl::CTRL_CAP_QUEUE_MOVE_SLOTS, move_slots_capable);
    let (mut app, cmd_rx) = make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), compat);
    app.seed_local_queue_snapshot_for_test(&emby_unified_state(&make_items(3), 0));
    let events = inject_local_events(&mut app);
    while cmd_rx.try_recv().is_ok() {}
    (app, cmd_rx, events)
}

/// One group drop of the named rows.
fn drop_rows(app: &mut App, slot_ids: &[u64], at: QueueInsertAt) {
    app.handle_queue_request(QueueRequest::MoveSlots {
        link: QueueLink::Local,
        slot_ids: slot_ids.iter().copied().map(slot).collect(),
        at,
    });
}

/// A GUI Client attached to a peer that moves slot runs while the Queue shows
/// the local queue of a home Owner that does not: the split the capability
/// gate reads when it names the wrong link (review finding on row 4.3).
fn app_showing_a_plain_home_behind_a_capable_peer() -> (
    App,
    std::sync::mpsc::Receiver<CtrlCmd>,
    std::sync::mpsc::Receiver<CtrlCmd>,
) {
    let (mut app, home_cmd_rx) = make_local_daemon_app_stub_with_cmd_rx(Vec::new());
    app.set_client_capabilities(transport_client_capabilities());
    app.adopt_named_queue_list(named_queue_list(), current());

    let mut compat = mbv_ctrl::CtrlCompatibility::current();
    compat.set(mbv_ctrl::CTRL_CAP_QUEUE_MOVE_SLOTS, true);
    let (mut peer, peer_events, peer_cmd_rx) =
        mbv_remote_player::RemotePlayer::stub_with_command_rx(make_items(2), 1);
    peer.set_ctrl_compatibility_for_test(compat);
    app.attach_direct_remote_for_test(
        "peer-host",
        peer,
        LinkEvents::new(peer_events),
        &mbv_remote_player::DaemonEndpoint::Tcp("127.0.0.1:0".parse().unwrap()),
    );
    app.show_local_current_entry();
    app.seed_local_queue_snapshot_for_test(&emby_unified_state(&make_items(3), 0));
    while home_cmd_rx.try_recv().is_ok() {}
    while peer_cmd_rx.try_recv().is_ok() {}
    (app, home_cmd_rx, peer_cmd_rx)
}

/// The contract (spec `gui-drag-and-drop`, "A Queue row drag moves its rows to
/// the position": the carried rows move as one edit of the shown queue's Player
/// owner; design D13): a capable Owner takes them as one slot-run move, and one
/// undo sends the runs that put them back.
#[test]
fn a_capable_owner_takes_the_whole_run_and_its_undo_sends_the_inverse_runs() {
    let (mut app, cmd_rx, events) = app_with_three_slots(true);
    events
        .send(op_answer(1, emby_unified_state(&make_items(3), 0)))
        .expect("the answer channel is live");

    drop_rows(&mut app, &[SLOT_A, SLOT_B], QueueInsertAt::Tail);

    let sent = cmd_rx.try_recv().expect("the move reaches the Owner");
    assert_eq!(
        sent_runs(&sent),
        vec![(vec![SLOT_A, SLOT_B], None)],
        "both rows move in one edit, to the tail"
    );

    events
        .send(op_answer(2, emby_unified_state(&make_items(3), 0)))
        .expect("the answer channel is live");
    app.handle_queue_request(QueueRequest::Undo {
        link: QueueLink::Local,
    });

    let undone = cmd_rx.try_recv().expect("the undo reaches the Owner");
    assert_eq!(
        sent_runs(&undone),
        vec![(vec![SLOT_A, SLOT_B], Some(SLOT_C))],
        "the undo lands the carried rows before the slot that followed them"
    );
}

/// The contract (spec `gui-drag-and-drop`, "A group move to an owner without
/// group moves is refused", the one-row scenario): one row still moves, on the
/// one-slot path the Owner takes today.
#[test]
fn a_one_slot_owner_moves_a_single_row_on_the_one_slot_path() {
    let (mut app, cmd_rx, events) = app_with_three_slots(false);
    events
        .send(op_answer(1, emby_unified_state(&make_items(3), 0)))
        .expect("the answer channel is live");

    drop_rows(&mut app, &[SLOT_B], QueueInsertAt::Before(slot(SLOT_A)));

    let sent = cmd_rx.try_recv().expect("the move reaches the Owner");
    assert!(
        matches!(
            &sent,
            CtrlCmd::UnifiedQueueMoveSlot {
                slot_id: SLOT_B,
                to_index: 0,
                ..
            }
        ),
        "the row moves alone, to the index it takes once removed: {sent:?}"
    );
}

/// The contract (spec `gui-drag-and-drop`, "A group move to an owner without
/// group moves is refused", the several-rows scenario): nothing moves, and the
/// Client says why.
#[test]
fn a_one_slot_owner_refuses_several_rows_with_a_warning() {
    let (mut app, cmd_rx, _events) = app_with_three_slots(false);
    app.clear_toasts_for_test();

    drop_rows(&mut app, &[SLOT_A, SLOT_B], QueueInsertAt::Tail);

    assert!(
        cmd_rx.try_recv().is_err(),
        "no edit reaches an owner that cannot move several rows"
    );
    let cards = app.toast_cards();
    assert_eq!(cards.len(), 1, "the refusal is the only toast");
    assert_eq!(
        cards[0].toast.text,
        "This player cannot move several rows at once"
    );
    assert_eq!(cards[0].toast.severity, ToastSeverity::Warning);
}

/// The contract (spec `gui-drag-and-drop`, "A position that changes nothing
/// shows nothing"): a drop whose run lands where it already is sends no edit,
/// even to a capable Owner.
#[test]
fn a_run_that_leaves_the_order_unchanged_sends_nothing() {
    let (mut app, cmd_rx, _events) = app_with_three_slots(true);
    app.clear_toasts_for_test();

    drop_rows(&mut app, &[SLOT_A], QueueInsertAt::Before(slot(SLOT_B)));

    assert!(
        cmd_rx.try_recv().is_err(),
        "an order that does not change reaches no owner"
    );
    assert!(app.toast_cards().is_empty(), "the drop says nothing either");
}

/// The gate names the owner the edit reaches, not the active connection
/// (review finding on row 4.3, commit ab2d68609): with the local queue shown
/// behind a capable peer, an incapable home Owner still refuses several rows,
/// so nothing reaches either owner and the Client says why.
#[test]
fn a_group_move_gates_on_the_owner_the_edit_reaches_not_the_active_peer() {
    let (mut app, home_cmd_rx, peer_cmd_rx) = app_showing_a_plain_home_behind_a_capable_peer();
    app.clear_toasts_for_test();

    drop_rows(&mut app, &[SLOT_A, SLOT_B], QueueInsertAt::Tail);

    assert!(
        home_cmd_rx.try_recv().is_err(),
        "the incapable home Owner never takes a slot-run move"
    );
    assert!(
        peer_cmd_rx.try_recv().is_err(),
        "the peer's queue is not the one the drop edits"
    );
    let cards = app.toast_cards();
    assert_eq!(cards.len(), 1, "the refusal is the only toast");
    assert_eq!(
        cards[0].toast.text,
        "This player cannot move several rows at once"
    );
}

/// The contract (spec `gui-drag-and-drop`, "A group move to an owner without
/// group moves is refused", design D13): a group move's undo that reaches an
/// owner without `queue-move-slots` sends nothing and says why. An undo stack
/// entry outlives a daemon restart that clears the capability, and an owner
/// drops a command it cannot parse, so an ungated send would leave the popped
/// move silently un-undoable.
#[test]
fn an_undo_of_a_group_move_is_refused_by_an_owner_without_group_moves() {
    let (mut app, cmd_rx, _events) = app_with_three_slots(false);
    app.clear_toasts_for_test();
    let target = app.queue_target(QueueLink::Local);
    app.undo_stack_for_link_mut(QueueLink::Local)
        .push(UndoEntry::MoveRuns {
            target,
            runs: vec![SlotRun {
                slots: vec![slot(SLOT_A)],
                before: Some(slot(SLOT_C)),
            }],
        });

    app.handle_queue_request(QueueRequest::Undo {
        link: QueueLink::Local,
    });

    assert!(
        cmd_rx.try_recv().is_err(),
        "an owner without slot-run moves takes no undo"
    );
    let cards = app.toast_cards();
    assert_eq!(cards.len(), 1, "the refusal is the only toast");
    assert_eq!(
        cards[0].toast.text,
        "This player cannot move several rows at once"
    );
    assert_eq!(cards[0].toast.severity, ToastSeverity::Warning);
}
