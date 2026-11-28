//! LIST BASE (`gui-component-architecture` design D1, D2, D3, D10; invariant
//! 38): the window's one list. Every list the window paints — a Library
//! destination's flat or tree list, the Queue, and a Hero's Workspace table —
//! paints through this level, so one viewport, one row host, one hover and menu
//! path, one notice band, and one drag reorder serve them all.
//!
//! A level extends the base through the sealed [`ListSource`] and [`RowExtra`]
//! traits (design D2): the level names its own row key and its own cells, and
//! the base reads them as data. The implementors are the levels themselves —
//! LIBRARY LIST (`list/library/`), QUEUE (`list/queue/`), and WORKSPACE
//! (`list/workspace/`) — so the seal ([`private::Sealed`]) makes a list outside
//! this level a compile error. A level supplies [`ListCaps`], which switches on
//! the mechanics it paints (reorder, active row, letters, header), and a
//! [`ListSink`], which carries every act the level's rows and controls raise.
//!
//! The base takes data, never markup: a source carries its rows, its
//! capabilities, and its sink, and a level's look is a value at the level root
//! (design D10). No base prop holds an `Element`, a child, or a closure that
//! returns one (design D2), so no consumer can hand this level its own markup.
//!
//! The level's rows are painted at the level's own heights, keyed by row role
//! (design D3): [`viewport::RowHeights`] is a level constant, and the viewport
//! places every row from it.

mod caps;
mod host;
pub mod library;
mod notice;
mod row;
mod sink;
mod source;
pub mod viewport;

/// The seal (design D2): only the modules inside `list` can implement the
/// level traits, so no consumer can name itself a list or a list's cells.
mod private {
    /// The sealed supertrait of [`super::ListSource`] and [`super::RowExtra`].
    pub trait Sealed {}
}

pub use caps::{ListCap, ListCaps};
pub use library::{LibraryListView, LibraryTreeView};
pub use row::{ListRow, RowExtra, RowFill, RowState, painted_state, role_takes_press};
pub use sink::ListSink;
pub use source::ListSource;
