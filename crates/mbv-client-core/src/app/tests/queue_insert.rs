//! The insert anchor a dropping enqueue resolves before it sends anything
//! (`gui-native-drag-and-drop` design D12): the Queue list's drop names a slot,
//! and one resolution turns it into the owner slot the items enter ahead of.

use super::*;
use mbv_queue::QueueSlotId;
use mbv_ui_msg::QueueInsertAt;

/// The slot ids the shown queue holds: `emby_unified_state` numbers them from
/// 100, so a case can name an anchor and its neighbour by value.
const SLOT_A: u64 = 100;
const SLOT_B: u64 = 101;
const SLOT_C: u64 = 102;
/// A slot id no queue holds.
const ABSENT: u64 = 999;

/// The widget id of a raw slot value.
fn slot(raw: u64) -> QueueSlotId {
    QueueSlotId::from_raw(raw)
}

/// An App whose shown queue holds three slots, with the Owner's command
/// receiver.
fn app_with_three_slots() -> (App, std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) {
    let (mut app, cmd_rx) = make_local_daemon_app_stub_with_cmd_rx(Vec::new());
    app.seed_local_queue_snapshot_for_test(&emby_unified_state(&make_items(3), 0));
    while cmd_rx.try_recv().is_ok() {}
    (app, cmd_rx)
}

/// The anchor resolves against the full order of the queue the edit targets:
/// the tail, the slot itself, and the slot that follows one. `After` the last
/// slot is the tail.
#[rstest::rstest]
#[case::the_tail(QueueInsertAt::Tail, None)]
#[case::before_a_slot(QueueInsertAt::Before(slot(SLOT_B)), Some(SLOT_B))]
#[case::after_a_slot(QueueInsertAt::After(slot(SLOT_A)), Some(SLOT_B))]
#[case::after_the_last_slot(QueueInsertAt::After(slot(SLOT_C)), None)]
fn an_insert_anchor_resolves_against_the_shown_queues_order(
    #[case] at: QueueInsertAt,
    #[case] expected: Option<u64>,
) {
    let (app, _cmd_rx) = app_with_three_slots();

    assert_eq!(app.queue_insert_before(at), Ok(expected));
}

/// A slot the shown queue no longer holds is a stale anchor, whichever side of
/// it the drop named: the Client adds nothing.
#[test]
fn an_anchor_the_shown_queue_no_longer_holds_is_stale() {
    let (app, _cmd_rx) = app_with_three_slots();

    assert_eq!(
        app.queue_insert_before(QueueInsertAt::Before(slot(ABSENT))),
        Err(StaleInsert)
    );
    assert_eq!(
        app.queue_insert_before(QueueInsertAt::After(slot(ABSENT))),
        Err(StaleInsert)
    );
}

/// The resolved anchor reaches the Owner: an enqueue with `Some(s)` sends an
/// append that enters ahead of `s`.
#[test]
fn an_enqueue_with_a_resolved_anchor_names_it_on_the_wire() {
    let (mut app, cmd_rx) = app_with_three_slots();
    let before = app
        .queue_insert_before(QueueInsertAt::After(slot(SLOT_A)))
        .expect("the shown queue holds the anchor");
    let item = make_items(1).remove(0);

    app.enqueue_lib_item(0, item, before);

    assert!(
        matches!(
            cmd_rx.try_recv(),
            Ok(mbv_ctrl::CtrlCmd::UnifiedQueueAppend {
                before: Some(SLOT_B),
                ..
            })
        ),
        "the append enters ahead of the slot the drop named"
    );
}
