//! LIST BASE (`gui-component-architecture` design D1, D2, D3, D10; invariant
//! 38): the window's one list. Every list the window paints — a Library
//! destination's flat or tree list, the Library summary panel's five rows, the
//! Queue, and a Hero's Workspace table — paints through this level, so one
//! viewport, one row host, one hover and menu path, one notice band, and one
//! drag serve them all.
//!
//! A level extends the base through the sealed [`ListSource`] and [`RowExtra`]
//! traits (design D2): the level names its own row key and its own cells, and
//! the base reads them as data. The implementors are the levels themselves —
//! LIBRARY LIST (`list/library/`), the summary panel (`list/summary_panel/`),
//! QUEUE (`list/queue/`), and WORKSPACE (`list/workspace/`) — so the seal
//! ([`private::Sealed`]) makes a list outside this level a compile error. A level supplies [`ListCaps`], which switches on
//! the mechanics it paints or takes (active row, letters, header, and the
//! Library list's movement, filter, and node keys), and a [`ListSink`],
//! which carries every act the level's rows and controls raise. A level is a
//! drag source where its row boxes are built — its row build passes its sink to
//! [`viewport::use_list_rows`], and the shell reads the level's `drag_source`
//! back (`gui-native-drag-and-drop` design D3) — so a list that drags cannot
//! exist without its row boxes.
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
mod enqueue_source;
mod geometry;
mod host;
pub mod library;
mod notice;
pub mod queue;
mod row;
mod sink;
mod snapcast;
mod source;
mod summary_panel;
pub mod viewport;
pub mod workspace;

/// The seal (design D2): only the modules inside `list` can implement the
/// level traits, so no consumer can name itself a list or a list's cells.
mod private {
    /// The sealed supertrait of [`super::ListSource`] and [`super::RowExtra`].
    pub trait Sealed {}

    /// The level whose rows keep their own look (design D2, D3, D4): a
    /// painter that replaces the base's shared cells for a row. Only a level
    /// names one — the Workspace table's column grid — and the painter is the
    /// level's own, so it stays inside the level's module. The trait lives in
    /// this seal, so only the levels can name it.
    pub trait RowPainter: super::row::RowExtra {
        /// Paint the row's whole content instead of the base's shared cells,
        /// or `None` to keep the shared cells. The paint is sealed
        /// ([`LevelRow`](super::row::LevelRow)), so the painter reads the
        /// base's facts and names none of its own.
        fn paint_row(
            paint: &super::row::LevelRow<'_, Self>,
        ) -> Option<dioxus_native::prelude::Element>;
    }
}

pub use caps::{ListCap, ListCaps};
pub use library::{LibraryListHeader, LibraryListView, LibraryTreeView};
pub use queue::QueueView;
pub use row::{
    ListRow, RowExtra, RowFill, RowMotion, RowState, TileBox, marked_state, painted_state,
    role_name, role_offers_actions, role_takes_press,
};
pub use sink::{ListSink, RowSender};
pub(crate) use snapcast::{SnapcastView, menu_row_keys, rename_start, snapcast_list_id};
pub use source::ListSource;
pub use summary_panel::LibrarySummaryPanel;
pub use workspace::WorkspaceView;
