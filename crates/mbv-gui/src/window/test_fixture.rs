//! The window's shared headless fixture: the Blitz pointer and wheel events the
//! shell builds, the poll loop that lets a mounted document's pending renders
//! and effects land, and the reader of a painted attribute's values. The tests
//! that drive a mounted tree share one copy of each, so no copy drifts from the
//! others.

use std::sync::{Arc, Mutex};

use blitz_dom::Document as _;
use blitz_traits::events::{
    BlitzPointerEvent, BlitzPointerId, BlitzWheelDelta, BlitzWheelEvent, BlitzWheelPhase,
    BlitzWheelSource, MouseEventButton, MouseEventButtons, Point, PointerCoords, PointerDetails,
    UiEvent,
};
use dioxus_native::prelude::Modifiers;
use dioxus_native::prelude::{Element, VirtualDom};
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::core_thread::{CoreInputSender, test_input_channel};
use crate::window::input::f32_from_f64;

/// The pointer kind one step of a press, a drag, or a release carries.
#[derive(Clone, Copy)]
pub(crate) enum PointerKind {
    Move,
    Down,
    Up,
}

impl PointerKind {
    /// The button this kind says is held: the primary button on a press, and
    /// none on a motion or a release.
    pub(crate) fn buttons(self) -> MouseEventButtons {
        match self {
            PointerKind::Move | PointerKind::Up => MouseEventButtons::None,
            PointerKind::Down => MouseEventButtons::Primary,
        }
    }
}

/// The pointer event the shell builds for `x`/`y` in client coordinates, with
/// the button `buttons` says is held.
pub(crate) fn pointer(kind: PointerKind, x: f32, y: f32, buttons: MouseEventButtons) -> UiEvent {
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
        PointerKind::Move => UiEvent::PointerMove(event),
        PointerKind::Down => UiEvent::PointerDown(event),
        PointerKind::Up => UiEvent::PointerUp(event),
    }
}

/// The wheel event the shell builds for `lines` lines of vertical delta at
/// `x`/`y` in client coordinates: Blitz's native scroll reads it, so a test
/// scrolls a box the way the window's wheel does.
pub(crate) fn wheel(x: f32, y: f32, lines: f64) -> UiEvent {
    let coords = PointerCoords {
        page_x: x,
        page_y: y,
        screen_x: x,
        screen_y: y,
        client_x: x,
        client_y: y,
    };
    UiEvent::Wheel(BlitzWheelEvent {
        delta: BlitzWheelDelta::Lines(0.0, lines),
        phase: BlitzWheelPhase::Moved,
        source: BlitzWheelSource::Wheel,
        coords,
        buttons: MouseEventButtons::None,
        mods: Modifiers::default(),
        element: Point::default(),
    })
}

/// The mounted boxes of a laid-out document, as a layout test reads them: only
/// the DOM holds a box's size and its scroll position, so the test asks the
/// document. Blitz lays the tree out on `resolve`, and a box reports its size
/// only after it.
pub(crate) trait MountedBoxes {
    /// Lay the mounted tree out.
    fn lay_out(&mut self);

    /// The node the one box carrying `attribute` is: every reader below names
    /// its box this way.
    fn boxed(&self, attribute: &str) -> blitz_dom::NodeId;

    /// The client rectangle of the box carrying `attribute`, as
    /// `(x, y, width, height)` in CSS pixels.
    fn box_rect(&self, attribute: &str) -> (f32, f32, f32, f32);

    /// The content extent of the box carrying `attribute`: the height its
    /// content takes, which a clipper cuts and a scroller scrolls.
    fn box_content_height(&self, attribute: &str) -> f32;

    /// The native scroll offset of the box carrying `attribute`, in pixels.
    fn box_scroll_offset(&self, attribute: &str) -> f32;

    /// Scroll the box carrying `attribute` with the wheel over its middle, as
    /// the window's wheel does.
    fn wheel_over(&mut self, attribute: &str, lines: f64);
}

impl MountedBoxes for DioxusDocument {
    fn lay_out(&mut self) {
        self.inner.borrow_mut().resolve(0.0);
        poll_until_idle(self);
        self.inner.borrow_mut().resolve(0.0);
    }

    fn boxed(&self, attribute: &str) -> blitz_dom::NodeId {
        self.inner()
            .query_selector(&format!("[{attribute}]"))
            .ok()
            .flatten()
            .unwrap_or_else(|| panic!("no painted box carries {attribute}"))
    }

    fn box_rect(&self, attribute: &str) -> (f32, f32, f32, f32) {
        let rect = self
            .inner()
            .get_client_bounding_rect(self.boxed(attribute))
            .unwrap_or_else(|| panic!("the box carrying {attribute} is not laid out"));
        (
            f32_from_f64(rect.x),
            f32_from_f64(rect.y),
            f32_from_f64(rect.width),
            f32_from_f64(rect.height),
        )
    }

    fn box_content_height(&self, attribute: &str) -> f32 {
        self.inner()
            .get_node(self.boxed(attribute))
            .map_or(0.0, blitz_dom::Node::scroll_height)
    }

    fn box_scroll_offset(&self, attribute: &str) -> f32 {
        self.inner()
            .get_node(self.boxed(attribute))
            .map_or(0.0, |node| f32_from_f64(node.scroll_offset().y))
    }

    fn wheel_over(&mut self, attribute: &str, lines: f64) {
        let (x, y, width, height) = self.box_rect(attribute);
        let (x, y) = (x + width / 2.0, y + height / 2.0);
        self.handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
        self.handle_ui_event(wheel(x, y, lines));
        self.lay_out();
    }
}

