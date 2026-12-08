//! The list drag's state machine (design D1, D3, D4, D6, D9): the target a
//! release lands on, the position it shows, the four causes that end a drag with
//! no drop, and the autoscroll a pointer resting near an edge arms. The machine
//! holds no signal and no window, so each test builds the facts, drives the
//! machine, and asserts the drops the source level received and the deadlines the
//! [`RecordingClock`] holds.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use super::{Drag, DragKind, DragPreview, DragSource, NoopRule, TargetFacts};
use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::intent::{GuiListDrop, GuiRowAnchor};
use crate::window::clock::{RecordingClock, TimerId};
use crate::window::components::gesture::DragPoint;
use crate::window::components::list_drag::autoscroll::AUTOSCROLL_TICK;
use crate::window::components::list_drag::resolve::{
    DropAccepts, DropKind, ListBox, RowBox, RowBoxes,
};

/// The Queue's list instance: the drop target every test below drags over.
fn queue() -> GuiListId {
    GuiListId::new("queue")
}

/// The Library list's instance: the `Enqueue` drags' source.
fn library() -> GuiListId {
    GuiListId::new("library")
}

/// The press point, over the Queue's box.
const PRESS: DragPoint = DragPoint { x: 250.0, y: 120.0 };

/// A second press, the new press that ends the first drag.
const SECOND_PRESS: DragPoint = DragPoint { x: 260.0, y: 130.0 };

/// A point over another panel: outside every target's box.
const OUTSIDE: DragPoint = DragPoint { x: 50.0, y: 50.0 };

/// The point naming the edge above the first row, in content y 0.
const BEFORE_FIRST: DragPoint = DragPoint { x: 250.0, y: 100.0 };

/// The point naming the edge above the third row, in content y 70.
const BEFORE_THIRD: DragPoint = DragPoint { x: 250.0, y: 170.0 };

/// The point naming the edge above the second row, in content y 40.
const BEFORE_SECOND: DragPoint = DragPoint { x: 250.0, y: 140.0 };

/// The drops one drag's source level received.
type Log = Rc<RefCell<Vec<GuiListDrop>>>;

/// The drops `log` recorded, in send order.
fn drops(log: &Log) -> Vec<GuiListDrop> {
    log.borrow().clone()
}

/// Three rows `a`, `b`, and `c`, each 40 px tall and naming its own key.
fn boxes() -> RowBoxes {
    [("a", 0.0), ("b", 40.0), ("c", 80.0)]
        .into_iter()
        .map(|(key, top)| {
            let key = GuiRowKey::new(key);
            RowBox::new(key.clone(), top, 40.0, Some(key))
        })
        .collect::<Vec<_>>()
        .into()
}

/// The Queue's drop target: positions between rows, taking an `Enqueue` drag and
/// its own list's `Reorder` drag.
fn queue_target() -> TargetFacts {
    TargetFacts {
        list: queue(),
        kind: DropKind::Between,
        accepts: DropAccepts::EnqueueAndSelf,
        viewport: ListBox::new(200.0, 100.0, 300.0, 400.0),
        scroll_top: 0.0,
        boxes: boxes(),
        noop: None,
    }
}

/// A drag of `list`'s rows that records every drop it sends.
fn source(list: GuiListId, kind: DragKind, rows: &[&str], log: &Log) -> DragSource {
    let recorded = Rc::clone(log);
    DragSource {
        list,
        rows: rows.iter().map(|key| GuiRowKey::new(*key)).collect(),
        kind,
        preview: DragPreview {
            art: None,
            title: "Track".to_owned(),
            subtitle: None,
            more: rows.len() - 1,
        },
        grab: DragPoint { x: 12.0, y: 8.0 },
        on_drop: Rc::new(move |drop| recorded.borrow_mut().push(drop)),
    }
}

