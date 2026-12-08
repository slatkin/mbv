//! The list drag's state machine (design D1, D3, D4, D6): the target a release
//! lands on, the position it shows, and the four causes that end a drag with no
//! drop. The machine holds no signal and no window, so each test builds the
//! facts, drives the machine, and asserts the drops the source level received.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Drag, DragKind, DragPreview, DragSource, NoopRule, TargetFacts};
use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::intent::{GuiListDrop, GuiRowAnchor};
use crate::window::components::gesture::DragPoint;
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
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
    );

    drag.pointer_move(OUTSIDE, &[queue_target()]);
    drag.pointer_up(OUTSIDE);

    assert!(drag.hover().is_none(), "no target shows no position");
    assert!(drops(&log).is_empty(), "no target sends nothing");
}

/// Contract (task 6.2, design D4, D5): a release over the Queue's target sends
/// one drop naming the Queue and the position the drag showed, so the drop lands
/// where the line showed.
#[test]
fn a_release_over_the_queue_sends_one_drop_at_the_shown_position() {
    let log = Log::default();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
    );

    drag.pointer_move(BEFORE_THIRD, &[queue_target()]);
    let shown = drag.hover().cloned().expect("the Queue shows a position");
    drag.pointer_up(BEFORE_THIRD);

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
    let mut drag = Drag::new();
    drag.arm(PRESS, source(queue(), DragKind::Reorder, &["b"], &log));

    drag.pointer_move(BEFORE_FIRST, &[queue_target()]);
    drag.pointer_up(BEFORE_FIRST);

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
    let mut drag = Drag::new();
    drag.arm(PRESS, source(queue(), DragKind::Reorder, &["b"], &log));

    drag.pointer_move(BEFORE_SECOND, &[queue_target()]);
    drag.pointer_up(BEFORE_SECOND);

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
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
    );
    drag.pointer_move(BEFORE_THIRD, &[queue_target()]);

    drag.cancel();
    drag.pointer_up(BEFORE_THIRD);

    assert!(drag.hover().is_none(), "the cancel clears the position");
    assert!(drops(&log).is_empty(), "a cancelled drag drops nothing");
}

/// Contract (task 6.2, design D1): a new press cancels the drag already armed,
/// so the drag it ends sends nothing and the new one carries its own payload.
#[test]
fn a_new_press_leaves_the_previous_drag_with_no_drop() {
    let log = Log::default();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["first"], &log),
    );
    drag.pointer_move(BEFORE_THIRD, &[queue_target()]);

    drag.arm(
        SECOND_PRESS,
        source(library(), DragKind::Enqueue, &["second"], &log),
    );
    drag.pointer_up(SECOND_PRESS);

    assert!(drag.hover().is_none(), "the new press shows no position");
    assert!(drops(&log).is_empty(), "the armed-over drag sends nothing");
}

/// Contract (task 6.2, design D4): a `SelfOnly` target takes only its own list's
/// reorder, so a Library row released over it sends nothing.
#[test]
fn a_self_only_target_takes_no_enqueue_drag() {
    let log = Log::default();
    let mut drag = Drag::new();
    drag.arm(
        PRESS,
        source(library(), DragKind::Enqueue, &["album"], &log),
    );
    let snaps = TargetFacts {
        list: GuiListId::new("snapcast"),
        kind: DropKind::Onto,
        accepts: DropAccepts::SelfOnly,
        ..queue_target()
    };

    drag.pointer_move(BEFORE_THIRD, &[snaps]);
    drag.pointer_up(BEFORE_THIRD);

    assert!(drag.hover().is_none(), "the target takes the drag nowhere");
    assert!(drops(&log).is_empty(), "an unaccepted drag sends nothing");
}

/// Contract (task 6.2, design D4, D6): an `Onto` target's own no-op rule decides
/// whether its group is a target, so a drop the level would not move shows
/// nothing and sends nothing.
#[test]
fn an_onto_targets_own_rule_hides_the_group_it_cannot_move() {
    let log = Log::default();
    let mut drag = Drag::new();
    drag.arm(PRESS, source(queue(), DragKind::Reorder, &["b"], &log));
    let kitchen = TargetFacts {
        kind: DropKind::Onto,
        noop: Some(NoopRule::new(|_rows, anchor| {
            anchor == &GuiRowAnchor::Onto(GuiRowKey::new("b"))
        })),
        ..queue_target()
    };

    drag.pointer_move(BEFORE_THIRD, &[kitchen]);
    drag.pointer_up(BEFORE_THIRD);

    assert!(
        drag.hover().is_none(),
        "the level's rule says the group does not take the drop"
    );
    assert!(drops(&log).is_empty(), "a refused group sends nothing");
}
