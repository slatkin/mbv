//! LIST BASE's viewport (design D3, D11): the native scroll, the virtual window
//! over fixed-height rows, the spacers that hold the scroll range of the rows
//! outside it, and the two facts only the DOM holds — the measured viewport
//! height and the native scroll offset — which the list reports to its own
//! scroll store.
//!
//! The row geometry is keyed by role ([`RowHeights`]): a level names one height
//! per row role it paints (design D3), and the viewport places every row from
//! those heights, so a level's row model carries no top edge and no height of
//! its own. The window and the offset rules are the Library list's algorithm,
//! made the base's (`library_virtual_list`).
//!
//! The scroll store belongs to the window (design D11): [`ListScroll`] is the
//! value a list's state holds, the list state's measure and step writes are the
//! rules its keys, its native scroll, and its measurement share, and the shell
//! reads that value and reports the DOM's two facts back into it.
//!
//! The drag is the viewport's press (design D3): a plain primary press on a row
//! of a source list arms the window's one drag over the level's row boxes — the
//! boxes [`use_list_rows`] built, because the level's row build passed its sink
//! — with the rows the level's rule carries and the card the row paints
//! (`press`). The window root captures the pointer for the drag and drives it
//! (`gui-native-drag-and-drop` design D2), so a source list that unmounts
//! mid-drag keeps its drag.
//!
//! The scrollbar is the list's own (`scrollbar`): Blitz's overlay scrollbar
//! fades out and refuses the pointer while hidden, so the shell hides it and
//! paints a track and a thumb the scroll store places, the pointer drags, and a
//! track press jumps.

mod box_drag;
mod cached;
pub(in crate::window::components) mod drop_line;
pub(in crate::window::components) mod heights;
mod press;
mod scroll;
mod scrollbar;
mod shell;
#[cfg(test)]
mod tests;
mod window;

pub use cached::{ListRows, use_list_rows};
pub use heights::RowHeights;
pub(in crate::window::components) use scroll::set_scroll_top;
pub use scroll::{
    ListMove, ListScroll, clamp_scroll_top_to, initial_list_scroll, layout_change_scroll_top,
    measure_scroll_top, reset_scroll_top, scroll_step, scroll_top_to_show_cursor, wheel_scroll_top,
};
pub use shell::{Collapse, ViewportWiring, list_viewport};
pub(in crate::window::components::list) use window::in_view_span;
pub use window::{
    ListWindow, ROWS_IN_VIEW_OVERSCAN, RowLayout, remap_scroll_top, rows_in_view_keys,
};