/// Contract (task 6.2, spec "A release away from the drop target cancels the
/// drag"): a release while the pointer names no target sends nothing, so a drag
/// released over another panel adds nothing to any queue.
#[test]
fn a_release_outside_every_target_sends_nothing() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
        &clock,
    );

    drag.pointer_move(OUTSIDE, &[queue_target()], &clock);
    drag.pointer_up(OUTSIDE, &clock);

    assert!(drag.hover().is_none(), "no target shows no position");
    assert!(drops(&log).is_empty(), "no target sends nothing");
}

/// Contract (task 6.2, design D4, D5): a release over the Queue's target sends
/// one drop naming the Queue and the position the drag showed, so the drop lands
/// where the line showed.
#[test]
fn a_release_over_the_queue_sends_one_drop_at_the_shown_position() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
        &clock,
    );

    drag.pointer_move(BEFORE_THIRD, &[queue_target()], &clock);
    let shown = drag.hover().cloned().expect("the Queue shows a position");
    drag.pointer_up(BEFORE_THIRD, &clock);

    assert_eq!(shown.anchor, GuiRowAnchor::Before(GuiRowKey::new("c")));
    assert_eq!(
        drops(&log),
        vec![GuiListDrop {
            target: queue(),
            anchor: GuiRowAnchor::Before(GuiRowKey::new("c")),
        }],
        "one drop names the target and the position the line showed"
    );
    assert!(
        drag.preview().is_none(),
        "the release takes the drag's card away"
    );
}

/// Contract (task 6.2, design D4): a Queue row's reorder dropped over the Queue
/// names the Queue itself, the drag's own list, so the level turns the drop into
/// its own reorder.
#[test]
fn a_reorder_dropped_over_its_own_list_names_that_list() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(queue(), DragKind::Reorder, &["b"], &log),
        &clock,
    );

    drag.pointer_move(BEFORE_FIRST, &[queue_target()], &clock);
    drag.pointer_up(BEFORE_FIRST, &clock);

    assert_eq!(
        drops(&log),
        vec![GuiListDrop {
            target: queue(),
            anchor: GuiRowAnchor::Before(GuiRowKey::new("a")),
        }],
        "the drop names the source's own list"
    );
}

/// Contract (task 6.2, design D6): a position at which the drop leaves the order
/// unchanged shows nothing, and a release there sends no edit.
#[test]
fn a_no_op_position_sends_nothing() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(queue(), DragKind::Reorder, &["b"], &log),
        &clock,
    );

    drag.pointer_move(BEFORE_SECOND, &[queue_target()], &clock);
    drag.pointer_up(BEFORE_SECOND, &clock);

    assert!(
        drag.hover().is_none(),
        "the position above the dragged row shows nothing"
    );
    assert!(drops(&log).is_empty(), "a no-op position sends no edit");
}

/// Contract (task 6.2, design D1, spec "Esc cancels"): Esc ends the drag with no
/// effect — the gesture reports the cancel, which the session records — so a
/// release after it sends nothing.
#[test]
fn an_escape_leaves_the_drag_with_no_drop() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
        &clock,
    );
    drag.pointer_move(BEFORE_THIRD, &[queue_target()], &clock);

    drag.cancel(&clock);
    drag.pointer_up(BEFORE_THIRD, &clock);

    assert!(drag.hover().is_none(), "the cancel clears the position");
    assert!(drops(&log).is_empty(), "a cancelled drag drops nothing");
}

/// Contract (task 6.2, design D1): a new press cancels the drag already armed,
/// so the drag it ends sends nothing and the new one carries its own payload.
#[test]
fn a_new_press_leaves_the_previous_drag_with_no_drop() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["first"], &log),
        &clock,
    );
    drag.pointer_move(BEFORE_THIRD, &[queue_target()], &clock);

    drag.arm(
        SECOND_PRESS,
        source(library(), DragKind::Enqueue, &["second"], &log),
        &clock,
    );
    drag.pointer_up(SECOND_PRESS, &clock);

    assert!(drag.hover().is_none(), "the new press shows no position");
    assert!(drops(&log).is_empty(), "the armed-over drag sends nothing");
}

