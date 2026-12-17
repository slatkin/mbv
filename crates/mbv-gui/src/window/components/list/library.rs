//! LIBRARY LIST (`gui-component-architecture` design D1, D2, D4, D6, D7, D10,
//! D11): the list level every Library destination paints. It extends LIST BASE
//! with the facts only a Library list has — the neutral [`GuiListFrame`]'s
//! rows, the `/` filter that picks them, the letter headings and the A to Z
//! rail, the header BAR, and the sort control — and it names its own key map
//! (task 6.3).
//!
//! The level takes one frame and paints it: a source over the frame's rows, the
//! base's viewport, the rail beside it, and the header band above it. It owns no
//! row, no filter, and no scroll of its own: the rows are the frame's, the
//! interaction state is the window's list map (design D11,
//! [`ListStates`](crate::window::list_states::ListStates)), and the mechanics are
//! the base's.
//!
//! The level's look is a value at its root (design D10): a lettered list keeps
//! the base's letter-heading tokens, and a list whose headings are section names
//! paints the section tokens instead. Both are the look the destinations paint
//! today.

mod fact_columns;
mod grid;
mod header;
mod heights;
mod keys;
mod rail;
mod rows;
mod source;
// The summary panel paints the Library list's own rows through the base
// (`library-summary-panel` design D3), so it reads the list's row fill tokens
// and the tree's row heights: those two parts are visible to LIST, and to
// nothing outside it.
pub(in crate::window::components::list) mod tree;
pub(in crate::window::components::list) mod view;

pub use keys::route_library_list_key;
pub use tree::LibraryTreeView;
pub use view::{LibraryListView, library_list_content_height};
