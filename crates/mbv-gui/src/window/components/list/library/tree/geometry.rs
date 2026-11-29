//! TREE's row geometry (design D4): the one source of the tree's row heights
//! and its Branch swatch side.
//!
//! The level's heights and its painters both read these, so a leaf button and
//! the row the viewport lays it in cannot disagree.

/// A tree parent's height, in logical pixels: the Branch swatch's 28 px square
/// sits centred in it with room for the title over its facts line.
pub(in crate::window::components::list) const TREE_BRANCH_ROW_HEIGHT: f32 = 42.0;

/// A tree leaf's height, in logical pixels: the leaf button's own height, which
/// the strip holds its well gaps around.
pub(in crate::window::components::list) const TREE_LEAF_ROW_HEIGHT: f32 = 28.0;

/// The Branch swatch's side, in logical pixels (design D4): the brief's 28 px
/// square, centred in the row.
pub(in crate::window::components::list) const SWATCH_PX: f32 = 28.0;
