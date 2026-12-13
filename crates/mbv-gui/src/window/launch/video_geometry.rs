//! The video stage's geometry step (`add-gui-inline-video` design D11): before a
//! redraw presents the current window, the window resolves the document's
//! layout, reads the stage box's rectangle, and tells the route what to do with
//! the video surface.
//!
//! The resolve is the shell's own (`blitz_shell::View::redraw` resolves with
//! `resolve_and_settle`), so the layout this step reads is the one the redraw
//! paints, and the shell's own resolve then finds nothing to do. The box is the
//! `object` [`STAGE_BOX_ID`] names, and its rectangle is
//! `BaseDocument::get_client_bounding_rect`, in the document's CSS pixels: the
//! subsurface's position and the viewport's destination take those, and the
//! render thread's buffer is the same box in physical pixels.
//!
//! The work itself is the route's ([`VideoRoute::follow_stage`]): this module
//! only reads the document and the window, and hands the route the one box the
//! redraw found.

use super::*;
use crate::window::activate;
use crate::window::video_route::{Extent, STAGE_BOX_ID, StageBox, WindowSurface};
use anyrender::WindowRenderer as _;
use num_traits::ToPrimitive as _;

impl MbvApplication {
    /// Follow the stage box before `window_id`'s redraw presents it (design D11):
    /// the worker's reports reach the stage's fact, and the route moves, sizes,
    /// or hides the video surface for the box this redraw found.
    ///
    /// A window that offered no route has no surface and no run, so the step
    /// costs nothing and runs nowhere else.
    pub(super) fn follow_video_stage(&mut self, window_id: WindowId) {
        if self.video_route_offer != Some(true) {
            return;
        }
        // The dock of the window this redraw presents
        // (`add-gui-inline-video` design D9), read before that window's own view
        // is borrowed: the route compares it with the one its subsurface was
        // mapped on.
        let dock = self.dock;
        // Whether the panel shows the window whole (design D9), read before the
        // same borrow: pinwin crops the panel surface while a width tween runs,
        // and a crop does not cut the video's subsurface.
        let panel_shown = self.panel_shown();
        let Some(view) = self.inner.windows.get_mut(&window_id) else {
            return;
        };
        // A pending renderer has no surface to map the video on yet; its own
        // redraw completes the resume first.
        if view.renderer.is_pending() {
            return;
        }
        // The call the shell's own redraw makes, so that redraw's resolve finds
        // nothing to do and the box read below is the one it paints.
        let animation_time = view.current_animation_time();
        let waker = view.waker.clone();
        view.doc.resolve_and_settle(animation_time, waker.as_ref());
        let scale = view.window.scale_factor();
        let stage = {
            let doc = view.doc.inner();
            stage_box(&doc, scale)
        };
        let vdom = &mut view.downcast_doc_mut::<DioxusDocument>().vdom;
        let facts = vdom.in_scope(ScopeId::ROOT, || {
            Some((
                try_consume_context::<VideoRoute>()?,
                try_consume_context::<VideoStage>()?,
            ))
        });
        let Some((route, stage_fact)) = facts else {
            return;
        };
        // The worker's reports (design D8): the video's display size, and the
        // run's end. The write is what re-renders the stage at that edge — a
        // signal write marks its subscriber, and the shell's poll asks for the
        // redraw that paints it — so the box and a mapped surface follow it.
        if route.poll() {
            stage_fact.set(vdom, route.aspect());
        }
        let Ok((_display, surface)) = activate::wayland_handles(&*view.window) else {
            return;
        };
        route.follow_stage(stage, panel_shown, WindowSurface { surface, dock });
    }

    /// Whether the panel shows the whole window (`add-gui-inline-video` design
    /// D9): a window that is not the pinned panel is never cropped, and the
    /// panel host's crop is the fact while it is. A launch with no host has no
    /// panel to crop the window.
    fn panel_shown(&self) -> bool {
        match &*self.pin {
            PinAvailability::Available(host) if self.window_pinned => !host.cropped(),
            _ => true,
        }
    }
}

/// The stage box as the document lays it out (design D11), or `None` while no
/// stage widget is painted: the box's position and size in window-surface
/// coordinates, and its size in the window's physical pixels.
fn stage_box(doc: &BaseDocument, scale: f64) -> Option<StageBox> {
    let node = doc.get_element_by_id(STAGE_BOX_ID)?;
    let rect = doc.get_client_bounding_rect(node)?;
    let width = pixels(rect.width);
    let height = pixels(rect.height);
    Some(StageBox {
        position: (pixels(rect.x), pixels(rect.y)),
        logical: Extent { width, height },
        buffer: Extent {
            width: pixels(rect.width * scale),
            height: pixels(rect.height * scale),
        },
    })
}

/// A document length as the whole number of pixels a wayland request takes
/// (design D11): the nearest one, and `0` for a length no surface can take.
fn pixels(length: f64) -> i32 {
    length.round().to_i32().unwrap_or(0)
}
