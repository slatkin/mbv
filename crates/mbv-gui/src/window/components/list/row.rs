//! One row of a list level (design D2, D3): the neutral row the core minted,
//! keyed by the level's own identity, with the level's own cells as a
//! [`RowExtra`].
//!
//! The base paints the row's shared parts — the role's shape, the cell layout,
//! the play mark, the art thumb, the fills, the hover actions (design D3) — and
//! the level's [`RowExtra`] paints the cells that only it has: the Queue's
//! ordinal and ring, the Workspace's column grid. The extra stays data; it is
//! the level's own value, and the base never reaches inside it.

use std::fmt::Debug;

use dioxus_native::prelude::Element;

use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowRole, GuiRowSpanFrame, GuiRowThumbFrame,
};

use super::private;

/// The cells one level paints beside the shared ones (design D2, D3).
pub trait RowExtra: private::Sealed + Clone + PartialEq + Debug + 'static {
    /// Paint the level's own cells for `cells`, or `None` when the level paints
    /// none there — the Library list's `()`.
    fn paint(&self, cells: &GuiRowCellsFrame) -> Option<Element>;
}

impl private::Sealed for () {}

/// The Library list's rows carry no cells of their own beyond the shared ones.
impl RowExtra for () {
    fn paint(&self, _cells: &GuiRowCellsFrame) -> Option<Element> {
        None
    }
}

/// One row of a list level (design D2, D3, D6): the level's identity, the
/// neutral facts the core minted, and the level's own cells.
#[derive(Debug, Clone, PartialEq)]
pub struct ListRow<Key, Extra> {
    /// The level's stable identity for the row: the value a key act, a pointer
    /// marker, and a reorder drop name.
    pub key: Key,
    /// The part the row plays in its list.
    pub role: GuiRowRole,
    /// The row's depth in a tree list; zero at a flat list's top level.
    pub depth: usize,
    /// The row's text cells.
    pub cells: GuiRowCellsFrame,
    /// The row's played or resume state, `None` on a list that carries none.
    pub play: Option<GuiHomeRowStateFrame>,
    /// Whether the playhead is on this row.
    pub playing: bool,
    /// The row's span on its item's timeline, `None` on every other row.
    pub span: Option<GuiRowSpanFrame>,
    /// The row's art thumb, `None` on a row that paints none.
    pub art: Option<GuiRowThumbFrame>,
    /// Whether the row opens to show children.
    pub expandable: bool,
    /// The hover controls the row offers.
    pub hover_actions: GuiRowActionsFrame,
    /// The level's own cells.
    pub extra: Extra,
}

impl<Extra> ListRow<GuiRowKey, Extra> {
    /// The row from one neutral row frame and the level's own cells: the
    /// frame's key is the level's key, so a Library list names its rows by the
    /// core's own key.
    #[must_use]
    pub fn from_frame(frame: GuiListRowFrame, extra: Extra) -> Self {
        Self {
            key: frame.key,
            role: frame.role,
            depth: frame.depth,
            cells: frame.cells,
            play: frame.play,
            playing: frame.playing,
            span: frame.span,
            art: frame.art,
            expandable: frame.expandable,
            hover_actions: frame.hover_actions,
            extra,
        }
    }
}

/// Whether a key acts on a row of `role` (design D3): a heading and a spacer
/// paint no press, so their pointer marker names no row and a key over them
/// acts on nothing.
#[must_use]
pub fn role_takes_press(role: GuiRowRole) -> bool {
    !matches!(role, GuiRowRole::Heading | GuiRowRole::Spacer)
}
