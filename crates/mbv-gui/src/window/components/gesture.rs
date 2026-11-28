//! The window's one drag gesture (`gui-component-architecture` design D9): the
//! state machine the Queue's row reorder and the player panel's scrubber seek
//! share. A press arms it, motion past the threshold starts it, and the release
//! ends it. The armed drag reports each motion, the release, and a cancel to the
//! component that armed it, which paints its own ghost or seek and sends its
//! own intent. The gesture names no list, no slot, and no seek: it carries only
//! the pointer's logical points.
//!
//! Blitz has no pointer capture, so a drag that leaves its row still receives
//! no events there. The app root owns the one `pointermove`, `pointerup`,
//! `pointerleave`, and `pointercancel` that drive this store, and pointer events
//! bubble to it from anywhere in the window. A new press that arms a new drag
//! cancels the drag already armed; the pointer leaving the window, a cancelled
//! pointer, and Esc cancel it too. Esc is consumed here, before the window's
//! keyboard router sees it, as the Queue surface consumes it today.
//!
//! Blitz raises a click on the release of a drag too, because a mouse drag is
//! neither a selection drag nor a pan. The release that ended a started drag is
//! the drag's, so the store records it ([`DragGesture::took_release`]) and the
//! row host holds back the press that click would send; the window's next press
//! clears the record.

use dioxus_native::prelude::*;
use mbv_surfaces::gesture::DOUBLE_CLICK_SLOP;

use crate::bridge::keys::DomKey;
use crate::window::input::f32_from_f64;
use crate::window::library::keys::bare;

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
    /// A cancel: a new press, the pointer leaving the window, a cancelled
    /// pointer, or Esc. The drag has no effect.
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

/// The window's drag store: the one armed drag, if any. The root creates it
/// once (`use_hook`) and provides it as context; a component arms it on its
/// press and the root drives it from the window's pointer and key handlers.
/// At most one drag runs at a time.
#[derive(Clone, Copy)]
pub struct DragGesture {
    armed: Signal<Option<ArmedDrag>>,
    /// Whether the drag that just ended took the release's click: a release
    /// that ended a started drag is the drag's, not the row's press. The
    /// window's next press clears it, so only the click that belongs to that
    /// release is held back.
    took_release: Signal<bool>,
}

impl DragGesture {
    /// A store with no drag armed.
    #[must_use]
    pub fn new() -> Self {
        Self {
            armed: Signal::new(None),
            took_release: Signal::new(false),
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

    /// The root's `pointermove`: start the drag once the pointer is far enough
    /// from the press, then report the motion. A move before the threshold
    /// reports nothing and keeps the press a click.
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

    /// The root's `pointerup`: end the drag. A release that never crossed the
    /// threshold drops a click's arm and reports nothing; a started drag
    /// reports its drop.
    pub fn pointer_up(&mut self, at: DragPoint) {
        let Some(armed) = self.armed.cloned() else {
            return;
        };
        self.armed.set(None);
        if armed.started {
            self.took_release.set(true);
            armed.handlers.on_drop.call(at);
        }
    }

    /// The root's `pointerleave`: the window lost the pointer, so the drag
    /// ends with no effect.
    pub fn pointer_leave(&mut self) {
        self.cancel();
    }

    /// Drop the armed drag without a drop. Only a started drag reports the
    /// cancel: a press that never moved painted nothing and has nothing to
    /// clear.
    pub fn cancel(&mut self) {
        let Some(armed) = self.armed.cloned() else {
            return;
        };
        self.armed.set(None);
        if armed.started {
            self.took_release.set(true);
            armed.handlers.on_cancel.call(());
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
