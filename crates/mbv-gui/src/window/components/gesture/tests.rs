//! The drag gesture's state machine (design D9): the threshold that decides a
//! press is a drag, the release that ends it, and the three ways it is
//! cancelled. The store's signals and callbacks need a scope, so the root
//! builds them and hands them over; the tests then drive the store directly.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus_native::prelude::*;
use rstest::rstest;

use super::{DRAG_START_PX, DragGesture, DragHandlers, DragPoint};
use crate::bridge::keys::{DomKey, DomModifiers};

/// The press's origin, in the window's logical points.
const ORIGIN: DragPoint = DragPoint { x: 100.0, y: 50.0 };

/// The point `dx` and `dy` away from the press's origin.
fn at(dx: f32, dy: f32) -> DragPoint {
    DragPoint {
        x: ORIGIN.x + dx,
        y: ORIGIN.y + dy,
    }
}

/// A bare Esc as the DOM names it.
fn escape_key() -> DomKey {
    DomKey {
        key: "Escape".to_owned(),
        code: "Escape".to_owned(),
        meta_key: false,
        repeat: false,
        modifiers: DomModifiers::default(),
    }
}

/// What one drag reported, in order: each motion's point, the drop's point,
/// and the count of cancels.
#[derive(Default)]
struct Reported {
    moves: Vec<DragPoint>,
    drops: Vec<DragPoint>,
    cancels: usize,
}

type Log = Rc<RefCell<Reported>>;

/// The root's props: the log travels in, and the built store travels out
/// through the handle.
#[derive(Clone)]
struct HostProps {
    log: Log,
    handle: Rc<RefCell<Option<(DragGesture, DragHandlers)>>>,
}

/// The root: it builds the store in its scope, where the signals and the
/// callbacks find their owner, and hands it to the test.
fn host(props: HostProps) -> Element {
    let HostProps { log, handle } = props;
    let built = use_hook(move || {
        let moved = {
            let log = Rc::clone(&log);
            Callback::new(move |at: DragPoint| log.borrow_mut().moves.push(at))
        };
        let dropped = {
            let log = Rc::clone(&log);
            Callback::new(move |at: DragPoint| log.borrow_mut().drops.push(at))
        };
        let cancelled = {
            let log = Rc::clone(&log);
            Callback::new(move |()| log.borrow_mut().cancels += 1)
        };
        (
            DragGesture::new(),
            DragHandlers::new(moved, dropped, cancelled),
        )
    });
    handle.borrow_mut().replace(built);
    rsx! {}
}

/// One test's store, the handlers its drags report to, and the log they write.
struct Fixture {
    gesture: DragGesture,
    handlers: DragHandlers,
    log: Log,
    /// The root's scope, which owns the store's signals and callbacks.
    _vdom: VirtualDom,
}

impl Fixture {
    /// Arm a drag at [`ORIGIN`], as a row's press does.
    fn arm(&mut self) {
        self.gesture.arm(ORIGIN, self.handlers.clone());
    }

    /// The window's `pointermove` at the point `dx` and `dy` from the origin.
    fn move_by(&mut self, dx: f32, dy: f32) {
        self.gesture.pointer_move(at(dx, dy));
    }

    /// The window's `pointerup` at the point `dx` and `dy` from the origin.
    fn release_by(&mut self, dx: f32, dy: f32) {
        self.gesture.pointer_up(at(dx, dy));
    }

    /// The window's keydown with a bare Esc; whether the drag consumed it.
    fn escape(&mut self) -> bool {
        self.gesture.escape(&escape_key())
    }

    /// Cancel the drag the way `cause` names; whether that consumed the input.
    fn cancel_by(&mut self, cause: Cause) -> bool {
        match cause {
            Cause::NewPress => {
                self.arm();
                false
            }
            Cause::Leave => {
                self.gesture.pointer_leave();
                false
            }
            Cause::Escape => self.escape(),
        }
    }

    fn moves(&self) -> Vec<DragPoint> {
        self.log.borrow().moves.clone()
    }

