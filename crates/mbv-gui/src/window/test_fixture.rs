//! The window's shared headless fixture: the Blitz pointer event the shell
//! builds, and the poll loop that lets a mounted document's pending renders and
//! effects land. The tests that drive a mounted tree through pointer events
//! share one copy of each, so no copy drifts from the others.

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
