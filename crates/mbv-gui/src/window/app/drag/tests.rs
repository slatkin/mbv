//! Headless tests of the window root's list drag (`gui-native-drag-and-drop`
//! design D2, D7): the cursor a started drag shows over the target under the
//! pointer, and the stale arm a release the root never receives leaves. The
//! render itself is the root's, which no test opens: the cursor choice is a pure
//! function, and the stale-arm test mounts the Queue list inside a host that
//! plays the root's part — it provides the window's gesture and session and
//! wires the root's own motion over the list, as `main#mbv-root` does.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_dom::UserAgentStylesheet;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::{cursor, cursor_style, motion};
use crate::bridge::frame::list::GuiListId;
use crate::bridge::frame::queue::{GuiMediaKind, GuiQueue, GuiQueueRow, GuiSemanticState};
use crate::bridge::intent::GuiListIntent;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::components::gesture::DragGesture;
use crate::window::components::list::QueueView;
use crate::window::components::list_drag::{DragKind, ListDragSession};
use crate::window::input::f32_from_f64;
use crate::window::list_states::ListStates;
use crate::window::playhead::{Playhead, Times};
use crate::window::sections::SectionRef;
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};

/// Contract (design D7): a started `Reorder` drag shows `grabbing` over its
/// own list's target, a started `Enqueue` drag shows `copy` over the Queue, a
/// pointer that names no target shows `no-drop`, and a drag that has not
/// started shows no cursor at all.
#[rstest]
#[case::no_started_drag(false, None, false, None)]
#[case::reorder_over_its_own_target(true, Some(DragKind::Reorder), true, Some("grabbing"))]
#[case::enqueue_over_the_queue(true, Some(DragKind::Enqueue), true, Some("copy"))]
#[case::no_target(true, Some(DragKind::Reorder), false, Some("no-drop"))]
fn the_cursor_names_the_target_of_the_started_drag(
    #[case] started: bool,
    #[case] kind: Option<DragKind>,
    #[case] over_target: bool,
    #[case] expected: Option<&'static str>,
) {
    let style = expected.map_or_else(String::new, |value| format!("cursor: {value};"));

    assert_eq!(cursor(started, kind, over_target), expected);
    assert_eq!(
        cursor_style(started, kind, over_target),
        style,
        "the root's inline style carries the drag's cursor, and no declaration otherwise"
    );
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

/// The queue the mounted list paints: three item rows, the first one marked so a
/// press on it is that row's move (the drag box keeps every unselected row).
fn queue() -> GuiQueue {
    GuiQueue {
        rows: (1..=3).map(item).collect(),
        empty: false,
        cursor: None,
        marks: vec![1],
        active: None,
    }
}

/// The list's id in the mounted test.
fn list_id() -> GuiListId {
    GuiListId::new("queue-root-drag")
}

/// The fixture CSS: the utilities the queue tree lays out with, and the hover
/// controls' placement from `assets/app.css` shown at rest.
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
    "main { display: block; width: 400px; height: 400px; }",
);

/// The window's drag handles the host builds, which the test reads back.
#[derive(Clone)]
struct Handles {
    gesture: Rc<RefCell<Option<DragGesture>>>,
    session: Rc<RefCell<Option<ListDragSession>>>,
}

/// The host's props: the handles it hands back.
#[derive(Clone)]
struct HostProps {
    handles: Handles,
}

/// The host that plays the window root's part: it builds the gesture and the
/// session in its scope, where their signals find their owner, provides the
/// contexts the Queue list reads, and wires the root's own motion over the list
/// — the guard a stale arm meets.
fn host(props: HostProps) -> Element {
    let HostProps { handles } = props;
    provide_context(use_hook(ListStates::new));
    let gesture = use_hook(DragGesture::new);
    provide_context(gesture);
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let session = use_hook(|| ListDragSession::new(Some(gesture), Arc::clone(&clock)));
    provide_context(session.clone());
    handles.gesture.borrow_mut().replace(gesture);
    handles.session.borrow_mut().replace(session.clone());
    let times: Arc<dyn Times> = Arc::new(FixedTimes);
    provide_context(use_hook(move || Playhead::new(clock, times)));
    let send = use_callback(|_intent: GuiListIntent| {});
    let mut mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let moved = session;
    rsx! {
        main {
            "data-root": "",
            onmounted: move |event: Event<MountedData>| mounted.set(Some(event)),
            // The root's motion (design D2): the motion that crosses the
            // threshold captures the pointer on this element, and a motion with
            // no primary button held ends the arm it finds stale.
            onpointermove: move |event: PointerEvent| {
                motion(moved.clone(), gesture, mounted.cloned(), &event);
            },
            QueueView { queue: SectionRef::new(queue()), id: list_id(), send }
        }
    }
}

/// A mounted Queue list inside the root's part, over a laid-out headless
/// document, with the window's drag handles.
struct MountedRoot {
    doc: DioxusDocument,
    gesture: DragGesture,
    session: ListDragSession,
}

/// The mounted root, laid out with the list's scroller measured.
fn mounted_root() -> MountedRoot {
    let handles = Handles {
        gesture: Rc::new(RefCell::new(None)),
        session: Rc::new(RefCell::new(None)),
    };
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            host,
            HostProps {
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
        .expect("the host handed the gesture over");
    let session = handles
        .session
        .borrow_mut()
        .take()
        .expect("the host handed the session over");
    MountedRoot {
        doc,
        gesture,
        session,
    }
}

impl MountedRoot {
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

    /// The release at `x`/`y`, with no button held.
    fn release(&mut self, x: f32, y: f32) {
        self.doc
            .handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
    }

    /// The pointer's hover motion to `x`/`y`, with no button held.
    fn hover(&mut self, x: f32, y: f32) {
        self.doc
            .handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
    }

    /// Let the pending renders, effects, and tasks land.
    fn settle(&mut self) {
        poll_until_idle(&mut self.doc);
    }
}

/// Regression (design D2): a release the root never receives leaves no live arm.
/// A press whose release lands where nothing sees it — a fast flick out of the
/// window before the drag threshold — would otherwise leave the session's arm
/// live, and the next ordinary hover motion over the list would start a drag
/// with no button held. The motion's stale-arm guard ends it.
///
/// This restores the test removed in 98a6940b0 with the per-list drag driver:
/// the guard moved from the list's own motion to the window root's, so the test
/// mounts the root's part over the list rather than the list's own handlers.
#[test]
fn a_hover_motion_after_a_missed_release_starts_no_drag() {
    let mut root = mounted_root();
    let rows = root.all("[data-list-row=\"root\"]");
    let (x, y) = root.centre(rows[0]);
    let (hover_x, hover_y) = root.centre(rows[2]);

    root.press(x, y);
    assert!(
        root.session.armed() && root.gesture.armed(),
        "the press arms the window's drag"
    );
    // The release lands outside the window, where nothing receives it: the arm
    // stays live, with no capture to end it.
    root.release(x, -50.0);
    assert!(root.session.armed(), "the missed release left the arm live");
    root.hover(hover_x, hover_y);
    root.settle();

    assert!(
        !root.gesture.armed() && !root.gesture.started() && !root.session.armed(),
        "the missed release left no live drag"
    );
}
