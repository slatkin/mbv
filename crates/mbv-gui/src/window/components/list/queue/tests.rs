//! QUEUE's drag source in a headless document (design D3): the level is a
//! `Reorder` source, so a plain primary press on a marked row arms the window's
//! drag with every marked row in queue order, and a press with Ctrl held arms
//! none — it is the row's own toggle. The tests mount the level over a laid-out
//! document and dispatch real Blitz pointer events, so the press they send is the
//! press the window sees. No window opens, and nothing reaches the core.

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

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::frame::queue::{GuiMediaKind, GuiQueue, GuiQueueRow, GuiSemanticState};
use crate::bridge::intent::GuiListIntent;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::components::gesture::DragGesture;
use crate::window::components::list::QueueView;
use crate::window::components::list_drag::ListDragSession;
use crate::window::input::f32_from_f64;
use crate::window::list_states::ListStates;
use crate::window::playhead::{Playhead, Times};
use crate::window::sections::SectionRef;
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};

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

/// The queue the mounted list paints: five item rows, the second and the fifth
/// marked. The marks are listed in the reverse of the queue order, so only the
/// rows' own order can put them back.
fn queue() -> GuiQueue {
    GuiQueue {
        rows: (1..=5).map(item).collect(),
        empty: false,
        cursor: None,
        marks: vec![5, 2],
        active: None,
    }
}

/// The list's id in these tests.
fn list_id() -> GuiListId {
    GuiListId::new("queue-source")
}

/// The fixture CSS: the utilities the queue tree lays out with, and the hover
/// controls' placement from `assets/app.css` shown at rest, so a press lands on
/// the row's own box.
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

/// The window's drag handles the test reads back: the gesture the list arms and
/// the session it arms beside it.
#[derive(Clone)]
struct Handles {
    gesture: Rc<RefCell<Option<DragGesture>>>,
    session: Rc<RefCell<Option<ListDragSession>>>,
}

/// The mounted list's props: the frame it paints and the handles it travels out
/// through.
#[derive(Clone)]
struct ListProps {
    queue: GuiQueue,
    handles: Handles,
}

/// The mounted list: the contexts a Queue list reads — its list states, the
/// window's drag gesture and session, and its playhead — and the list itself.
fn list_app(props: ListProps) -> Element {
    let ListProps { queue, handles } = props;
    provide_context(use_hook(ListStates::new));
    let gesture = use_hook(DragGesture::new);
    provide_context(gesture);
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let session = use_hook(|| ListDragSession::new(Some(gesture), Arc::clone(&clock)));
    provide_context(session.clone());
    handles.gesture.borrow_mut().replace(gesture);
    handles.session.borrow_mut().replace(session);
    let times: Arc<dyn Times> = Arc::new(FixedTimes);
    provide_context(use_hook(move || Playhead::new(clock, times)));
    let send = use_callback(|_intent: GuiListIntent| {});
    rsx! {
        QueueView { queue: SectionRef::new(queue), id: list_id(), send }
    }
}

/// A mounted Queue list over a laid-out headless document, with the window's
/// drag handles it armed.
struct PaintedQueue {
    doc: DioxusDocument,
    gesture: DragGesture,
    session: ListDragSession,
}

/// The mounted list, laid out with its scroller measured.
fn painted_queue() -> PaintedQueue {
    let handles = Handles {
        gesture: Rc::new(RefCell::new(None)),
        session: Rc::new(RefCell::new(None)),
    };
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            list_app,
            ListProps {
                queue: queue(),
                handles: handles.clone(),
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
    let gesture = handles
        .gesture
        .borrow_mut()
        .take()
        .expect("the list handed the gesture over");
    let session = handles
        .session
        .borrow_mut()
        .take()
        .expect("the list handed the session over");
    PaintedQueue {
        doc,
        gesture,
        session,
    }
}

impl PaintedQueue {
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

    /// The primary press at `x`/`y`.
    fn press(&mut self, x: f32, y: f32) {
        self.doc
            .handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
    }

    /// The press at `x`/`y` with Ctrl held, as a toggle asks for.
    fn ctrl_press(&mut self, x: f32, y: f32) {
        self.doc.handle_ui_event(modified_press(x, y));
    }

    /// Let the pending renders and effects land.
    fn settle(&mut self) {
        poll_until_idle(&mut self.doc);
    }
}

/// A primary press at `x`/`y` with Ctrl held.
fn modified_press(x: f32, y: f32) -> UiEvent {
    let coords = PointerCoords {
        page_x: x,
        page_y: y,
        screen_x: x,
        screen_y: y,
        client_x: x,
        client_y: y,
    };
    UiEvent::PointerDown(BlitzPointerEvent {
        id: BlitzPointerId::mouse(),
        is_primary: true,
        coords,
        button: MouseEventButton::Main,
        buttons: MouseEventButtons::Primary,
        mods: Modifiers::CONTROL,
        details: PointerDetails::default(),
        element: Point::default(),
        active_pointers: Arc::default(),
    })
}

/// Contract (design D3, spec "A marked set is moved"): a plain primary press on
/// a marked Queue row arms the window's drag with every marked row, in queue
/// order — the frame's row order, not the order the marks were made in.
#[test]
fn a_press_on_a_marked_row_arms_a_drag_carrying_the_marked_rows() {
    let mut queue = painted_queue();
    let rows = queue.all("[data-list-row=\"root\"]");
    let (x, y) = queue.centre(rows[4]);

    queue.press(x, y);
    queue.settle();

    assert!(
        queue.session.armed() && queue.gesture.armed(),
        "the press arms the window's one drag, and its gesture with it"
    );
    assert_eq!(
        queue.session.carried(),
        Some(vec![GuiRowKey::new("2"), GuiRowKey::new("5")]),
        "the drag carries both marked rows, in queue order"
    );
}

/// Contract (design D3): a press with Ctrl held is the row's own toggle, never a
/// drag, so the marked set it would toggle is left to the row's press act.
#[test]
fn a_ctrl_press_arms_no_drag() {
    let mut queue = painted_queue();
    let rows = queue.all("[data-list-row=\"root\"]");
    let (x, y) = queue.centre(rows[4]);

    queue.ctrl_press(x, y);
    queue.settle();

    assert!(
        !queue.session.armed() && !queue.gesture.armed(),
        "a Ctrl press arms no drag, so the row keeps its toggle"
    );
    assert_eq!(queue.session.carried(), None, "no drag carries any row");
}
