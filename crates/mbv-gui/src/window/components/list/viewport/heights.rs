//! The row heights a list level paints (design D3): one height per role, as the
//! level's own constants.
//!
//! The base owns the placement and the level owns the numbers. A level states
//! its heights once, and the viewport derives every row's top edge, the list's
//! painted height, the virtual window, and the two spacers from them, so a row
//! model carries neither a top edge nor a height (design D3).

use crate::bridge::frame::list::GuiRowRole;
use crate::window::components::list::ListRow;

/// The heights one list level paints, keyed by row role (design D3).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RowHeights {
    /// A tree list's top-level row, or a flat list's ordinary row.
    pub root: f32,
    /// A tree list's collection band, which heads a group of top-level rows.
    pub collection: f32,
    /// A tree row that opens to show children.
    pub branch: f32,
    /// A row with no children.
    pub leaf: f32,
    /// A letter or section heading.
    pub heading: f32,
    /// The gap between two grouped sections.
    pub spacer: f32,
    /// A draft field row, such as the Playlists rename row.
    pub field: f32,
}

impl RowHeights {
    /// The heights of a list whose rows all paint `row`: a flat list's rows, the
    /// Queue's slots, or a Workspace table's data rows. The level states its own
    /// value for every role its rows carry.
    #[must_use]
    pub const fn uniform(row: f32) -> Self {
        Self {
            root: row,
            collection: row,
            branch: row,
            leaf: row,
            heading: row,
            spacer: row,
            field: row,
        }
    }

    /// The height the level paints for `row` (design D1, D3): the role's
    /// height plus the extra height the row carries, which the level's paint
    /// step sets.
    #[must_use]
    pub fn of<Key, Extra>(self, row: &ListRow<Key, Extra>) -> f32 {
        self.height(row.role) + row.extra_height
    }

    /// The height the level paints for `role`, with no well gap.
    #[must_use]
    pub fn height(self, role: GuiRowRole) -> f32 {
        match role {
            GuiRowRole::Root => self.root,
            // A collection row heads its top-level rows instead of standing
            // among them, so a level states its band's height on its own
            // (change `tree-list-visual-hierarchy` design D2).
            GuiRowRole::Collection => self.collection,
            GuiRowRole::Branch => self.branch,
            GuiRowRole::Leaf => self.leaf,
            GuiRowRole::Heading => self.heading,
            GuiRowRole::Spacer => self.spacer,
            GuiRowRole::Field => self.field,
        }
    }
}
