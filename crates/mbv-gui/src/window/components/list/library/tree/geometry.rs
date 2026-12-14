//! TREE's row geometry (design D4; change `tree-list-visual-hierarchy` design
//! D2): the one source of the tree's row heights and its Branch swatch side.
//!
//! The level's heights and its painters both read these, so a leaf button and
//! the row the viewport lays it in cannot disagree.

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

/// The Branch swatch's side, in logical pixels (design D4): the brief's 28 px
/// square, centred in the row.
pub(in crate::window::components::list) const SWATCH_PX: f32 = 28.0;
