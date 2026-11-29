//! The drag gesture's state machine (design D9) and the Queue's pointer capture
//! (design D4): the threshold that decides a press is a drag, the release that
//! ends it, and the two ways it is cancelled. The store's signals and
//! callbacks need a scope, so the root builds them and hands them over; the
//! tests then drive the store directly. The two capture tests mount the Queue
//! list headlessly and dispatch real Blitz pointer events, so the crossing
//! motion captures the pointer on the list and a release outside the window
//! still reaches it.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_dom::UserAgentStylesheet;
use blitz_traits::events::{
    BlitzPointerEvent, BlitzPointerId, MouseEventButton, MouseEventButtons, Point, PointerCoords,
    PointerDetails, UiEvent,
};
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::{DRAG_START_PX, DragGesture, DragHandlers, DragPoint};
use crate::bridge::frame::list::{GuiListId, GuiRowActionId, GuiRowKey};
use crate::bridge::frame::queue::{GuiMediaKind, GuiQueue, GuiQueueRow, GuiSemanticState};
use crate::bridge::intent::{GuiListAct, GuiListIntent, GuiRowAnchor};
use crate::bridge::keys::{DomKey, DomModifiers};
use crate::window::clock::{Clock, RecordingClock};
use crate::window::components::list::QueueView;
use crate::window::input::f32_from_f64;
use crate::window::layout::LayoutEpoch;
use crate::window::list_states::ListStates;
use crate::window::playhead::{Playhead, Times};
use crate::window::sections::SectionRef;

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

    /// The capturing element's `pointermove` at the point `dx` and `dy` from
    /// the origin.
    fn move_by(&mut self, dx: f32, dy: f32) {
        self.gesture.pointer_move(at(dx, dy));
    }

    /// The capturing element's `pointerup` at the point `dx` and `dy` from the
    /// origin.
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

/// The cancel causes: a new press and Esc. Each ends a started drag with
/// exactly one cancel and no drop, and only Esc is consumed. A pointer that
/// leaves the window is no cause: the drag continues outside it.
#[rstest]
#[case::new_press(Cause::NewPress)]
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
    /// A bare Esc, before the window's keyboard router.
    Escape,
}

/// The wall clock the mounted list's playhead paints against.
struct FixedTimes;

impl Times for FixedTimes {
    fn now_ms(&self) -> f64 {
        0.0
    }

    fn wall_now_ms(&self) -> i64 {
        1_700_000_000_000
    }
}

/// One item row for `slot`.
fn item(slot: u64) -> GuiQueueRow {
    GuiQueueRow::Item {
        slot,
        ordinal: usize::try_from(slot).unwrap_or(0),
        primary: format!("Track {slot}"),
        secondary: None,
        trailing: None,
        duration: Some("3:12".to_owned()),
        kind: GuiMediaKind::Media,
        state: GuiSemanticState::Ordinary,
    }
}

/// The queue the mounted list paints: three item rows.
fn queue() -> GuiQueue {
    GuiQueue {
        rows: vec![item(1), item(2), item(3)],
        empty: false,
        cursor: None,
        marks: Vec::new(),
        active: None,
    }
}

/// The list's id in the capture tests.
fn list_id() -> GuiListId {
    GuiListId::new("queue-drag")
}

/// The fixture CSS: the utilities the queue tree lays out with, and the hover
/// controls' placement from `assets/app.css` shown at rest, so a test can press
/// one without a hover pass.
const FIXTURE_CSS: &str = concat!(
    ".flex { display: flex; }",
    ".flex-col { flex-direction: column; }",
    ".flex-1 { flex: 1 1 0%; }",
    ".min-h-0 { min-height: 0; }",
    ".min-w-0 { min-width: 0; }",
    ".items-center { align-items: center; }",
    ".justify-center { justify-content: center; }",
    ".shrink-0 { flex-shrink: 0; }",
    ".w-full { width: 100%; }",
    ".h-full { height: 100%; }",
    ".overflow-hidden { overflow: hidden; }",
    ".relative { position: relative; }",
    ".text-right { text-align: right; }",
    ".row-hover-host { position: relative; }",
    ".row-hover-actions { display: flex; position: absolute; top: 0; right: 0; bottom: 0; z-index: 1; align-items: center; }",
    "[data-row-action] { width: 24px; height: 24px; }",
    "button { padding: 0; border: 0; }",
);

