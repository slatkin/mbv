//! TREE's row geometry (design D4; change `tree-list-visual-hierarchy` design
//! D2): the one source of the tree's own row heights and its Branch swatch
//! side.
//!
//! The level's heights and its painters both read these, so a leaf button and
//! the row the viewport lays it in cannot disagree. The two heights the summary
//! panel paints the same rows at — the top-level row and the collection band —
//! are the list level's ([`super::super::geometry`]), because they are no
//! longer the tree's alone.

use crate::window::components::list::host::ROW_PADDING_PX;

/// A tree branch's height, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2): the swatch and the title on one
/// line.
pub(in crate::window::components::list) const TREE_BRANCH_ROW_HEIGHT: f32 = 30.0;

/// A tree leaf's height, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2): the leaf's one line, which the
/// strip holds its well gaps around.
pub(in crate::window::components::list) const TREE_LEAF_ROW_HEIGHT: f32 = 30.0;

/// The gap between two groups of rows, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2).
pub(in crate::window::components::list) const TREE_SPACER_HEIGHT: f32 = 12.0;

/// A tree row's own left inset, in logical pixels (change
/// `tree-list-visual-hierarchy` design D1, D2): the one inset a band's label, a
/// depth-0 root, and the well under either of them start at. It is the base's
/// row padding, so a flat row and a tree row start on one line.
pub(in crate::window::components::list) const TREE_INSET_PX: f32 = ROW_PADDING_PX;

/// The left inset of a tree row under a band, in logical pixels (change
/// `tree-list-visual-hierarchy` design D1, D2): the band's own inset plus one
/// indent, so a root and the well under it start one step in from the band.
pub(in crate::window::components::list) const TREE_BANDED_INSET_PX: f32 = 30.0;

/// The left inset of an episode row in the tray under a band, in logical
/// pixels: the play mark at 40 px, the 18 px mark, the 12 px gap, and the title
/// at 70 px. The tray is a root row with a play state under a band.
pub(in crate::window::components::list) const TREE_TRAY_INSET_PX: f32 = 40.0;

/// The well's own padding under its last row, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2, D7): the 4 px of well fill under the
/// row's line, which the strip keeps the next 4 px of.
pub(in crate::window::components::list) const WELL_FLOOR_PAD_PX: f32 = 4.0;

/// The Branch swatch's side, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2, D7): the mockup's 14 px square, which
/// fits inside the row's 30 px line.
pub(in crate::window::components::list) const SWATCH_PX: f32 = 14.0;