    fn drops(&self) -> Vec<DragPoint> {
        self.log.borrow().drops.clone()
    }

    fn cancels(&self) -> usize {
        self.log.borrow().cancels
    }
}

/// A store built by a mounted root.
fn built() -> Fixture {
    let log: Log = Rc::new(RefCell::new(Reported::default()));
    let handle: Rc<RefCell<Option<(DragGesture, DragHandlers)>>> = Rc::new(RefCell::new(None));
    let mut vdom = VirtualDom::new_with_props(
        host,
        HostProps {
            log: Rc::clone(&log),
            handle: Rc::clone(&handle),
        },
    );
    vdom.rebuild_in_place();
    let (gesture, handlers) = handle
        .borrow_mut()
        .take()
        .expect("the root handed the store over");
    Fixture {
        gesture,
        handlers,
        log,
        _vdom: vdom,
    }
}

/// The threshold decides the press's kind: motion short of it reports nothing
/// and leaves Esc to the window's router, and motion past it starts the drag
/// and reports the motion.
#[test]
fn a_motion_past_the_threshold_starts_the_drag() {
    let mut fixture = built();
    fixture.arm();

    fixture.move_by(DRAG_START_PX - 1.0, 0.0);
    assert!(
        !fixture.gesture.started(),
        "a press within the threshold is still a click"
    );
    assert!(
        fixture.moves().is_empty(),
        "a motion short of the threshold reports nothing"
    );
    assert!(
        !fixture.escape(),
        "Esc with no started drag reaches the router"
    );

    fixture.move_by(DRAG_START_PX, 0.0);
    assert!(
        fixture.gesture.started(),
        "motion past the threshold starts the drag"
    );
    assert_eq!(
        fixture.moves(),
        vec![at(DRAG_START_PX, 0.0)],
        "the starting motion is reported at its point"
    );
}

/// The release ends the armed drag: a started drag reports its drop and takes
/// the release's click, and a press that never started drops nothing.
#[test]
fn the_release_ends_the_drag() {
    let mut click = built();
    click.arm();
    click.release_by(1.0, 1.0);
    assert!(click.drops().is_empty(), "a click's release drops nothing");
    assert!(
        !click.gesture.took_release(),
        "a click's release takes no click"
    );

    let mut drag = built();
    drag.arm();
    drag.move_by(DRAG_START_PX, 0.0);
    drag.release_by(4.0, 6.0);
    assert_eq!(
        drag.drops(),
        vec![at(4.0, 6.0)],
        "the drop lands at the release"
    );
    assert!(!drag.gesture.started(), "the release leaves no drag armed");
    assert!(
        drag.gesture.took_release(),
        "the release that dropped a started drag is the drag's"
    );
}

/// The cancel causes: a new press, the pointer leaving the window, and Esc.
/// Each ends a started drag with exactly one cancel and no drop, and only Esc
/// is consumed.
#[rstest]
#[case::new_press(Cause::NewPress)]
#[case::leave(Cause::Leave)]
#[case::escape(Cause::Escape)]
fn a_cancel_cause_ends_the_started_drag(#[case] cause: Cause) {
    let mut fixture = built();
    fixture.arm();
    fixture.move_by(DRAG_START_PX, 0.0);

    let consumed = fixture.cancel_by(cause);

    assert_eq!(fixture.cancels(), 1, "a started drag reports one cancel");
    assert!(!fixture.gesture.started(), "the drag is gone");
    assert!(fixture.drops().is_empty(), "a cancel drops nothing");
    assert_eq!(
        consumed,
        matches!(cause, Cause::Escape),
        "only Esc is consumed"
    );
}

/// The ways a started drag ends with no effect.
#[derive(Debug, Clone, Copy)]
enum Cause {
    /// A new press arms a new drag and cancels the armed one.
    NewPress,
    /// The pointer left the window.
    Leave,
    /// A bare Esc, before the window's keyboard router.
    Escape,
}
