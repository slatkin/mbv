//! The row heights a list level paints (design D3): one height per role, as the
//! level's own constants.
//!
//! The base owns the placement and the level owns the numbers. A level states
//! its heights once, and the viewport derives every row's top edge, the list's
//! painted height, the virtual window, and the two spacers from them, so a row
//! model carries neither a top edge nor a height (design D3).

use crate::bridge::frame::list::GuiRowRole;
use crate::window::components::list::ListRow;
use crate::window::components::list::row::{RowExtra, TreeRowFacts};

/// The heights one list level paints, keyed by row role (design D3).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RowHeights {
    /// A tree list's top-level row, or a flat list's ordinary row.
    pub root: f32,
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
            branch: row,
            leaf: row,
            heading: row,
            spacer: row,
            field: row,
        }
    }

    /// The height the level paints for `row` (design D3): the role's height
    /// plus the well gaps the row's [`TreeRowFacts`] carry. A row that carries
    /// no tree facts keeps the role's height, as before.
    #[must_use]
    pub fn of<Key, Extra: RowExtra>(self, row: &ListRow<Key, Extra>) -> f32 {
        match row.extra.tree_facts() {
            Some(TreeRowFacts::Leaf { well }) => {
                self.height(row.role) + well.top_gap() + well.bottom_gap()
            }
            _ => self.height(row.role),
        }
    }

    /// The height the level paints for `role`, with no well gap.
    #[must_use]
    pub fn height(self, role: GuiRowRole) -> f32 {
        match role {
            GuiRowRole::Root => self.root,
            GuiRowRole::Branch => self.branch,
            GuiRowRole::Leaf => self.leaf,
            GuiRowRole::Heading => self.heading,
            GuiRowRole::Spacer => self.spacer,
            GuiRowRole::Field => self.field,
        }
    }
}
