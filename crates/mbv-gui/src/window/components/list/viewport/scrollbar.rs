//! LIST BASE's scrollbar (design D3): the list's own always-visible scrollbar
//! over the scroller's right edge. Blitz paints an overlay scrollbar that fades
//! out after its last scroll and refuses the pointer while it is hidden, so a
//! list whose only scrollbar is Blitz's cannot be grabbed: the track and the
//! thumb are painted here instead, the thumb follows the list's scroll store,
//! and the pointer drags the thumb or jumps to a press on the track.
//!
//! The scroller keeps its native scroll (`scrollbar-width: none` hides Blitz's
//! overlay, and every other rule still holds: the wheel, the keys, the scroll
//! offset report, and the shell's mirror). The thumb's geometry is the
//! store's: the list's painted height and the viewport height it measured, so
//! a list that scrolls by any path — a key, the wheel, a reveal, or this
//! drag — moves the thumb, and a drag writes the offset back into the store
//! the shell mirrors onto the element.
//!
//! The drag is the track's own (`upgrade-dioxus-alpha4` design D4): the press
//! captures the pointer on the track, so the motion and the release reach the
//! track wherever the pointer goes, outside the window included.

use dioxus_html::geometry::WheelDelta;
use dioxus_native::prelude::*;
use tracing::debug;

use crate::bridge::frame::theme::GuiRole;
use crate::window::components::list::viewport::scroll::{
    ListScroll, clamp_scroll_top_to, set_scroll_top,
};
use crate::window::input::f32_from_f64;
use crate::window::pointer_target::LIST_ATTRIBUTE;
use crate::window::theme::role_var;

/// The track's width, in logical pixels. The row box's inline padding is
/// wider, so the track covers no row control at the list's trailing edge.
const TRACK_WIDTH_PX: f32 = 8.0;

/// The thumb's width, in logical pixels: the track's whole width, so the
/// thumb is the grab target a standard scrollbar's is.
const THUMB_WIDTH_PX: f32 = TRACK_WIDTH_PX;

/// The thumb's corner radius, in logical pixels.
const THUMB_RADIUS_PX: f32 = 4.0;

/// The thumb's least length, in logical pixels: a list long enough to make the
/// proportional thumb shorter than this keeps a grabbable thumb instead.
const THUMB_MIN_PX: f32 = 32.0;

/// The content pixels one wheel line scrolls, matching Blitz's own wheel rule,
/// so a wheel over the scrollbar moves the list as far as a wheel over a row.
const WHEEL_LINE_PX: f64 = 20.0;

/// The scrollbar's geometry over one list, in logical pixels: the viewport
/// height the track spans, the content beyond it, and the thumb's length and
/// top edge. [`ScrollbarGeometry::of`] returns `None` while the content fits
/// the viewport, so a list that cannot scroll paints no scrollbar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ScrollbarGeometry {
    /// The track's length: the measured viewport height.
    track: f32,
    /// The content the list scrolls beyond the viewport.
    range: f32,
    /// The thumb's length.
    thumb: f32,
    /// The thumb's top edge, from the scroll offset.
    top: f32,
}

impl ScrollbarGeometry {
    /// The geometry of a list whose content is `total` logical pixels high,
    /// scrolled to `view`, or `None` while the content fits the viewport.
    pub(super) fn of(total: f32, view: ListScroll) -> Option<Self> {
        let track = view.viewport_height;
        let range = total - track;
        if track <= 0.0 || range <= 0.5 {
            return None;
        }
        let thumb = (track * track / total).clamp(THUMB_MIN_PX.min(track), track);
        let play = track - thumb;
        let progress = (view.scroll_top / range).clamp(0.0, 1.0);
        Some(Self {
            track,
            range,
            thumb,
            top: progress * play,
        })
    }

    /// The track length the thumb travels over: the viewport minus the thumb.
    fn play(&self) -> f32 {
        (self.track - self.thumb).max(1.0)
    }

    /// The scroll offset a drag leaves: the offset the press started from, plus
    /// the track distance the pointer covered, in content pixels, held inside
    /// the list's range.
    fn drag_to(&self, start_scroll: f32, dy: f32) -> f32 {
        (start_scroll + dy * self.range / self.play()).clamp(0.0, self.range)
    }

    /// The scroll offset a press at track `y` names: the offset that puts the
    /// thumb's middle under the press, held inside the list's range.
    fn jump_to(&self, y: f32) -> f32 {
        ((y - self.thumb / 2.0) / self.play() * self.range).clamp(0.0, self.range)
    }

    /// The thumb's length, in logical pixels.
    fn thumb_len(&self) -> f32 {
        self.thumb
    }

    /// The thumb's top edge, in logical pixels.
    fn thumb_top(&self) -> f32 {
        self.top
    }
}

/// One drag of the thumb: the pointer's y where the press landed, the scroll
/// offset it started from, and the content pixels one track pixel moves.
#[derive(Debug, Clone, Copy)]
struct ThumbDrag {
    /// The pointer's client y at the press, in logical pixels.
    origin_y: f32,
    /// The list's scroll offset at the press.
    start_scroll: f32,
    /// The geometry the drag resolves against: the list's sizes at the press.
    geometry: ScrollbarGeometry,
}

impl ThumbDrag {
    /// The drag a press at client `y` starts from `start_scroll`.
    fn new(y: f32, start_scroll: f32, geometry: ScrollbarGeometry) -> Self {
        Self {
            origin_y: y,
            start_scroll,
            geometry,
        }
    }

    /// The scroll offset the pointer at client `y` names.
    fn scroll_at(&self, y: f32) -> f32 {
        self.geometry.drag_to(self.start_scroll, y - self.origin_y)
    }
}

