//! A list's scroll store and the offset rules every list shares (design D2,
//! D11): the native offset and the measured viewport height, the clamp that
//! keeps an offset inside the list's range, the offset that keeps a selected row
//! fully visible, and the offset a viewport measurement leaves.
//!
//! The store belongs to the window (design D11): a list's state holds one
//! [`ListScroll`], the shell reads it and reports the DOM's measured height and
//! native offset back into it, and [`ListStates`](crate::window::list_states)
//! owns its writes. A write that changes nothing marks no subscriber, so a
//! measurement and the element's own scroll mirror never chase each other.
//!
//! Every rule reads the list's painted [`RowLayout`]: a row step is one
//! partition point, and an end or a clamp is its painted height. The only
//! remaining scan is the key-position match a reveal makes over the rows.

use dioxus_native::prelude::dioxus_html::geometry::WheelDelta;
use dioxus_native::prelude::{ReadableExt, Signal, WritableExt};

use super::window::RowLayout;
use crate::window::components::list::ListRow;
use crate::window::input::f32_from_f64;

/// The content pixels one wheel line scrolls, matching Blitz's own wheel rule, so
/// a box that moves a list itself moves it as far as a wheel over a row does.
const WHEEL_LINE_PX: f64 = 20.0;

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
/// the list measured (`0` until it measures).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ListScroll {
    /// The list's native scroll offset, in pixels.
    pub scroll_top: f32,
    /// The viewport height the list measured, in pixels.
    pub viewport_height: f32,
    /// The viewport width the list measured, in pixels: the scroller's border
    /// box width (gui-library-first-layout design D8). The rows in view follow
    /// the height, and a flat list's Fact columns and the Large row it paints
    /// follow this width, so the same `onresize` report carries both.
    pub viewport_width: f32,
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

/// Write the scroll offset a scrollbar drag or a track press names into a
/// list's store, keeping its measured viewport (design D3): the scrollbar
/// holds the offset inside the list's range before it writes, and the shell's
/// mirror scrolls the element to it. An unchanged offset marks no subscriber.
/// The list drag's autoscroll is the other caller (gui-native-drag-and-drop
/// design D9), and it holds its offset inside the range for the same reason;
/// the store itself does not clamp.
pub(in crate::window::components) fn set_scroll_top(store: Signal<ListScroll>, scroll_top: f32) {
    let held = *store.peek();
    write(
        store,
        ListScroll {
            scroll_top,
            viewport_height: held.viewport_height,
            viewport_width: held.viewport_width,
        },
    );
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
            viewport_width: held.viewport_width,
        },
    );
}

/// A scroll offset held inside a list's scrollable range, from its painted
/// height (design D3): the clamp a caller that holds no rows shares.
#[must_use]
pub fn clamp_scroll_top_to(total: f32, scroll_top: f32, viewport_height: f32) -> f32 {
    clamp_offset(total, scroll_top, viewport_height)
}

/// The scroll offset one wheel event leaves (design D3 of
/// `tree-accordion-library-roots`): the list's own offset moved by the event's
/// distance — pixels as they are, lines by [`WHEEL_LINE_PX`], pages by the
/// measured viewport — held inside the list's range.
///
/// The list's own scrollbar and its pinned band are no scroll containers and the
/// scroller is not their ancestor, so Blitz's wheel rule finds no scroll box
/// under the pointer and each moves the store with this rule instead. The sign
/// is Blitz's: a wheel delta names the content's movement, so a positive one
/// scrolls the list back towards its first row.
#[must_use]
pub fn wheel_scroll_top(total: f32, view: ListScroll, delta: WheelDelta) -> f32 {
    let distance = match delta {
        WheelDelta::Pixels(delta) => delta.y,
        WheelDelta::Lines(delta) => delta.y * WHEEL_LINE_PX,
        WheelDelta::Pages(delta) => delta.y * f64::from(view.viewport_height),
    };
    clamp_offset(
        total,
        view.scroll_top - f32_from_f64(distance),
        view.viewport_height,
    )
}

/// A scroll offset held inside a list's scrollable range, from its painted
/// height (design D3).
fn clamp_offset(total: f32, scroll_top: f32, viewport_height: f32) -> f32 {
    let max = (total - viewport_height.max(0.0)).max(0.0);
    scroll_top.max(0.0).min(max)
}

/// The scroll offset one movement key leaves (design D2, D7): Up and Down move
/// by the height of the row at the list's top edge, Page Up and Page Down by the
/// measured viewport, and Home and End go to the list's ends. The offset stays
/// inside the list's range. Every read is the layout's: one partition point for
/// a row step, and the painted height for an end or a clamp.
#[must_use]
pub fn scroll_step(layout: &RowLayout, view: ListScroll, mv: ListMove) -> f32 {
    let total = layout.total();
    let step = match mv {
        ListMove::Up => -layout.height_covering(view.scroll_top),
        ListMove::Down => layout.height_covering(view.scroll_top),
        ListMove::PageUp => -view.viewport_height,
        ListMove::PageDown => view.viewport_height,
        ListMove::Home => return clamp_offset(total, 0.0, view.viewport_height),
        ListMove::End => return clamp_offset(total, total, view.viewport_height),
    };
    clamp_offset(total, view.scroll_top + step, view.viewport_height)
}

