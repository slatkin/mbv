//! The list drag's autoscroll arithmetic (`gui-native-drag-and-drop` design D9):
//! the edge band of a target's box, the step one tick takes, and the offset that
//! step leaves, held inside the list's range.
//!
//! Nothing here holds a clock, a timer, or a drag. The session arms the tick
//! through the window's `Clock` seam and resolves the position again at the
//! pointer's last point; this file decides only how far one step moves the list
//! and when it moves nothing. The band is `min(48 px, 25 % of the box)`, the step
//! is [`AUTOSCROLL_MAX_STEP_PX`] times the square of the pointer's depth into it,
//! and a step that leaves the offset where it was is the list's end, so the
//! ticks stop there.

use std::cmp::Ordering;
use std::time::Duration;

use crate::window::components::gesture::DragPoint;
use crate::window::components::list_drag::resolve::ListBox;

/// The furthest one autoscroll step moves a list, in logical pixels (design D9).
/// The square of the pointer's depth into the band scales it, so a pointer at
/// the box's edge takes the whole step and one at the band's inner boundary
/// takes none.
pub const AUTOSCROLL_MAX_STEP_PX: f32 = 24.0;

/// The gap between two autoscroll steps (design D9): one frame at 60 Hz, so the
/// list moves as the window paints it.
pub const AUTOSCROLL_TICK: Duration = Duration::from_millis(16);

/// The widest an edge band grows, in logical pixels (design D9).
const EDGE_BAND_MAX_PX: f32 = 48.0;

/// The largest share of a target's box height an edge band takes (design D9).
const EDGE_BAND_FRACTION: f32 = 0.25;

/// Which edge of a target's box the pointer rests near (design D9), and so which
/// way the list scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollEdge {
    /// The top edge: the list scrolls up, toward its first row.
    Up,
    /// The bottom edge: the list scrolls down, toward its last row.
    Down,
}

/// The height of a box's edge band (design D9): `min(48 px, 25 % of the box)`.
#[must_use]
pub fn edge_band(box_height: f32) -> f32 {
    (box_height * EDGE_BAND_FRACTION).min(EDGE_BAND_MAX_PX)
}

/// The pointer's depth into one edge band (design D9): the edge it rests near
/// and how far in, from `0` at the band's inner boundary to `1` at the box's
/// edge. A point outside both bands, and every point on a box too short to
/// band, rests in neither.
#[must_use]
pub fn edge_depth(viewport: ListBox, at: DragPoint) -> Option<(ScrollEdge, f32)> {
    let band = edge_band(viewport.height());
    if band <= 0.0 {
        return None;
    }
    let below_top = at.y - viewport.top();
    let above_bottom = viewport.top() + viewport.height() - at.y;
    if (0.0..band).contains(&below_top) {
        Some((ScrollEdge::Up, 1.0 - below_top / band))
    } else if (0.0..band).contains(&above_bottom) {
        Some((ScrollEdge::Down, 1.0 - above_bottom / band))
    } else {
        None
    }
}

/// The offset one autoscroll step leaves (design D9):
/// [`AUTOSCROLL_MAX_STEP_PX`] times the square of the pointer's depth, toward the
/// edge it rests near, held inside `[0, content_height − viewport_height]`. The
/// scroll store writes the value as given, so the step clamps it. `None` when the
/// pointer rests in no band, and when the held offset already sits at the end the
/// step moves toward: either end stops the ticks.
#[must_use]
pub fn next_top(
    viewport: ListBox,
    at: DragPoint,
    scroll_top: f32,
    content_height: f32,
) -> Option<f32> {
    let (edge, depth) = edge_depth(viewport, at)?;
    let step = AUTOSCROLL_MAX_STEP_PX * depth * depth;
    let moved = match edge {
        ScrollEdge::Up => scroll_top - step,
        ScrollEdge::Down => scroll_top + step,
    };
    let max_top = (content_height - viewport.height()).max(0.0);
    let held = moved.clamp(0.0, max_top);
    if unchanged(held, scroll_top) {
        return None;
    }
    Some(held)
}

/// Whether a step leaves the offset where it was, so the list cannot move
/// further toward that edge (design D9).
fn unchanged(held: f32, scroll_top: f32) -> bool {
    matches!(held.partial_cmp(&scroll_top), Some(Ordering::Equal) | None)
}
