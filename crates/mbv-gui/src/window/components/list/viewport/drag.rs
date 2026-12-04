//! LIST BASE's drag driver (design D4, D9): the pointer handlers of the one
//! element that drives a list's row drag.
//!
//! A row press arms the window's one [`DragGesture`], and the element that
//! captured the pointer is the one that drives the armed drag's motion and
//! release. Every list whose row build passed its sink therefore needs that
//! driver on its root, and a copy per root drifted: the Snapcast section armed
//! a drag with no driver at all, so a painted drag moved nothing (plan
//! `2026-12-03-pr1091-review-fixes-and-wiring-hardening`, task 6). The base owns
//! the one copy, and a level's root hands it to the five pointer events it
//! paints: `onmounted`, `onpointerdown`, `onpointermove`, `onpointerup`,
//! `onlostpointercapture`, and `onclick`.
//!
//! The driver names no list and no row: it drives the window's drag, reports the
//! motion the window root would otherwise report, and leaves the drop to the
//! level — the row's own handler, which arms the drag, also paints and sends
//! what its drop means.

use dioxus_html::input_data::MouseButton;
use dioxus_native::prelude::*;

use crate::window::channel::CoreLink;
use crate::window::components::gesture::{DragGesture, DragPoint};

/// One list root's drag driver: the window's one drag, the element the drag
/// captures the pointer on, and whether the press under way armed this root's
/// drag. The root calls it from its pointer handlers; the values are the scope
/// signals of that root.
#[derive(Clone, Copy)]
pub struct ListDrag {
    /// The window's drag, `None` in a tree that provides none (a headless test
    /// of the list alone paints no drag).
    gesture: Option<DragGesture>,
    /// The element the drag captures the pointer on (design D4): this root.
    mounted: Signal<Option<Event<MountedData>>>,
    /// Whether the press under way armed this root's drag: only this root's own
    /// drag captures, ends, and drives, so a press that armed nothing (on the
    /// padding, a heading, or a placeholder) leaves the drag to the window.
    here: Signal<bool>,
}

impl std::fmt::Debug for ListDrag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The driver holds the window's drag and this root's two signals; no
        // field of it is a value a log can name.
        f.debug_struct("ListDrag").finish_non_exhaustive()
    }
}

/// The driver of one list root, in the calling scope: the window's drag, as the
/// scope provides it, and this root's capture element and armed flag.
#[must_use]
pub fn use_list_drag() -> ListDrag {
    ListDrag {
        gesture: try_consume_context::<DragGesture>(),
        mounted: use_signal(|| None),
        here: use_signal(|| false),
    }
}

impl ListDrag {
    /// The root's `onmounted`: the element the drag captures the pointer on.
    pub fn mount(mut self, event: Event<MountedData>) {
        self.mounted.set(Some(event));
    }

    /// The root's `onpointerdown`: a captured drag a new press cancels (design
    /// D4), and only an armed press is this root's to drive.
    pub fn press(mut self) {
        if let Some(mut gesture) = self.gesture
            && gesture.captured()
        {
            gesture.cancel();
        }
        self.here
            .set(self.gesture.is_some_and(|gesture| gesture.armed()));
    }

    /// The root's `onpointermove`: start the drag once the pointer is past the
    /// threshold — capturing the pointer here, on the element that sees the
    /// crossing motion — then report the motion. `link` is the window's core
    /// link, `None` in a tree that provides none.
    pub fn motion(mut self, event: &PointerEvent, link: Option<&CoreLink>) {
        if !*self.here.peek() {
            return;
        }
        // A motion with no primary button held means the release never reached
        // this root (a fast flick out of it before the drag threshold, or a
        // release before the capture): the arm is stale, so the root ends it
        // and leaves the motion to the window. Without this, the next ordinary
        // hover motion would start a drag with no button held.
        if !event.data.held_buttons().contains(MouseButton::Primary) {
            self.here.set(false);
            if let Some(mut gesture) = self.gesture {
                gesture.cancel();
            }
            return;
        }
        let Some(mut gesture) = self.gesture else {
            return;
        };
        if !gesture.armed() {
            // The drag was cancelled while this root still claimed it: there is
            // none left to drive.
            self.here.set(false);
            return;
        }
        let at = DragPoint::from_event(event);
        let starts = gesture.starts_at(at);
        gesture.pointer_move(at);
        // This root's drag is driven here, once (design D4): the activity
        // report the window root makes for every motion it forwards is this
        // root's to make for the motion it keeps.
        if let Some(link) = link {
            link.pointer_activity();
        }
        event.stop_propagation();
        if starts && let Some(mounted) = self.mounted.cloned() {
            gesture.capture(mounted, event.pointer_id());
        }
    }

    /// The root's `onpointerup`: the release that ends the drag, which drops it
    /// or reports a click's arm and nothing else.
    pub fn release(mut self, event: &PointerEvent) {
        if !*self.here.peek() {
            return;
        }
        self.here.set(false);
        let Some(mut gesture) = self.gesture else {
            return;
        };
        gesture.pointer_up(DragPoint::from_event(event));
    }

    /// The root's `onlostpointercapture`: the capture ended under the drag, so
    /// the drag ends with it.
    pub fn lost_capture(mut self) {
        self.here.set(false);
        if let Some(mut gesture) = self.gesture {
            gesture.cancel();
        }
    }

    /// The root's `onclick`: the release that ended a drag raises its click on
    /// the capture's target, this root, and the drag's click is not the root's
    /// (design D4), so the root ignores it.
    pub fn click(self, event: &MouseEvent) {
        if self.gesture.is_some_and(|gesture| gesture.took_release()) {
            event.stop_propagation();
        }
    }
}
