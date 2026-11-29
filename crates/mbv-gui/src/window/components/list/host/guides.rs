//! LIST BASE's tree guides and subtree facts (design D3; `gui-tree-indent-guides`
//! design D1 to D3): the guide segments a row paints, the label inset a nested
//! row takes, and the two facts the shell derives from the rows for the row host.
//!
//! The guide painter is the window's one `TreeGuide` part: each row paints its
//! own segment from its top to its bottom, so adjacent rows' segments meet and
//! the guide reads as one line under any scroll. A row inside an open subtree
//! passes its ancestors' guides through; an open parent starts its own guide
//! under its leading element. The base decides which segments a role and depth
//! paint, so the three trees cannot drift.
//!
//! The shell derives the two subtree facts from the rows' depths: a row that
//! closes an open subtree paints the divider its parent gave up, and an open
//! parent that shows children starts its guide instead of its divider.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowRole;
use crate::window::components::list::ListRow;
use crate::window::components::tree_guide::{
    GuideTone, LEAF_INSET_X, NESTED_INSET_X, TOP_GUIDE_X, TreeGuide, leaf_guides,
    nested_parent_guides, parent_guide_start,
};

/// What the rows' depths say about one row (design D3): whether the row closes
/// an open subtree, and whether it is an open parent that shows children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::window::components::list) struct SubtreeFacts {
    /// The row closes an open subtree: it takes the divider its parent gave up.
    pub(in crate::window::components::list) tail: bool,
    /// The row is open and its next row is one depth below it: it starts its own
    /// guide and gives up its divider.
    pub(in crate::window::components::list) shows_children: bool,
}

/// The subtree facts of the row at `index` (design D3): a descendant row whose
/// next row is not deeper closes its subtree, and an open row whose next row is
/// deeper shows children. A `Field` row's fact is its own open fact — the
/// parent's, which the level's source carries — because the guide that crosses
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

/// A nested row's label inset, in pixels from the row box's left edge: a child
/// of a top-level row clears the top-level guide, and a child of a nested parent
/// clears both guides.
pub(in crate::window::components::list) fn inset(depth: usize) -> f32 {
    match depth {
        0 => 0.0,
        1 => NESTED_INSET_X,
        _ => LEAF_INSET_X,
    }
}

/// The guides one row paints (design D3): a top-level row paints none, except
/// that an open parent starts its own guide under its leading element; a child
/// of a top-level row passes that parent's guide through, and an open nested
/// parent starts its own; a row below the second level passes both.
pub(in crate::window::components::list) fn row_guides(
    role: GuiRowRole,
    depth: usize,
    height: f32,
    shows_children: bool,
) -> Element {
    match depth {
        0 => {
            if shows_children {
                parent_guide_start(TOP_GUIDE_X, height, 0.0)
            } else {
                rsx! {}
            }
        }
        1 => {
            if role == GuiRowRole::Branch {
                nested_parent_guides(height, shows_children)
            } else if role == GuiRowRole::Field && !shows_children {
                // A draft field's guide is its parent's pass-through, and it
                // crosses only while the parent shows children — the rename of
                // a closed parent paints no guide, as it never did.
                rsx! {}
            } else {
                rsx! {
                    TreeGuide { x: TOP_GUIDE_X, tone: GuideTone::Top, top: 0.0, bottom: 0.0 }
                }
            }
        }
        _ => leaf_guides(),
    }
}