/// The mounted list's props: the frame it paints, the acts it sends, and the
/// handle the window's drag store travels out through.
#[derive(Clone)]
struct ListProps {
    queue: GuiQueue,
    sent: Rc<RefCell<Vec<GuiListIntent>>>,
    handle: Rc<RefCell<Option<DragGesture>>>,
}

/// The mounted list: the contexts a Queue list reads, and the list itself.
fn list_app(props: ListProps) -> Element {
    let ListProps {
        queue,
        sent,
        handle,
    } = props;
    provide_context(use_hook(ListStates::new));
    provide_context(use_hook(LayoutEpoch::new));
    let gesture = use_hook(DragGesture::new);
    provide_context(gesture);
    handle.borrow_mut().replace(gesture);
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let times: Arc<dyn Times> = Arc::new(FixedTimes);
    provide_context(use_hook(move || Playhead::new(clock, times)));
    let send = use_callback(move |intent: GuiListIntent| sent.borrow_mut().push(intent));
    rsx! {
        QueueView { queue: SectionRef::new(queue), id: list_id(), send }
    }
}

/// A mounted Queue list over a laid-out headless document, with the acts it
/// sent and the window's drag store it drives.
struct DragList {
    doc: DioxusDocument,
    sent: Rc<RefCell<Vec<GuiListIntent>>>,
    gesture: DragGesture,
}

/// The pointer event the shell builds for `x`/`y` in client coordinates, with
/// the button `buttons` says is held.
fn pointer(kind: BlitzPointerKind, x: f32, y: f32, buttons: MouseEventButtons) -> UiEvent {
    let coords = PointerCoords {
        page_x: x,
        page_y: y,
        screen_x: x,
        screen_y: y,
        client_x: x,
        client_y: y,
    };
    let event = BlitzPointerEvent {
        id: BlitzPointerId::mouse(),
        is_primary: true,
        coords,
        button: MouseEventButton::Main,
        buttons,
        mods: Modifiers::default(),
        details: PointerDetails::default(),
        element: Point::default(),
        active_pointers: Arc::default(),
    };
    match kind {
        BlitzPointerKind::Move => UiEvent::PointerMove(event),
        BlitzPointerKind::Down => UiEvent::PointerDown(event),
        BlitzPointerKind::Up => UiEvent::PointerUp(event),
    }
}

/// The pointer kind one step of a press carries.
#[derive(Clone, Copy)]
enum BlitzPointerKind {
    Move,
    Down,
    Up,
}

/// Poll the document until its pending renders and effects have landed (a
/// fixed poll count with a tripwire: never an unbounded wait).
fn poll_until_idle(doc: &mut DioxusDocument) {
    for _ in 0..8 {
        if !doc.poll(None) {
            return;
        }
    }
    panic!("document did not become idle");
}

/// The mounted list, laid out with its scroller measured.
fn built_list() -> DragList {
    let sent: Rc<RefCell<Vec<GuiListIntent>>> = Rc::new(RefCell::new(Vec::new()));
    let handle: Rc<RefCell<Option<DragGesture>>> = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            list_app,
            ListProps {
                queue: queue(),
                sent: Rc::clone(&sent),
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(400, 400, 1.0, ColorScheme::Light)),
            ua_stylesheets: vec![
                UserAgentStylesheet::default_sheet(),
                UserAgentStylesheet::parse(FIXTURE_CSS),
            ],
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    let gesture = handle
        .borrow_mut()
        .take()
        .expect("the list handed the drag store over");
    DragList { doc, sent, gesture }
}

impl DragList {
    /// The node ids the selector names, in tree order.
    fn all(&self, selector: &str) -> Vec<blitz_dom::NodeId> {
        self.doc
            .inner()
            .query_selector_all(selector)
            .expect("the selector is valid")
            .into_iter()
            .collect()
    }

    /// The node's client rectangle.
    fn rect(&self, node: blitz_dom::NodeId) -> (f32, f32, f32, f32) {
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(node)
            .expect("the node is laid out");
        (
            f32_from_f64(rect.x),
            f32_from_f64(rect.y),
            f32_from_f64(rect.width),
            f32_from_f64(rect.height),
        )
    }

    /// The point at the centre of the node's box.
    fn centre(&self, node: blitz_dom::NodeId) -> (f32, f32) {
        let (x, y, width, height) = self.rect(node);
        (x + width / 2.0, y + height / 2.0)
    }

