//! The window's one drag gesture (`gui-component-architecture` design D9): the
//! state machine the Queue's row reorder and the player panel's scrubber seek
//! share. A press arms it, motion past the threshold starts it, and the release
//! ends it. The armed drag reports each motion, the release, and a cancel to the
//! component that armed it, which paints its own ghost or seek and sends its
//! own intent. The gesture names no list, no slot, and no seek: it carries only
//! the pointer's logical points.
//!
//! A drag that leaves its row keeps receiving the pointer because the
//! capturing element takes the pointer's capture when its motion crosses the
//! threshold (design D4). The store keeps that capture, so the cancel path
//! releases it. The capturing element drives its own drag's motion and release;
//! the window root drives none. A drag continues when the pointer leaves the
//! window. A new press that arms a new drag cancels the drag already armed; a
//! cancelled pointer, a lost capture, and Esc cancel it too. Esc is consumed
//! here, before the window's keyboard router sees it, as the Queue surface
//! consumes it today.
//!
//! Blitz raises a click on the release of a drag too, because a mouse drag is
//! neither a selection drag nor a pan. The release that ended a started drag is
//! the drag's, so the store records it ([`DragGesture::took_release`]) and the
//! row host holds back the press that click would send; the window's next press
//! clears the record.

use dioxus_native::prelude::*;
use futures_util::FutureExt;
use mbv_surfaces::gesture::DOUBLE_CLICK_SLOP;
use tracing::debug;

use crate::bridge::keys::DomKey;
use crate::window::input::{bare, f32_from_f64};

/// The motion a press must cover before it is a drag rather than a click, in
/// logical pixels: the pointer tolerance the window already carries for the
/// same-place rule (`mbv_surfaces::gesture::DOUBLE_CLICK_SLOP`), so a drag
/// starts at the same distance a second click stops naming the same place.
pub const DRAG_START_PX: f32 = DOUBLE_CLICK_SLOP;

/// A point in the window's logical pixels: the unit every measured rectangle
/// and every pointer event in the window uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragPoint {
    /// The point's x coordinate.
    pub x: f32,
    /// The point's y coordinate.
    pub y: f32,
}

impl DragPoint {
    /// The point from a DOM pointer event's client coordinates.
    #[must_use]
    pub fn from_client(x: f64, y: f64) -> Self {
        Self {
            x: f32_from_f64(x),
            y: f32_from_f64(y),
        }
    }

    /// The point a DOM pointer event carries, in the window's logical pixels:
    /// every drag handler reads its motion and its release through it.
    #[must_use]
    pub fn from_event(event: &PointerEvent) -> Self {
        let point = event.data.client_coordinates();
        Self::from_client(point.x, point.y)
    }

    /// Whether the point lies at least [`DRAG_START_PX`] from `origin`.
    fn starts_drag(self, origin: Self) -> bool {
        let dx = self.x - origin.x;
        let dy = self.y - origin.y;
        dx * dx + dy * dy >= DRAG_START_PX * DRAG_START_PX
    }
}

/// What one armed drag reports to the component that armed it: every motion
/// once the drag has started, the release that drops it, and a cancel that
/// leaves the drag with no effect.
#[derive(Clone)]
pub struct DragHandlers {
    /// A motion after the drag started, at the pointer's logical point.
    pub on_move: Callback<DragPoint>,
    /// The release that drops the drag, at the pointer's logical point.
    pub on_drop: Callback<DragPoint>,
    /// A cancel: a new press, a cancelled pointer, a lost capture, or Esc. The
    /// drag has no effect.
    pub on_cancel: Callback<()>,
}

impl std::fmt::Debug for DragHandlers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The callbacks carry no state a log can name.
        f.debug_struct("DragHandlers").finish_non_exhaustive()
    }
}

impl DragHandlers {
    /// The handlers one drag reports to.
    #[must_use]
    pub fn new(
        on_move: Callback<DragPoint>,
        on_drop: Callback<DragPoint>,
        on_cancel: Callback<()>,
    ) -> Self {
        Self {
            on_move,
            on_drop,
            on_cancel,
        }
    }
}

/// One drag under way: the press's origin, the component's handlers, and
/// whether motion has crossed the threshold yet.
#[derive(Clone)]
struct ArmedDrag {
    origin: DragPoint,
    handlers: DragHandlers,
    started: bool,
}

/// The pointer capture a drag holds (design D4): the element that captured the
/// pointer and the pointer's id, so the cancel path can release it.
#[derive(Clone)]
struct Capture {
    mounted: Event<MountedData>,
    pointer_id: i32,
}

/// The window's drag store: the one armed drag, if any. The root creates it
/// once (`use_hook`) and provides it as context; a component arms it on its
/// press and the element that captured the pointer drives it. At most one drag
/// runs at a time.
#[derive(Clone, Copy)]
pub struct DragGesture {
    armed: Signal<Option<ArmedDrag>>,
    /// Whether the drag that just ended took the release's click: a release
    /// that ended a started drag is the drag's, not the row's press. The
    /// window's next press clears it, so only the click that belongs to that
    /// release is held back.
    took_release: Signal<bool>,
    /// The pointer capture the armed drag holds, if any (design D4). The
    /// element that captured the pointer is the one the design names; the
    /// store keeps it so a cancel releases it.
    capture: Signal<Option<Capture>>,
}

impl DragGesture {
    /// A store with no drag armed.
    #[must_use]
    pub fn new() -> Self {
        Self {
            armed: Signal::new(None),
            took_release: Signal::new(false),
            capture: Signal::new(None),
        }
    }

