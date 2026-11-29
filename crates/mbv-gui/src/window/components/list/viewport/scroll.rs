//! A list's scroll store and the offset rules every list shares (design D3,
//! D11): the native offset and the measured viewport height, the clamp that
//! keeps an offset inside the list's range, the offset that keeps a selected row
//! fully visible, and the offset a viewport measurement leaves.
//!
//! The store belongs to the window (design D11): a list's state holds one
//! [`ListScroll`], the shell reads it and reports the DOM's measured height and
//! native offset back into it, and [`set_scroll_top`] and [`measure_viewport`]
//! are the writes a scroll key, a native scroll, and a measurement share. A
//! write that changes nothing marks no subscriber, so a measurement and the
//! element's own scroll mirror never chase each other.

use dioxus_native::prelude::{ReadableExt, Signal, WritableExt};

use super::heights::RowHeights;
use super::window::{row_span, rows_height};
use crate::window::components::list::{ListRow, RowExtra};

/// A list movement the window's movement keys name (design D3, D7): row by row
/// for Up and Down, one viewport for Page Up and Page Down, and the list's ends
/// for Home and End. The key map routes the key, LIST BASE moves the offset, so
/// every list scrolls by one rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMove {
    /// One row up.
    Up,
    /// One row down.
    Down,
    /// One viewport up.
    PageUp,
    /// One viewport down.
    PageDown,
    /// The list's first row.
    Home,
    /// The list's last row.
    End,
}

/// One list's scroll position: the native offset in pixels, and the viewport
/// height the list measured (`0` until it measures).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ListScroll {
    /// The list's native scroll offset, in pixels.
    pub scroll_top: f32,
    /// The viewport height the list measured, in pixels.
    pub viewport_height: f32,
}

/// The state a list's scroll store starts with: unscrolled and unmeasured.
#[must_use]
pub fn initial_list_scroll() -> ListScroll {
    ListScroll::default()
}

/// Write one value into a list's scroll store; an unchanged value writes
/// nothing, so it marks no subscriber.
fn write(store: Signal<ListScroll>, next: ListScroll) {
    let mut store = store;
    if *store.peek() != next {
        store.set(next);
    }
}

/// Return a list's scroll offset to the top, keeping its measured viewport
/// (gui-flat-list-sort design D7): a list whose sort changed starts at its
/// first row, because the whole list reorders under it. An unchanged offset
/// marks no subscriber.
pub fn reset_scroll_top(store: Signal<ListScroll>) {
    let held = *store.peek();
    if held.scroll_top == 0.0 {
        return;
    }
    write(
        store,
        ListScroll {
            scroll_top: 0.0,
            viewport_height: held.viewport_height,
        },
    );
}

/// Write a scroll offset into a list's store, held inside the list's range
/// (design D6 of `gui-pointer-target-interaction`): the one settle a scroll key,
/// its native scroll, and its measurement share, so the store never holds an
/// offset its rows cannot paint. `total` is the list's painted height, which the
/// caller reads from the layout it already holds, so a scroll report walks no
/// row.
pub fn set_scroll_top(store: Signal<ListScroll>, total: f32, scroll_top: f32) {
    let held = *store.peek();
    write(
        store,
        ListScroll {
            scroll_top: clamp_offset(total, scroll_top, held.viewport_height),
            viewport_height: held.viewport_height,
        },
    );
}

/// Report a list's measured viewport height (design D3, D12 of
/// `add-gui-library-panel`): the rows in view follow it, the scroll offset stays
/// inside the narrower range, and a measurement that moves the viewport keeps
/// the selected row in view.
pub fn measure_viewport<Key: PartialEq, Extra: RowExtra>(
    store: Signal<ListScroll>,
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    selected: Option<&Key>,
    viewport_height: f32,
) {
    let held = *store.peek();
    write(
        store,
        ListScroll {
            scroll_top: measure_scroll_top(rows, heights, selected, held, viewport_height),
            viewport_height,
        },
    );
}

/// A scroll offset held inside the list's scrollable range (design D3).
#[must_use]
pub fn clamp_scroll_top<Key, Extra: RowExtra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    scroll_top: f32,
    viewport_height: f32,
) -> f32 {
    clamp_offset(rows_height(rows, heights), scroll_top, viewport_height)
}

/// A scroll offset held inside a list's scrollable range, from its painted
/// height (design D3): the clamp a caller that holds no rows shares.
#[must_use]
pub fn clamp_scroll_top_to(total: f32, scroll_top: f32, viewport_height: f32) -> f32 {
    clamp_offset(total, scroll_top, viewport_height)
}

/// A scroll offset held inside a list's scrollable range, from its painted
/// height (design D3).
fn clamp_offset(total: f32, scroll_top: f32, viewport_height: f32) -> f32 {
    let max = (total - viewport_height.max(0.0)).max(0.0);
    scroll_top.max(0.0).min(max)
}

