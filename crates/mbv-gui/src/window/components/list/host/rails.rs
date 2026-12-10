//! LIST BASE's tree rails and subtree facts (design D1, D2; `gui-tree-row-roles`):
//! the rail segment a row paints and the two facts the shell derives from the
//! rows for the row host.
//!
//! The rail painter is the window's one [`TreeRail`] part: each row paints its
//! own segment from its top to its bottom, so adjacent rows' segments meet and
//! the rail reads as one line under any scroll. An open root that shows children
//! paints the bright [`RailTone::Open`] rail at the list's left edge, and every
//! row of its subtree — a branch, a leaf strip, and a draft field under an open
//! parent — paints the muted [`RailTone::Group`] rail. The base decides which
//! role and depth paint which rail, so the three trees cannot drift.
//!
//! The shell derives the two subtree facts from the rows' depths: a row that
//! closes an open subtree paints the divider its parent gave up, and an open
//! parent that shows children starts its rail instead of its divider.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowRole;
use crate::window::components::list::ListRow;
use crate::window::components::tree_rail::{RailTone, TreeRail};

/// What the rows' depths say about one row (design D3): whether the row closes
/// an open subtree, and whether it is an open parent that shows children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::window::components::list) struct SubtreeFacts {
    /// The row closes an open subtree: it takes the divider its parent gave up.
    pub(in crate::window::components::list) tail: bool,
    /// The row is open and its next row is one depth below it: it starts its own
    /// rail and gives up its divider.
    pub(in crate::window::components::list) shows_children: bool,
}

/// The subtree facts of the row at `index` (design D3): a descendant row whose
/// next row is not deeper closes its subtree, and an open row whose next row is
/// deeper shows children. A `Field` row's fact is its own open fact — the
/// parent's, which the level's source carries — because the rail that crosses
/// a draft field follows the parent's children, not a child of the field's own.
pub(in crate::window::components::list) fn subtree_facts<Key, Extra>(
    rows: &[ListRow<Key, Extra>],
    index: usize,
    open: Option<bool>,
) -> SubtreeFacts {
    let row = &rows[index];
    let next = rows.get(index + 1);
    if row.role == GuiRowRole::Field {
        return SubtreeFacts {
            tail: false,
            shows_children: open == Some(true),
        };
    }
    let shows_children = open == Some(true) && next.is_some_and(|next| next.depth > row.depth);
    let tail = row.depth > 0 && next.is_none_or(|next| next.depth < row.depth);
    SubtreeFacts {
        tail,
        shows_children,
    }
}

/// The rail one row paints (design D1, D2): a root-like row paints the open rail
/// while it shows children; a `Branch`, a leaf strip, and a `Field` row under an
/// open parent paint the group rail. A row that is in no open subtree — a closed
/// top-level row, and a draft field row under a closed parent — paints none.
pub(in crate::window::components::list) fn row_rails(
    role: GuiRowRole,
    depth: usize,
    shows_children: bool,
) -> Element {
    match rail_tone(role, depth, shows_children) {
        Some(tone) => rsx! {
            TreeRail { tone }
        },
        None => rsx! {},
    }
}

/// The tone a row's rail paints, `None` on a row that paints none (design D1,
/// D2). The tone follows the row's role rather than its depth, because a Music
/// collection row puts the artist roots one depth down and they stay the roots
/// (`tree-accordion-library-roots` design D5): a `Root` and a `Collection` paint
/// the bright open rail while they show children, whatever depth they sit at,
/// and every row of their subtrees paints the muted group rail. A draft field
/// row's rail is its parent's pass-through, and it crosses only while the parent
/// shows children.
pub(in crate::window::components::list) fn rail_tone(
    role: GuiRowRole,
    depth: usize,
    shows_children: bool,
) -> Option<RailTone> {
    if matches!(role, GuiRowRole::Root | GuiRowRole::Collection) {
        return shows_children.then_some(RailTone::Open);
    }
    // A depth-0 row that is no root of a group — a flat list's row — paints no
    // rail at all.
    if depth == 0 {
        return None;
    }
    if role == GuiRowRole::Field && !shows_children {
        return None;
    }
    Some(RailTone::Group)
}
