//! The virtual window over a list's rows (design D3): the rows a viewport
//! paints, the list's painted height, and the row keys a `RowsInView` report
//! carries.
//!
//! The algorithm is the Library list's, made the base's
//! (`window/library/list/geometry.rs`, `library_virtual_list`): only the rows
//! that intersect the measured viewport paint, and the two spacers the shell
//! paints hold the scroll range of the rows outside it. The heights come from
//! [`RowHeights`], keyed by the row's role (design D3), so a level's row model
//! carries no geometry of its own.

use crate::bridge::frame::list::GuiRowKey;

use super::heights::RowHeights;
use crate::window::components::list::{ListRow, ListSink};

/// The rows a `RowsInView` report adds above and below the painted window (a
/// `gui-delineated-rows` design D7 rule the base keeps): the row art of the
/// rows just outside the viewport is fetched too, so a scroll of up to a screen
/// paints no empty thumb.
pub const ROWS_IN_VIEW_OVERSCAN: usize = 16;

/// The half-open range of row indexes the viewport paints (design D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListWindow {
    /// The first row in view.
    pub start: usize,
    /// One past the last row in view.
    pub end: usize,
}

/// The rows that intersect `[scroll_top, scroll_top + viewport_height)` (design
/// D3): an unmeasured viewport paints nothing, so a long list never paints in
/// full while it waits for its first measurement.
#[must_use]
pub fn list_window<Key, Extra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    scroll_top: f32,
    viewport_height: f32,
) -> ListWindow {
    if viewport_height <= 0.0 {
        return ListWindow { start: 0, end: 0 };
    }
    let top = scroll_top.max(0.0);
    let bottom = top + viewport_height;
    let mut edge = 0.0;
    let mut start = None;
    let mut end = 0;
    for (index, row) in rows.iter().enumerate() {
        let height = heights.height(row.role);
        if start.is_none() && edge + height > top {
            start = Some(index);
        }
        if start.is_some() && edge < bottom {
            end = index + 1;
        } else if start.is_some() {
            break;
        }
        edge += height;
    }
    match start {
        Some(start) => ListWindow { start, end },
        None => ListWindow {
            start: rows.len(),
            end: rows.len(),
        },
    }
}

/// The painted height of the whole list: the sum of its rows' heights (design
/// D3).
#[must_use]
pub fn rows_height<Key, Extra>(rows: &[ListRow<Key, Extra>], heights: RowHeights) -> f32 {
    rows.iter().map(|row| heights.height(row.role)).sum()
}

/// The top edge of the row at `index`, from the list's first row (design D3).
#[must_use]
pub fn row_top<Key, Extra>(rows: &[ListRow<Key, Extra>], heights: RowHeights, index: usize) -> f32 {
    rows.iter()
        .take(index)
        .map(|row| heights.height(row.role))
        .sum()
}

/// The top edge and the painted height of the row at `index`, or `None` when
/// the list holds no such row (design D3).
#[must_use]
pub fn row_span<Key, Extra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    index: usize,
) -> Option<(f32, f32)> {
    let row = rows.get(index)?;
    Some((row_top(rows, heights, index), heights.height(row.role)))
}

/// The keys a `RowsInView` report carries (design D7): the painted window's rows
/// plus [`ROWS_IN_VIEW_OVERSCAN`] rows above and below it. An unmeasured
/// viewport reports no row, so the set arrives once the list is measured. Every
/// painted row names its key through the level's sink, the one mapping every
/// other crossing key uses; the core names the rows it holds a row art source
/// for, and a heading or a draft row resolves to none.
#[must_use]
pub fn rows_in_view_keys<Key: Clone + 'static, Extra>(
    rows: &[ListRow<Key, Extra>],
    window: ListWindow,
    sink: &ListSink<Key>,
) -> Vec<GuiRowKey> {
    let span = in_view_span(window, rows.len());
    rows[span.start..span.end]
        .iter()
        .map(|row| sink.row_key(row.key.clone()))
        .collect()
}

/// The row span an in-view report carries for `window`: the window's rows plus
/// [`ROWS_IN_VIEW_OVERSCAN`] either side of them, held inside a list of `len`
/// rows. An empty window reports no row, so an unmeasured list reports none.
#[must_use]
pub(super) fn in_view_span(window: ListWindow, len: usize) -> ListWindow {
    if window.end <= window.start {
        return ListWindow { start: 0, end: 0 };
    }
    ListWindow {
        start: window.start.saturating_sub(ROWS_IN_VIEW_OVERSCAN),
        end: window.end.saturating_add(ROWS_IN_VIEW_OVERSCAN).min(len),
    }
}
