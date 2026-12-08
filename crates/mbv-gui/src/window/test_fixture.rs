//! The window's shared headless fixture: the Blitz pointer event the shell
//! builds, the poll loop that lets a mounted document's pending renders and
//! effects land, and the reader of a painted attribute's values. The tests that
//! drive a mounted tree share one copy of each, so no copy drifts from the
//! others.

use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::events::{
    BlitzPointerEvent, BlitzPointerId, MouseEventButton, MouseEventButtons, Point, PointerCoords,
    PointerDetails, UiEvent,
};
use dioxus_native::DioxusDocument;
use dioxus_native::prelude::Modifiers;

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