/// Contract (task 6.2, design D4): a `SelfOnly` target takes only its own list's
/// reorder, so a Library row released over it sends nothing.
#[test]
fn a_self_only_target_takes_no_enqueue_drag() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
        &clock,
    );
    let snaps = TargetFacts {
        list: GuiListId::new("snapcast"),
        kind: DropKind::Onto,
        accepts: DropAccepts::SelfOnly,
        ..queue_target()
    };

    drag.pointer_move(BEFORE_THIRD, &[snaps], &clock);
    drag.pointer_up(BEFORE_THIRD, &clock);

    assert!(drag.hover().is_none(), "the target takes the drag nowhere");
    assert!(drops(&log).is_empty(), "an unaccepted drag sends nothing");
}

/// Contract (task 6.2, design D4, D6): an `Onto` target's own no-op rule decides
/// whether its group is a target, so a drop the level would not move shows
/// nothing and sends nothing.
#[test]
fn an_onto_targets_own_rule_hides_the_group_it_cannot_move() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(queue(), DragKind::Reorder, &["b"], &log),
        &clock,
    );
    let kitchen = TargetFacts {
        kind: DropKind::Onto,
        noop: Some(NoopRule::new(|_rows, anchor| {
            anchor == &GuiRowAnchor::Onto(GuiRowKey::new("b"))
        })),
        ..queue_target()
    };

    drag.pointer_move(BEFORE_THIRD, &[kitchen], &clock);
    drag.pointer_up(BEFORE_THIRD, &clock);

    assert!(
        drag.hover().is_none(),
        "the level's rule says the group does not take the drop"
    );
    assert!(drops(&log).is_empty(), "a refused group sends nothing");
}

/// The point ten pixels into the bottom edge band of the autoscroll tests'
/// viewport: a depth of `0.6` of its 25 px band, so one step moves 8.64 px.
const IN_BOTTOM_BAND: DragPoint = DragPoint { x: 250.0, y: 190.0 };

/// The point on the bottom edge of that viewport: the whole step.
const AT_BOTTOM_EDGE: DragPoint = DragPoint { x: 250.0, y: 200.0 };

/// One step at the depth of [`IN_BOTTOM_BAND`]: `24 px × 0.6²`.
const ONE_STEP: f32 = 8.64;

/// Six rows `a` to `f`, each 40 px tall: 240 px of content, more than the
/// autoscroll tests' 100 px viewport shows, so a step has range to move through.
fn tall_boxes() -> RowBoxes {
    [
        ("a", 0.0),
        ("b", 40.0),
        ("c", 80.0),
        ("d", 120.0),
        ("e", 160.0),
        ("f", 200.0),
    ]
    .into_iter()
    .map(|(key, top)| {
        let key = GuiRowKey::new(key);
        RowBox::new(key.clone(), top, 40.0, Some(key))
    })
    .collect::<Vec<_>>()
    .into()
}

/// The Queue's target over `boxes` in a 100 px viewport, scrolled to `top`: the
/// box is 100 px tall from y 100, so its edge band is the 25 px nearest each edge.
fn scrolled_target(boxes: RowBoxes, top: f32) -> TargetFacts {
    TargetFacts {
        viewport: ListBox::new(200.0, 100.0, 300.0, 100.0),
        scroll_top: top,
        boxes,
        ..queue_target()
    }
}

/// The id the clock fires for the tick the machine armed (design D9): the test
/// drives the deadline queue itself, so nothing waits.
fn fire(clock: &RecordingClock) -> TimerId {
    let due = clock.fire_due(Instant::now() + AUTOSCROLL_TICK);
    due.first().copied().expect("the tick is armed")
}