/// Whether a pointer event is the primary button's, the only press the
/// scrollbar acts on.
fn primary(event: &PointerEvent) -> bool {
    matches!(
        event.data.trigger_button(),
        Some(dioxus_html::input_data::MouseButton::Primary)
    )
}

/// Capture the pointer on the track for the drag the press armed (design D4):
/// the track then receives the drag's motions and its release wherever the
/// pointer goes. A failed capture is logged at debug; the drag still works
/// while the pointer stays on the track.
fn capture_pointer(mounted: Signal<Option<Event<MountedData>>>, pointer_id: i32) {
    let Some(mounted) = mounted.cloned() else {
        return;
    };
    let pending = mounted.set_pointer_capture(pointer_id);
    spawn(async move {
        if let Err(error) = pending.await {
            debug!(?error, "the list scrollbar could not capture the pointer");
        }
    });
}

/// The list's scrollbar (design D3): the track over the scroller's right edge,
/// the thumb the store places, the thumb's press and drag, and the track's
/// jump. A list whose content fits its viewport paints nothing. `list` is the
/// list instance's token, so a pointer over the scrollbar still names the list
/// it belongs to.
pub(super) fn list_scrollbar(
    total: f32,
    view: ListScroll,
    store: Signal<ListScroll>,
    list: &str,
) -> Element {
    let mut drag: Signal<Option<ThumbDrag>> = use_signal(|| None);
    let mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let Some(geometry) = ScrollbarGeometry::of(total, view) else {
        return rsx! {};
    };
    let thumb_top = geometry.thumb_top();
    let thumb_len = geometry.thumb_len();
    let thumb_inset = (TRACK_WIDTH_PX - THUMB_WIDTH_PX) / 2.0;
    let thumb_fill = role_var(GuiRole::Scrollbar);

    // The thumb's press: the drag starts where the list is, and the pointer is
    // captured on the track. The press is the thumb's, as a control's press is
    // its own, so it does not reach the track's jump.
    let on_thumb_down = move |event: PointerEvent| {
        if !primary(&event) {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        let y = f32_from_f64(event.data.client_coordinates().y);
        let start_scroll = store.peek().scroll_top;
        drag.set(Some(ThumbDrag::new(y, start_scroll, geometry)));
        capture_pointer(mounted, event.pointer_id());
    };

    // The track's press: a press beside the thumb jumps the thumb's middle
    // under the pointer and starts a drag from there, so a press and a drag are
    // one gesture. A press always starts a drag, so a drag the track lost (a
    // release outside every capture) never swallows the next press.
    let on_track_down = move |event: PointerEvent| {
        if !primary(&event) {
            return;
        }
        event.prevent_default();
        let y = f32_from_f64(event.data.element_coordinates().y);
        let start_scroll = geometry.jump_to(y);
        set_scroll_top(store, start_scroll);
        let origin_y = f32_from_f64(event.data.client_coordinates().y);
        drag.set(Some(ThumbDrag::new(origin_y, start_scroll, geometry)));
        capture_pointer(mounted, event.pointer_id());
    };

    // The captured drag's motion: the pointer's distance from the press, in
    // track pixels, becomes content pixels the list scrolls by. The capture
    // sends the motion here wherever the pointer is.
    let on_move = move |event: PointerEvent| {
        let Some(held) = drag.cloned() else {
            return;
        };
        let y = f32_from_f64(event.data.client_coordinates().y);
        set_scroll_top(store, held.scroll_at(y));
    };

    // A wheel over the track scrolls the list: the track is no scroll container
    // and the scroller is not its ancestor, so Blitz's own wheel rule finds no
    // scroll box under the pointer. The list scrolls by the same distance a
    // wheel over its rows does, held inside its range.
    let on_wheel = move |event: WheelEvent| {
        let dy = match event.data().delta() {
            WheelDelta::Pixels(delta) => delta.y,
            WheelDelta::Lines(delta) => delta.y * WHEEL_LINE_PX,
            WheelDelta::Pages(delta) => delta.y * f64::from(geometry.track),
        };
        let scroll_top = store.peek().scroll_top + f32_from_f64(dy);
        set_scroll_top(
            store,
            clamp_scroll_top_to(total, scroll_top, view.viewport_height),
        );
    };

    let on_release = move |_: PointerEvent| {
        if drag.peek().is_some() {
            drag.set(None);
        }
    };
    let on_lost_capture = move |_: PointerEvent| {
        if drag.peek().is_some() {
            drag.set(None);
        }
    };

    rsx! {
        div {
            "data-list-scrollbar": "",
            style: "position: absolute; top: 0; right: 0; bottom: 0; width: {TRACK_WIDTH_PX}px;",
            onmounted: move |event: Event<MountedData>| {
                let mut mounted = mounted;
                mounted.set(Some(event));
            },
            onpointerdown: on_track_down,
            onpointermove: on_move,
            onpointerup: on_release,
            onlostpointercapture: on_lost_capture,
            onwheel: on_wheel,
            ..vec![list_marker(list)],
            div {
                "data-list-scrollbar-thumb": "",
                style: "position: absolute; top: {thumb_top}px; right: {thumb_inset}px; width: {THUMB_WIDTH_PX}px; height: {thumb_len}px; border-radius: {THUMB_RADIUS_PX}px; background: {thumb_fill};",
                onpointerdown: on_thumb_down,
            }
        }
    }
}

/// The list marker the scrollbar carries, so the pointer-target walk names the
/// list under a scrollbar press as it names it under a row press.
fn list_marker(list: &str) -> Attribute {
    Attribute::new(LIST_ATTRIBUTE, list.to_owned(), None, false)
}

#[cfg(test)]
mod tests;
