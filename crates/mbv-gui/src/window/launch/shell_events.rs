//! What the shell's pointer and resize events apply to the window: the pointer
//! target the pointer sits on, the viewport size the tree lays out at, and the
//! hover tooltip (`gui-tooltips` design D2).

use dioxus_native::winit::event::{ElementState, WindowEvent as WinitWindowEvent};

use super::*;

use crate::window::tooltip::{hovered_carrier, hovered_tooltip};

impl MbvApplication {
    /// `This crate:` the tooltip the pointer rests on (`gui-tooltips` design
    /// D2).
    ///
    /// The hovered node is Blitz's own, resolved inside the shell's handler and
    /// again after every layout and scroll, so this reads the icon the window
    /// shows the `:hover` look on. The store times the reveal and writes the
    /// root's tooltip signal only when the visible tooltip changed.
    pub(super) fn apply_tooltip_hover(&mut self, window_id: WindowId) {
        let Some(view) = self.inner.windows.get_mut(&window_id) else {
            return;
        };
        let target = hovered_tooltip(&view.doc.inner());
        let doc = view.downcast_doc_mut::<DioxusDocument>();
        self.tooltip.hover(&doc.vdom, target);
    }

    /// `This crate:` dismiss the window's tooltip (`gui-tooltips` design D2).
    ///
    /// It runs after the shell handled the event, and the event's own hover
    /// read is skipped, so the dismissal stands rather than being overwritten in
    /// the same pass. The tooltip carrier under the pointer is read here, because
    /// [`DismissKind::Interaction`] keeps it suppressed until the pointer moves
    /// off it: a press on a button's glyph suppresses the button, so the tooltip
    /// the machine would time for that button stays away.
    pub(super) fn dismiss_tooltip(&mut self, window_id: WindowId, kind: DismissKind) {
        let Some(view) = self.inner.windows.get_mut(&window_id) else {
            return;
        };
        let carrier = hovered_carrier(&view.doc.inner());
        let doc = view.downcast_doc_mut::<DioxusDocument>();
        self.tooltip.dismiss(&doc.vdom, kind, carrier);
    }

    /// `This crate:` the pointer target (`gui-pointer-target-interaction` D1).
    ///
    /// The node under the pointer is Blitz's own: `BaseDocument::resolve`
    /// refreshes the hovered node from the last pointer position, so the walk
    /// below reads the row that shows the `:hover` look even after a scroll
    /// under a still pointer. The chain is read from the window's document, and
    /// the value is written from the vdom's runtime only when it changed, as a
    /// resize writes the viewport size (D9).
    pub(super) fn apply_pointer_target(&mut self, window_id: WindowId) {
        let Some(view) = self.inner.windows.get_mut(&window_id) else {
            return;
        };
        let target = pointer_target(&hover_chain(&view.doc.inner()));
        let doc = view.downcast_doc_mut::<DioxusDocument>();
        self.pointer_target.set(&doc.vdom, target);
    }

    /// `This crate:` apply a resize to the window's tree (D9).
    ///
    /// The shell has already put the new size on the document's viewport
    /// (`blitz_shell::View::handle_winit_event`), without touching the tree, so
    /// the size has to reach the tree here: the size signal is written from the
    /// vdom's runtime and the tree is rendered, all before the redraw the
    /// resize asked for resolves. That frame then lays out the arrangement,
    /// panel state, and column widths the new size picks, and a continuous drag
    /// presents every frame instead of holding them for a channel hop that lands
    /// a turn late.
    pub(super) fn apply_viewport(&mut self, window_id: WindowId) {
        if let Some(view) = self.inner.windows.get_mut(&window_id) {
            let size = viewport_layout_size(view.doc.inner().viewport());
            let doc = view.downcast_doc_mut::<DioxusDocument>();
            apply_viewport_size(doc, self.viewport_size.clone(), size);
        }
        // The art caps divide by the scale factor (D7), which the drain writes
        // from the window on this event. The layout size does not travel here;
        // it reached the tree above.
        let _ = self.events.unbounded_send(WindowEvent::Viewport);
    }
}

/// The tooltip dismissal `event` asks for (`gui-tooltips` design D2), or `None`
/// for an event that leaves the tooltip standing.
///
/// The raw winit events are the dismissal site rather than the `mbv-root`
/// handlers, so a press a button stops propagating and a key a text field
/// consumes still dismiss: a press and a key press and a focus loss cool the
/// session down (`Interaction`), so the control the user just used shows no
/// tooltip while the pointer rests on it, and a scroll and the pointer leaving
/// the window clear it outright (`Clear`).
pub(super) fn dismiss_kind(event: &WinitWindowEvent) -> Option<DismissKind> {
    match event {
        WinitWindowEvent::PointerButton {
            state: ElementState::Pressed,
            ..
        }
        | WinitWindowEvent::Focused(false) => Some(DismissKind::Interaction),
        WinitWindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
            Some(DismissKind::Interaction)
        }
        WinitWindowEvent::MouseWheel { .. } | WinitWindowEvent::PointerLeft { .. } => {
            Some(DismissKind::Clear)
        }
        _ => None,
    }
}
