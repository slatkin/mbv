//! The row heights a list level paints (design D3): one height per role, as the
//! level's own constants.
//!
//! The base owns the placement and the level owns the numbers. A level states
//! its heights once, and the viewport derives every row's top edge, the list's
//! painted height, the virtual window, and the two spacers from them, so a row
//! model carries neither a top edge nor a height (design D3).

use crate::bridge::frame::list::GuiRowRole;
use crate::window::components::list::ListRow;
use crate::window::components::list::row::{
    RowExtra, TreeRowFacts, WELL_GAP_BOTTOM_PX, WELL_GAP_TOP_PX, WellEdge,
};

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
        self.of_facts(row.role, row.extra.tree_facts())
    }

    /// The height of a neutral row that carries no tree facts: `role`'s height,
    /// with no well gap.
    #[must_use]
    pub fn of_role(self, role: GuiRowRole) -> f32 {
        self.of_facts(role, None)
    }

    /// The height of `role` plus the gaps `facts` carry (design D3): 4 px above a
    /// `First` or `Only` leaf and 6 px below a `Last` or `Only` leaf, as part of
    /// the row's height. A branch or a row with no facts adds nothing.
    fn of_facts(self, role: GuiRowRole, facts: Option<TreeRowFacts>) -> f32 {
        let Some(TreeRowFacts::Leaf { well }) = facts else {
            return self.height(role);
        };
        let gap = match well {
            WellEdge::Only => WELL_GAP_TOP_PX + WELL_GAP_BOTTOM_PX,
            WellEdge::First => WELL_GAP_TOP_PX,
            WellEdge::Last => WELL_GAP_BOTTOM_PX,
            WellEdge::Middle => 0.0,
        };
        self.height(role) + gap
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