/// Contract (task 6.4, design D9, spec "The Queue scrolls while a drag rests near
/// its edge"): each fired tick moves the list one step toward the edge the
/// pointer rests near, arms the next tick, and resolves the position again at the
/// pointer's last point, so the insertion line follows the rows under it.
#[test]
fn a_pointer_in_the_bottom_band_scrolls_a_step_per_tick() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
        &clock,
    );
    drag.pointer_move(
        IN_BOTTOM_BAND,
        &[scrolled_target(tall_boxes(), 0.0)],
        &clock,
    );
    let shown = drag.hover().cloned().expect("the Queue shows a position");

    let first = drag
        .autoscroll_tick(fire(&clock), &clock, &[scrolled_target(tall_boxes(), 0.0)])
        .expect("the tick moves the list");
    let armed = clock.pending();
    let second = drag
        .autoscroll_tick(
            fire(&clock),
            &clock,
            &[scrolled_target(tall_boxes(), first.top)],
        )
        .expect("the next tick moves the list again");
    let moved = drag.hover().cloned().expect("the Queue shows a position");

    assert_eq!(shown.anchor, GuiRowAnchor::Before(GuiRowKey::new("c")));
    assert!(
        (first.top - ONE_STEP).abs() < 0.01,
        "the tick moves one step toward the bottom edge, was {}",
        first.top
    );
    assert_eq!(armed, 1, "the tick arms the next one");
    assert!(
        (second.top - 2.0 * ONE_STEP).abs() < 0.01,
        "each fired tick moves one more step, was {}",
        second.top
    );
    assert_eq!(
        moved.anchor,
        GuiRowAnchor::Before(GuiRowKey::new("d")),
        "the position follows the rows under the pointer"
    );
}

/// Contract (task 6.4, design D9, spec "The scroll stops at the end"): the step
/// that reaches the list's last row writes the held end, and the tick after it
/// changes nothing, so it writes nothing and arms none. A pointer that stays in
/// the band scrolls no further.
#[test]
fn the_scroll_stops_at_the_end_of_the_list() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
        &clock,
    );
    drag.pointer_move(AT_BOTTOM_EDGE, &[scrolled_target(boxes(), 0.0)], &clock);

    let end = drag
        .autoscroll_tick(fire(&clock), &clock, &[scrolled_target(boxes(), 0.0)])
        .expect("the tick moves the list");
    let settled = drag.hover().cloned().expect("the Queue shows a position");
    let further = drag.autoscroll_tick(fire(&clock), &clock, &[scrolled_target(boxes(), end.top)]);

    assert!(
        (end.top - 20.0).abs() < 0.01,
        "the step stops at 120 px of content less the 100 px viewport, was {}",
        end.top
    );
    assert!(
        further.is_none(),
        "a tick that changes nothing at the end writes nothing"
    );
    assert_eq!(clock.pending(), 0, "and it arms none, so the scroll stops");
    assert_eq!(
        settled.anchor,
        GuiRowAnchor::After(GuiRowKey::new("c")),
        "the position rests at the list's last row"
    );
}

/// Contract (task 6.4, design D9): the release that drops the drag cancels the
/// pending tick, so no list moves after the drop. The clock's own contract makes
/// a cancelled timer send nothing at its deadline, so the fired set is empty.
#[test]
fn a_drop_leaves_no_pending_autoscroll() {
    let log = Log::default();
    let clock = RecordingClock::new();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
        &clock,
    );
    drag.pointer_move(
        IN_BOTTOM_BAND,
        &[scrolled_target(tall_boxes(), 0.0)],
        &clock,
    );
    let armed = clock.pending();

    drag.pointer_up(IN_BOTTOM_BAND, &clock);
    let after_drop = clock.fire_due(Instant::now() + AUTOSCROLL_TICK);

    assert_eq!(armed, 1, "the band arms one tick");
    assert!(after_drop.is_empty(), "the drop leaves no tick to fire");
    assert_eq!(drops(&log).len(), 1, "the release is the drag's own drop");
}
