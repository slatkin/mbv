//! The pure math of the pinned window's edge drag handle (design D8). The
//! handle sits on the panel's inner edge; a drag turns the pointer position
//! into a target width. The component that paints the handle and captures the
//! pointer is not here, so these functions run without a window.

use num_traits::ToPrimitive;

use super::host::{Edge, Gutters};
use super::state::{PinnedView, full_view_width};
use crate::window::arrangement::{QUEUE_PANEL_MAX_WIDTH_PX, QUEUE_PANEL_WIDTH_PX};
use crate::window::resize::DraggedWidths;

/// The target width of an edge drag at pointer position `pointer_x` (design D8).
///
/// The drag measures the distance from the docked edge, not the window-relative
/// `x`. A left dock measures `pointer_x`. A right dock measures
/// `window_width - pointer_x`. The distance stays put while a right-docked
/// window grows leftward, but its window-relative `x` shifts.
///
/// `press_offset` is `start_width - distance_at_press`, taken once at the
/// press. The first move at the press point therefore returns `start_width`.
/// A right-docked move must pass the live window width (read at the move),
/// not the width at the press, because the window changes size during the drag.
#[must_use]
pub fn drag_target_width(edge: Edge, pointer_x: f64, window_width: f64, press_offset: f64) -> f32 {
    let distance = match edge {
        Edge::Left => pointer_x,
        Edge::Right => window_width - pointer_x,
    };
    (distance + press_offset).to_f32().unwrap_or(0.0)
}

/// Clamps a live drag `width` for the pinned `view` (design D8).
///
/// A Queue target holds to the Queue panel's 400..800 px range. The pinned
/// Queue view has no Library column, so no container room applies. A Full
/// target uses the Full view's clamp (`state::full_view_width`): at least the
/// expanded Queue width plus the Library's Mini threshold, and at most the
/// host output minus the horizontal gutters when `output` is known.
#[must_use]
pub fn clamp_pinned_drag_width(
    view: PinnedView,
    width: f32,
    dragged: &DraggedWidths,
    output: Option<(u32, u32)>,
    gutters: Gutters,
) -> f32 {
    let width = width.round();
    match view {
        PinnedView::Queue => width.clamp(QUEUE_PANEL_WIDTH_PX, QUEUE_PANEL_MAX_WIDTH_PX),
        PinnedView::Full => full_view_width(Some(width), dragged, output, gutters),
    }
}
