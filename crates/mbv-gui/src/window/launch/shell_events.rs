//! What the shell's pointer and resize events apply to the window: the pointer
//! target the pointer sits on, and the viewport size the tree lays out at.

use super::*;

impl MbvApplication {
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
