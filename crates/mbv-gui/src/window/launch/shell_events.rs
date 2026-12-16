//! What the shell's pointer and resize events apply to the window: the pointer
//! target the pointer sits on, the viewport size the tree lays out at, and the
//! hover tooltip (`gui-tooltips` design D2).

use dioxus_native::winit::event::{
    ButtonSource, ElementState, MouseButton, WindowEvent as WinitWindowEvent,
};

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
    /// the machine would time for that button stays away. A visible tooltip is
    /// not touched by that suppression — only [`DismissKind::Clear`] takes it
    /// away — so this call is harmless for a tooltip the pointer is reading.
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

/// The kind of tooltip event `event` is (`gui-tooltips` design D2).
///
/// The raw winit events are the dismissal site rather than the `mbv-root`
/// handlers, so a press a button stops propagating and a key a text field
/// consumes still reach the tooltip: a press and a key press and a focus loss
/// cool a pending reveal down (`Interaction`), so the control the user just used
/// shows no tooltip while the pointer rests on it, the wheel cancels one too
/// without suppressing anything (`Scroll`), and the pointer leaving the window
/// clears the tooltip outright (`Clear`). A visible tooltip is only taken away
/// by `Clear`; the machine holds the rest of that rule.
pub(super) fn tooltip_kind(event: &WinitWindowEvent) -> TooltipEventKind {
    match event {
        WinitWindowEvent::PointerButton { state, button, .. } => {
            match (state, primary_button(button)) {
                (ElementState::Pressed, true) => TooltipEventKind::PrimaryPress,
                (ElementState::Released, true) => TooltipEventKind::PrimaryRelease,
                (ElementState::Pressed, false) => TooltipEventKind::OtherPress,
                (ElementState::Released, false) => TooltipEventKind::Other,
            }
        }
        WinitWindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
            TooltipEventKind::KeyPress
        }
        WinitWindowEvent::Focused(false) => TooltipEventKind::FocusLost,
        WinitWindowEvent::MouseWheel { .. } => TooltipEventKind::Wheel,
        WinitWindowEvent::PointerLeft { .. } => TooltipEventKind::PointerLeft,
        _ => TooltipEventKind::Other,
    }
}

/// Whether the pointer button `source` names is the primary one, whose hold a
/// drag uses: a mouse's left button, and a touch contact or a tablet tip, which
/// the conversion reports as the left button.
fn primary_button(source: &ButtonSource) -> bool {
    source.clone().mouse_button() == Some(MouseButton::Left)
}

/// The kind of window event the tooltip's timing reads (`gui-tooltips` design
/// D2).
///
/// The raw winit event carries fields a test would have to build to read one
/// decision, so the classification is separate from the fold over it, and
/// [`tooltip_step`] is what the tests drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TooltipEventKind {
    /// The primary button went down: it cancels a reveal that has not shown
    /// yet, and a drag may be under way — the surfaces that drag without
    /// capturing the pointer, a scrollbar thumb or a text selection, would
    /// otherwise arm a tooltip mid-drag.
    PrimaryPress,
    /// The primary button came up: no drag is under way, so the hover is read
    /// again.
    PrimaryRelease,
    /// Another button's press: a context gesture, which cancels a reveal that
    /// has not shown yet.
    OtherPress,
    /// A key press, which cancels a reveal that has not shown yet.
    KeyPress,
    /// The window gave up focus, which loses a held button's release.
    FocusLost,
    /// The pointer left the window, which loses it too.
    PointerLeft,
    /// The wheel: it cancels a reveal that has not shown yet without
    /// suppressing anything, and leaves a painted tooltip to the pointer.
    Wheel,
    /// An event that asks nothing of the tooltip: a pointer move, a redraw, a
    /// resize, a release of another button, an embedder event.
    Other,
}

/// Whether the window paints a tooltip as the event arrives (`gui-tooltips`
/// design D2): a visible tooltip follows the pointer, so the event still reads
/// the hover for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Showing {
    /// No tooltip is painted.
    #[default]
    Hidden,
    /// The tooltip is painted.
    Shown,
}

/// Whether the primary pointer button is held (`gui-tooltips` design D2).
///
/// A held button is a drag under way, and the surfaces that drag without
/// capturing the pointer — a scrollbar thumb, a text selection — must not arm a
/// tooltip, so the window reads no hover until the button comes up. A tooltip
/// that is already visible still reads its hover through the hold: it goes when
/// the item leaves the pointer, held button or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum PointerHold {
    /// No primary button is down: the window reads its hover.
    #[default]
    Released,
    /// The primary button is down.
    Held,
}

/// What one window event asks of the hover tooltip (`gui-tooltips` design D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TooltipStep {
    /// The dismissal the event asks for, `None` for one that leaves the tooltip
    /// standing. A visible tooltip is only taken away by [`DismissKind::Clear`];
    /// the machine answers the other kinds, which cancel a reveal that has not
    /// shown yet.
    pub(super) dismiss: Option<DismissKind>,
    /// Whether the primary button is held once the event is applied.
    pub(super) hold: PointerHold,
    /// Whether the event reads the hovered tooltip.
    pub(super) read_hover: bool,
}

impl TooltipStep {
    /// A step that asks `dismiss` and leaves the primary button in `hold`.
    ///
    /// It reads the hover when a tooltip is painted — that tooltip stays until
    /// the pointer leaves its item, so a press, a key, a focus loss, and the
    /// wheel all leave it standing and still have to say what the pointer rests
    /// on, a held button included. With no tooltip painted, a dismissing event
    /// reads nothing, so the dismissal stands until the next pointer move or
    /// frame, and a held button reads nothing, so a drag arms no tooltip. The
    /// pointer leaving the window reads nothing either: Blitz cleared the
    /// hovered node with it.
    fn new(dismiss: Option<DismissKind>, hold: PointerHold, showing: Showing) -> Self {
        let read_hover = match dismiss {
            Some(DismissKind::Clear) => false,
            _ if showing == Showing::Shown => true,
            None => hold == PointerHold::Released,
            Some(_) => false,
        };
        Self {
            dismiss,
            hold,
            read_hover,
        }
    }
}

/// The tooltip work `kind` asks for, given whether the primary button was held
/// before it and whether a tooltip is painted (`gui-tooltips` design D2).
///
/// A primary press holds the button, a primary release drops it, and a lost
/// release — a focus loss, the pointer leaving the window — drops it too, so a
/// window that never saw the release does not keep reading no hover for good.
/// The wheel asks for [`DismissKind::Scroll`], which cancels a pending reveal
/// and leaves a visible tooltip standing.
pub(super) fn tooltip_step(
    kind: TooltipEventKind,
    held: PointerHold,
    showing: Showing,
) -> TooltipStep {
    match kind {
        TooltipEventKind::PrimaryPress => {
            TooltipStep::new(Some(DismissKind::Interaction), PointerHold::Held, showing)
        }
        TooltipEventKind::PrimaryRelease => TooltipStep::new(None, PointerHold::Released, showing),
        TooltipEventKind::OtherPress | TooltipEventKind::KeyPress => {
            TooltipStep::new(Some(DismissKind::Interaction), held, showing)
        }
        TooltipEventKind::FocusLost => TooltipStep::new(
            Some(DismissKind::Interaction),
            PointerHold::Released,
            showing,
        ),
        TooltipEventKind::PointerLeft => {
            TooltipStep::new(Some(DismissKind::Clear), PointerHold::Released, showing)
        }
        TooltipEventKind::Wheel => TooltipStep::new(Some(DismissKind::Scroll), held, showing),
        TooltipEventKind::Other => TooltipStep::new(None, held, showing),
    }
}
