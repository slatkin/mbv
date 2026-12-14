//! TREE's row geometry (design D4; change `tree-list-visual-hierarchy` design
//! D2): the one source of the tree's row heights and its Branch swatch side.
//!
//! The level's heights and its painters both read these, so a leaf button and
//! the row the viewport lays it in cannot disagree.

use crate::window::components::list::host::ROW_PADDING_PX;

/// A tree's top-level row height, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2): the row's 32 px thumbnail inside
/// the padding either side of it.
pub(in crate::window::components::list) const TREE_ROOT_ROW_HEIGHT: f32 = 44.0;

/// A collection band's height, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2): the band box, under the 2 px gap
/// its painter fills above it.
pub(in crate::window::components::list) const TREE_BAND_ROW_HEIGHT: f32 = 32.0;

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

/// The gap between a tree row's parts, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2, D4, D7): the swatch's or index's side
/// of the title, and the title's side of the facts, the duration, or the count.
pub(in crate::window::components::list) const TREE_GAP_PX: f32 = 10.0;

/// The well's own padding under its last row, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2, D7): the 4 px of well fill under the
/// row's line, which the strip keeps the next 4 px of.
pub(in crate::window::components::list) const WELL_FLOOR_PAD_PX: f32 = 4.0;

/// The Branch swatch's side, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2, D7): the mockup's 14 px square, which
/// fits inside the row's 30 px line.
pub(in crate::window::components::list) const SWATCH_PX: f32 = 14.0;