/// The value of `attribute` on every painted node that carries it, in paint
/// order: the painted-structure reader a test uses where the node's attribute
/// value is the fact, not the node's presence.
pub(crate) fn attribute_values(doc: &DioxusDocument, attribute: &str) -> Vec<String> {
    let dom = doc.inner();
    let selector = format!("[{attribute}]");
    let Ok(nodes) = dom.query_selector_all(&selector) else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|id| {
            dom.get_node(id)
                .and_then(|node| node.attr(attribute.into()))
                .map(str::to_owned)
        })
        .collect()
}

/// Poll the document until its pending renders and effects have landed (a
/// fixed poll count with a tripwire: never an unbounded wait).
pub(crate) fn poll_until_idle(doc: &mut DioxusDocument) {
    for _ in 0..8 {
        if !doc.poll(None) {
            return;
        }
    }
    panic!("document did not become idle");
}

/// The `attribute` values of every painted node that carries `marker`, in paint
/// order: the painted-structure reader a test uses where one hook names the
/// nodes and another carries the fact.
pub(crate) fn marked_values(doc: &DioxusDocument, marker: &str, attribute: &str) -> Vec<String> {
    let dom = doc.inner();
    marked(doc, marker)
        .into_iter()
        .filter_map(|id| {
            dom.get_node(id)
                .and_then(|node| node.attr(attribute.into()))
                .map(str::to_owned)
        })
        .collect()
}

/// The text of every painted node that carries `marker`, in paint order, which
/// is the fact a title hook carries.
pub(crate) fn marked_texts(doc: &DioxusDocument, marker: &str) -> Vec<String> {
    let dom = doc.inner();
    marked(doc, marker)
        .into_iter()
        .filter_map(|id| dom.get_node(id).map(blitz_dom::Node::text_content))
        .collect()
}

/// The painted nodes that carry `marker`, in paint order.
fn marked(doc: &DioxusDocument, marker: &str) -> Vec<blitz_dom::NodeId> {
    let selector = format!("[{marker}]");
    doc.inner()
        .query_selector_all(&selector)
        .unwrap_or_default()
        .to_vec()
}

/// The selector readers and press a mounted-tree fixture shares: a fixture
/// that wraps a `DioxusDocument` implements [`PaintedReads::doc`] and
/// [`PaintedReads::doc_mut`], and the readers and the press come from here, so
/// no fixture's copy drifts from another's.
pub(crate) trait PaintedReads {
    /// The mounted document.
    fn doc(&self) -> &DioxusDocument;

    /// The mounted document, mutably.
    fn doc_mut(&mut self) -> &mut DioxusDocument;

    /// Poll the document until its renders land, as the fixture's one wait.
    fn poll(&mut self) {
        poll_until_idle(self.doc_mut());
    }

    /// Whether the selector names a painted node.
    fn presents(&self, selector: &str) -> bool {
        let dom = self.doc().inner();
        matches!(dom.query_selector(selector), Ok(Some(_)))
    }

    /// The text of the first node the selector names.
    fn text_of(&self, selector: &str) -> String {
        let dom = self.doc().inner();
        let id = dom
            .query_selector(selector)
            .expect("the selector is valid")
            .unwrap_or_else(|| panic!("{selector} paints"));
        dom.get_node(id)
            .expect("the node is in the document")
            .text_content()
    }

    /// The attribute of the first node the selector names.
    fn attr_of(&self, selector: &str, attribute: &str) -> Option<String> {
        let dom = self.doc().inner();
        let id = dom
            .query_selector(selector)
            .expect("the selector is valid")?;
        dom.get_node(id)?
            .attr(blitz_dom::LocalName::from(attribute))
            .map(str::to_owned)
    }

    /// Dispatch one primary press at `x`/`y`, as the window's pointer delivers
    /// one.
    fn press_at(&mut self, x: f32, y: f32) {
        self.doc_mut().handle_ui_event(pointer(
            PointerKind::Down,
            x,
            y,
            PointerKind::Down.buttons(),
        ));
        self.poll();
    }

    /// Dispatch one primary press at the centre of the first node the selector
    /// names, as the window's pointer delivers one.
    fn press_on(&mut self, selector: &str) {
        self.doc_mut().inner.borrow_mut().resolve(0.0);
        self.poll();
        self.doc_mut().inner.borrow_mut().resolve(0.0);
        let (x, y) = {
            let dom = self.doc().inner();
            let id = dom
                .query_selector(selector)
                .expect("the selector is valid")
                .unwrap_or_else(|| panic!("{selector} paints"));
            let rect = dom
                .get_client_bounding_rect(id)
                .expect("the node is laid out");
            (
                f32_from_f64(rect.x + rect.width / 2.0),
                f32_from_f64(rect.y + rect.height / 2.0),
            )
        };
        self.press_at(x, y);
    }
}

/// The facts one scenario recorded, in its run order: the shared record a
/// mounted-document harness hands its scenario and reads back after the run.
pub(crate) type Facts = Arc<Mutex<Vec<String>>>;

/// Record one fact in the scenario's run order.
pub(crate) fn note(facts: &Facts, fact: String) {
    facts.lock().expect("facts").push(fact);
}

/// Run one scenario over a mounted document and return the facts it recorded:
/// the document lifecycle every state-needing harness shares, so each test
/// file's `run` is this one call and no copy drifts from another's. The
/// `harness` root takes the core sender, the facts record, and the scenario,
/// and runs the scenario in one effect.
pub(crate) fn run_harness<S: Clone + 'static>(
    harness: fn((CoreInputSender, Facts, S)) -> Element,
    scenario: S,
) -> Vec<String> {
    let (sender, _receiver) = test_input_channel();
    let facts: Facts = Arc::new(Mutex::new(Vec::new()));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(harness, (sender, Arc::clone(&facts), scenario)),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    facts.lock().expect("facts").clone()
}