    /// The pointer's hover motion to `x`/`y`, with no button held.
    fn move_to(&mut self, x: f32, y: f32) {
        self.doc.handle_ui_event(pointer(
            BlitzPointerKind::Move,
            x,
            y,
            MouseEventButtons::None,
        ));
    }

    /// The pointer's motion to `x`/`y` with the primary button held.
    fn drag_to(&mut self, x: f32, y: f32) {
        self.doc.handle_ui_event(pointer(
            BlitzPointerKind::Move,
            x,
            y,
            MouseEventButtons::Primary,
        ));
    }

    /// The press at `x`/`y`.
    fn press(&mut self, x: f32, y: f32) {
        self.doc.handle_ui_event(pointer(
            BlitzPointerKind::Down,
            x,
            y,
            MouseEventButtons::Primary,
        ));
    }

    /// The release at `x`/`y`.
    fn release(&mut self, x: f32, y: f32) {
        self.doc
            .handle_ui_event(pointer(BlitzPointerKind::Up, x, y, MouseEventButtons::None));
    }

    /// Let the pending renders, effects, and tasks land.
    fn settle(&mut self) {
        poll_until_idle(&mut self.doc);
    }

    /// The reorder acts the list sent.
    fn reorders(&self) -> Vec<GuiListAct> {
        self.sent
            .borrow()
            .iter()
            .filter(|intent| matches!(intent.act, GuiListAct::Reorder(..)))
            .map(|intent| intent.act.clone())
            .collect()
    }

    /// The row actions the list sent.
    fn row_actions(&self) -> Vec<GuiListAct> {
        self.sent
            .borrow()
            .iter()
            .filter(|intent| matches!(intent.act, GuiListAct::RowAction(..)))
            .map(|intent| intent.act.clone())
            .collect()
    }
}

/// Contract (spec "A Queue row drag ends outside the window"): a row drag whose
/// pointer leaves the window keeps the insertion point the drag last showed, and
/// the release outside the window drops there. The pointer capture the crossing
/// motion takes is what keeps the outside motion and the release reaching the
/// list.
#[test]
fn a_row_drag_that_ends_outside_the_window_drops_at_the_last_insertion_point() {
    let mut list = built_list();
    let rows = list.all("[data-list-row=\"root\"]");
    let (x, y) = list.centre(rows[0]);
    let (_, second_top, _, second_height) = list.rect(rows[1]);
    let insertion = second_top + second_height - 1.0;

    list.press(x, y);
    list.drag_to(x, insertion);
    list.drag_to(x, -50.0);
    list.release(x, -50.0);
    list.settle();

    assert_eq!(
        list.reorders(),
        vec![GuiListAct::Reorder(
            GuiRowKey::new("1"),
            GuiRowAnchor::After(GuiRowKey::new("2")),
        )],
        "the one drop names the dragged slot and the insertion point it last showed"
    );
}

/// Contract (design D4): a press on a row's play control arms the drag and
/// captures nothing, so the click with no motion still reaches the control.
#[test]
fn a_click_on_the_row_play_control_reaches_it() {
    let mut list = built_list();
    let play = list.all("[data-row-action=\"play\"]")[0];
    let (x, y) = list.centre(play);

    list.move_to(x, y);
    list.press(x, y);
    list.release(x, y);
    list.settle();

    assert_eq!(
        list.row_actions(),
        vec![GuiListAct::RowAction(
            GuiRowKey::new("1"),
            GuiRowActionId::Play,
        )],
        "the play control receives its click"
    );
}

/// Contract (design D4): a release the list never receives leaves no live
/// arm. A press whose release lands where the list sees nothing (a fast flick
/// out of the list before the drag threshold, or a release before the capture)
/// would otherwise leave the arm live, and the next ordinary hover motion over
/// the list would start a drag with no button held.
#[test]
fn a_hover_motion_after_a_missed_release_starts_no_drag() {
    let mut list = built_list();
    let rows = list.all("[data-list-row=\"root\"]");
    let (x, y) = list.centre(rows[0]);
    let (hover_x, hover_y) = list.centre(rows[2]);

    list.press(x, y);
    list.release(x, -50.0);
    list.move_to(hover_x, hover_y);

    assert!(
        !list.gesture.armed() && !list.gesture.started(),
        "the missed release left no live drag"
    );
}
