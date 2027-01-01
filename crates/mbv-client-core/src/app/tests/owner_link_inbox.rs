//! The Owner link's events on the App inbox (design D1 of
//! `event-driven-core-mailbox`): the pump handles a link's deferred events
//! before it reads the mailbox, and defers what it does not match, in order.

use super::*;
use crate::app::dispatch::queue::PumpOutcome;
use crate::app::inbox::{AppEvent, owner_player, owner_player_event};
use crate::app::state::link_events::LinkEventSender;
use mbv_ctrl::CtrlCmd;
use mbv_ui_msg::{QueueInsertAt, QueueRequest};
use std::ops::ControlFlow;
use std::sync::mpsc::Receiver;

/// A local Owner that answers queue edits, seeded with three rows, and the
/// sender that delivers its events.
fn app_with_three_slots() -> (App, Receiver<CtrlCmd>, LinkEventSender) {
    let mut compat = mbv_ctrl::CtrlCompatibility::current();
    compat.set(mbv_ctrl::CTRL_CAP_ANSWERED_QUEUE_OPS, true);
    let (mut app, cmd_rx) = make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), compat);
    app.seed_local_queue_snapshot_for_test(&emby_unified_state(&make_items(3), 0));
    let events = inject_local_events(&mut app);
    while cmd_rx.try_recv().is_ok() {}
    (app, cmd_rx, events)
}

/// Matches the answer to the Client's own op and leaves every other event.
fn stop_at_answer(_app: &mut App, event: PlayerEvent) -> ControlFlow<(), PlayerEvent> {
    match event {
        PlayerEvent::QueueOpResult { .. } => ControlFlow::Break(()),
        other => ControlFlow::Continue(other),
    }
}

/// Contract: an older snapshot of the Local link that is already deferred is
/// handled before the answer, so a later drain cannot adopt it over the answer
/// (design D1, the deferred pass before the mailbox read).
#[test]
fn an_older_snapshot_deferred_before_an_edit_does_not_replace_the_answer() {
    let (mut app, _cmd_rx, events) = app_with_three_slots();
    let link = app.player_link;
    app.inbox.push_back(owner_player_event(
        link,
        PlayerEvent::UnifiedQueueUpdated(Box::new(emby_unified_state(&make_items(1), 0))),
    ));
    events
        .send(op_answer(1, emby_unified_state(&make_items(2), 0)))
        .expect("the answer channel is live");

    app.handle_queue_request(QueueRequest::MoveSlots {
        link: QueueLink::Local,
        slot_ids: vec![mbv_queue::QueueSlotId::from_raw(100)],
        at: QueueInsertAt::Tail,
    });
    let _ = app.drain_player_event();

    assert_eq!(app.local_queue_len_for_test(), 2);
}

/// Contract: while a pump waits for its answer, an event of another kind, an
/// unmatched event of the same link, and a client-input wake are deferred, in
/// their arrival order (design D1, the mailbox read).
#[test]
fn the_pump_defers_another_kind_and_an_unmatched_event_of_its_link_in_order() {
    let mut app = make_app_stub();
    let (events, _) = app.link_senders_for_test();
    let link = app.player_link;
    events
        .send(PlayerEvent::TogglePinnedWindow)
        .expect("the link channel is live");
    assert!(app.inbox.sender().wake_client_input());
    events
        .send(PlayerEvent::MpvQuit)
        .expect("the link channel is live");
    events
        .send(op_answer(1, emby_unified_state(&make_items(1), 0)))
        .expect("the link channel is live");

    let outcome = app.pump_owner_until(link, Duration::from_secs(5), stop_at_answer);

    assert!(matches!(outcome, PumpOutcome::Matched(())));
    assert_eq!(app.inbox.deferred_len(), 3);
    let first = app.inbox.pop_front().expect("the first deferred event");
    let second = app.inbox.pop_front().expect("the second deferred event");
    let third = app.inbox.pop_front().expect("the third deferred event");
    assert!(matches!(
        owner_player(first, link),
        Ok(PlayerEvent::TogglePinnedWindow)
    ));
    assert!(matches!(second, AppEvent::ClientInput));
    assert!(matches!(
        owner_player(third, link),
        Ok(PlayerEvent::MpvQuit)
    ));
}