/// The index of the selected row, `None` while no selection names a row: the
/// one key-position scan a reveal makes over the rows.
fn selected_index<Key: PartialEq, Extra>(
    rows: &[ListRow<Key, Extra>],
    selected: Option<&Key>,
) -> Option<usize> {
    selected.and_then(|selected| rows.iter().position(|row| &row.key == selected))
}

/// The scroll offset that keeps the selected row fully visible (design D2): the
/// row's top when it sits above the viewport, its bottom edge when it sits
/// below, and an unchanged, clamped offset while it already shows. A selection
/// that names no row moves nothing, and an unmeasured viewport scrolls nothing.
#[must_use]
pub fn scroll_top_to_show_cursor<Key: PartialEq, Extra>(
    rows: &[ListRow<Key, Extra>],
    layout: &RowLayout,
    selected: Option<&Key>,
    scroll_top: f32,
    viewport_height: f32,
) -> f32 {
    show_row(
        layout,
        selected_index(rows, selected),
        scroll_top,
        viewport_height,
    )
}

/// The scroll offset that keeps the row at `index` fully visible, from the
/// layout alone: the rule [`scroll_top_to_show_cursor`] applies once the key
/// position is known.
fn show_row(
    layout: &RowLayout,
    index: Option<usize>,
    scroll_top: f32,
    viewport_height: f32,
) -> f32 {
    let span = index.and_then(|index| layout.span(index));
    scroll_top_to_show_span(span, layout.total(), scroll_top, viewport_height)
}

/// The scroll offset a List layout change leaves (gui-library-first-layout
/// design D9): the display row that holds the picked key, scrolled fully into
/// view, else the list's top. A layout change rebuilds every row's display row,
/// width, and height, so the offset the user held names no row the new model
/// paints and the pick is the one row worth keeping on screen. A key the new
/// model does not hold — a pick the filter cut — leaves the list at its top.
#[must_use]
pub fn layout_change_scroll_top<Key: PartialEq, Extra>(
    rows: &[ListRow<Key, Extra>],
    layout: &RowLayout,
    picked: Option<&Key>,
    scroll_top: f32,
    viewport_height: f32,
) -> f32 {
    selected_index(rows, picked).map_or(0.0, |index| {
        show_row(layout, Some(index), scroll_top, viewport_height)
    })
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
            viewport_width: held.viewport_width,
        },
    );
}

/// Scroll the row at `span` to the top of a list's viewport, held inside the
/// list's range, and return the offset written. A pick the core moved rests at
/// the top, with the rows around it beneath.
pub fn scroll_span_to_top(store: Signal<ListScroll>, total: f32, span: (f32, f32)) -> f32 {
    let held = *store.peek();
    let scroll_top = clamp_offset(total, span.0, held.viewport_height);
    write(
        store,
        ListScroll {
            scroll_top,
            viewport_height: held.viewport_height,
            viewport_width: held.viewport_width,
        },
    );
    scroll_top
}

/// The scroll offset a measured viewport leaves (design D2): the held offset
/// inside the new range, and the selected row scrolled fully back into view when
/// the measurement moved the viewport and the row showed in the old one. A
/// selection the user had already scrolled out of view stays out of view, so a
/// resize never pulls the list back to a row the user left. A first measurement
/// — no viewport before it — scrolls nothing. The key position is scanned once,
/// and the reveal reuses it.
#[must_use]
pub fn measure_scroll_top<Key: PartialEq, Extra>(
    rows: &[ListRow<Key, Extra>],
    layout: &RowLayout,
    selected: Option<&Key>,
    held: ListScroll,
    viewport_height: f32,
) -> f32 {
    let index = selected_index(rows, selected);
    let clamped = clamp_offset(layout.total(), held.scroll_top, viewport_height);
    if !viewport_moved(held.viewport_height, viewport_height) || !index_shows(layout, index, held) {
        return clamped;
    }
    show_row(layout, index, clamped, viewport_height)
}

/// Whether a measurement moves the viewport: a difference under one pixel is
/// the same height, so a repaint of an unchanged box scrolls nothing.
fn viewport_moved(before: f32, after: f32) -> bool {
    (after - before).abs() >= 1.0
}

/// Whether the row at `index` showed, at least in part, in the viewport `held`
/// names: the row a resize's reveal starts from.
fn index_shows(layout: &RowLayout, index: Option<usize>, held: ListScroll) -> bool {
    let top = held.scroll_top.max(0.0);
    let bottom = top + held.viewport_height;
    index
        .and_then(|index| layout.span(index))
        .is_some_and(|(edge, height)| edge < bottom && edge + height > top)
}