    /// Arm a drag at the press's `origin`. A drag already armed is cancelled
    /// first: a new press cancels the gesture, and the press that arms this
    /// one is that new press.
    pub fn arm(&mut self, origin: DragPoint, handlers: DragHandlers) {
        self.cancel();
        self.took_release.set(false);
        self.armed.set(Some(ArmedDrag {
            origin,
            handlers,
            started: false,
        }));
    }

    /// The window's press: a new press begins a new gesture, so the release the
    /// last drag took can no longer claim a click.
    pub fn pointer_down(&mut self) {
        if *self.took_release.peek() {
            self.took_release.set(false);
        }
    }

    /// Whether the last release ended a started drag (design D9): the click
    /// Blitz raises after that release is the drag's, so the press act a row
    /// would send for it is held back.
    #[must_use]
    pub fn took_release(&self) -> bool {
        *self.took_release.peek()
    }

    /// Whether motion has started the armed drag. A press that has not moved
    /// yet is armed but not started: it is still a click.
    #[must_use]
    pub fn started(&self) -> bool {
        self.armed
            .peek()
            .as_ref()
            .is_some_and(|armed| armed.started)
    }

    /// Whether a drag is armed, started or not. A list asks this on a press to
    /// learn whether the press armed a drag it owns.
    #[must_use]
    pub fn armed(&self) -> bool {
        self.armed.peek().is_some()
    }

    /// Whether a motion at `at` is the one that starts the armed drag: a drag
    /// is armed, has not started, and `at` is past the threshold. The element
    /// that sees this motion captures the pointer for it (design D4).
    #[must_use]
    pub fn starts_at(&self, at: DragPoint) -> bool {
        self.armed
            .peek()
            .as_ref()
            .is_some_and(|armed| !armed.started && at.starts_drag(armed.origin))
    }

    /// Whether the armed drag holds a pointer capture (design D4): a press
    /// that reaches the capturing element while it holds one is a new press,
    /// and it cancels the drag.
    #[must_use]
    pub fn captured(&self) -> bool {
        self.capture.peek().is_some()
    }

    /// Capture the pointer on `mounted` for the armed drag (design D4). The
    /// capturing element calls this in the handler that sees the crossing
    /// motion, so the capture applies before the next pointer event; the
    /// returned future reports only a failure, which is logged at debug.
    pub fn capture(&mut self, mounted: Event<MountedData>, pointer_id: i32) {
        if self.capture.peek().is_some() {
            return;
        }
        let pending = mounted.set_pointer_capture(pointer_id);
        self.capture.set(Some(Capture {
            mounted,
            pointer_id,
        }));
        spawn(async move {
            if let Err(error) = pending.await {
                debug!(?error, "the drag could not capture the pointer");
            }
        });
    }

    /// The capturing element's `pointermove`: start the drag once the pointer
    /// is far enough from the press, then report the motion. A move before the
    /// threshold reports nothing and keeps the press a click.
    pub fn pointer_move(&mut self, at: DragPoint) {
        let Some(mut armed) = self.armed.cloned() else {
            return;
        };
        if !armed.started {
            if !at.starts_drag(armed.origin) {
                return;
            }
            armed.started = true;
            self.armed.set(Some(armed.clone()));
        }
        armed.handlers.on_move.call(at);
    }

    /// The capturing element's `pointerup`: end the drag. A release that never
    /// crossed the threshold drops a click's arm and reports nothing; a started
    /// drag reports its drop.
    pub fn pointer_up(&mut self, at: DragPoint) {
        // The release ends the capture by itself, so the store only drops its
        // handle: the pointer events go back to the node under the pointer.
        self.forget_capture();
        let Some(armed) = self.armed.cloned() else {
            return;
        };
        self.armed.set(None);
        if armed.started {
            self.took_release.set(true);
            armed.handlers.on_drop.call(at);
        }
    }

    /// Drop the armed drag without a drop. Only a started drag reports the
    /// cancel: a press that never moved painted nothing and has nothing to
    /// clear.
    pub fn cancel(&mut self) {
        self.release_capture();
        let Some(armed) = self.armed.cloned() else {
            return;
        };
        self.armed.set(None);
        if armed.started {
            self.took_release.set(true);
            armed.handlers.on_cancel.call(());
        }
    }

    /// Release the capture the armed drag holds, if it holds one (design D4):
    /// a cancelled drag never leaves a capture in place.
    fn release_capture(&mut self) {
        let Some(capture) = self.capture.take() else {
            return;
        };
        let released = capture
            .mounted
            .release_pointer_capture(capture.pointer_id)
            .now_or_never();
        if let Some(Err(error)) = released {
            debug!(?error, "the drag could not release the pointer capture");
        }
    }

    /// Drop the capture handle without releasing it, because the release or a
    /// lost capture already ended the capture.
    fn forget_capture(&mut self) {
        if self.capture.peek().is_some() {
            self.capture.set(None);
        }
    }

    /// The root's keydown, before the window's keyboard router: a bare Esc
    /// cancels a started drag and is consumed. An Esc with no started drag is
    /// left to the router, as the Queue surface leaves it today.
    pub fn escape(&mut self, key: &DomKey) -> bool {
        if key.key != "Escape" || !bare(key) || !self.started() {
            return false;
        }
        self.cancel();
        true
    }
}

impl std::fmt::Debug for DragGesture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DragGesture")
            .field("drag under way", &self.armed.peek().is_some())
            .field("took the last release", &self.took_release.peek())
            .field("holds the pointer", &self.capture.peek().is_some())
            .finish()
    }
}

impl Default for DragGesture {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