/// The scroll offset one movement key leaves (design D3, D7): Up and Down move
/// by the height of the row at the list's top edge, Page Up and Page Down by the
/// measured viewport, and Home and End go to the list's ends. The offset stays
/// inside the list's range.
#[must_use]
pub fn scroll_step<Key, Extra: RowExtra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    view: ListScroll,
    mv: ListMove,
) -> f32 {
    let step = match mv {
        ListMove::Up => -top_row_height(rows, heights, view.scroll_top),
        ListMove::Down => top_row_height(rows, heights, view.scroll_top),
        ListMove::PageUp => -view.viewport_height,
        ListMove::PageDown => view.viewport_height,
        ListMove::Home => return clamp_scroll_top(rows, heights, 0.0, view.viewport_height),
        ListMove::End => {
            return clamp_scroll_top(
                rows,
                heights,
                rows_height(rows, heights),
                view.viewport_height,
            );
        }
    };
    clamp_scroll_top(rows, heights, view.scroll_top + step, view.viewport_height)
}

/// The height of the row that covers the list's top edge (design D3): the row
/// the first visible pixel belongs to, the last row's height while the offset
/// lies past them, and no step while the list paints nothing.
fn top_row_height<Key, Extra: RowExtra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    scroll_top: f32,
) -> f32 {
    let top = scroll_top.max(0.0);
    let mut edge = 0.0;
    for row in rows {
        let height = heights.of(row);
        if edge + height > top {
            return height;
        }
        edge += height;
    }
    rows.last().map_or(0.0, |row| heights.of(row))
}

/// The scroll offset that keeps the selected row fully visible (design D3): the
/// row's top when it sits above the viewport, its bottom edge when it sits
/// below, and an unchanged, clamped offset while it already shows. A selection
/// that names no row moves nothing, and an unmeasured viewport scrolls nothing.
#[must_use]
pub fn scroll_top_to_show_cursor<Key: PartialEq, Extra: RowExtra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    selected: Option<&Key>,
    scroll_top: f32,
    viewport_height: f32,
) -> f32 {
    let span = selected
        .and_then(|selected| rows.iter().position(|row| &row.key == selected))
        .and_then(|index| row_span(rows, heights, index));
    scroll_top_to_show_span(
        span,
        rows_height(rows, heights),
        scroll_top,
        viewport_height,
    )
}

/// The scroll offset that keeps the row at `span` fully visible (design D3):
/// the row's top when it sits above the viewport, its bottom edge when it sits
/// below, and an unchanged, clamped offset while it already shows. `total` is
/// the list's painted height, so a caller that holds the span and the height
/// rather than the rows applies the same rule. A span that names no row moves
/// nothing, and an unmeasured viewport scrolls nothing.
#[must_use]
pub fn scroll_top_to_show_span(
    span: Option<(f32, f32)>,
    total: f32,
    scroll_top: f32,
    viewport_height: f32,
) -> f32 {
    let top = scroll_top.max(0.0);
    let Some((edge, height)) = span.filter(|_| viewport_height > 0.0) else {
        return clamp_offset(total, top, viewport_height);
    };
    if edge < top {
        clamp_offset(total, edge, viewport_height)
    } else if edge + height > top + viewport_height {
        clamp_offset(total, edge + height - viewport_height, viewport_height)
    } else {
        clamp_offset(total, top, viewport_height)
    }
}

/// Reveal the row at `span` in a list's store (design D3; task 10 correction):
/// the offset [`scroll_top_to_show_span`] leaves, written into the list's
/// scroll store so the window paints the row and the shell scrolls to it. The
/// row-mounted DOM reveal only fires on a row the window mounts, so the base
/// makes this write itself when a key jumps past the window's overscan. An
/// unchanged offset marks no subscriber.
pub fn reveal_span(store: Signal<ListScroll>, total: f32, span: (f32, f32)) {
    let held = *store.peek();
    let scroll_top =
        scroll_top_to_show_span(Some(span), total, held.scroll_top, held.viewport_height);
    write(
        store,
        ListScroll {
            scroll_top,
            viewport_height: held.viewport_height,
        },
    );
}

/// The scroll offset a measured viewport leaves (design D3): the held offset
/// inside the new range, and the selected row scrolled fully back into view when
/// the measurement moved the viewport and the row showed in the old one. A
/// selection the user had already scrolled out of view stays out of view, so a
/// resize never pulls the list back to a row the user left. A first measurement
/// — no viewport before it — scrolls nothing.
#[must_use]
pub fn measure_scroll_top<Key: PartialEq, Extra: RowExtra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    selected: Option<&Key>,
    held: ListScroll,
    viewport_height: f32,
) -> f32 {
    let clamped = clamp_scroll_top(rows, heights, held.scroll_top, viewport_height);
    if !viewport_moved(held.viewport_height, viewport_height)
        || !selected_shows(rows, heights, selected, held)
    {
        return clamped;
    }
    scroll_top_to_show_cursor(rows, heights, selected, clamped, viewport_height)
}

/// Whether a measurement moves the viewport: a difference under one pixel is
/// the same height, so a repaint of an unchanged box scrolls nothing.
fn viewport_moved(before: f32, after: f32) -> bool {
    (after - before).abs() >= 1.0
}

/// Whether the selected row showed, at least in part, in the viewport `held`
/// names: the row a resize's reveal starts from.
fn selected_shows<Key: PartialEq, Extra: RowExtra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    selected: Option<&Key>,
    held: ListScroll,
) -> bool {
    let top = held.scroll_top.max(0.0);
    let bottom = top + held.viewport_height;
    rows.iter()
        .position(|row| Some(&row.key) == selected)
        .and_then(|index| row_span(rows, heights, index))
        .is_some_and(|(edge, height)| edge < bottom && edge + height > top)
}
