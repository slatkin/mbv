//! The list level's shared row spacing (design D3 of
//! `gui-component-architecture`; change `tree-list-visual-hierarchy` design D2,
//! `library-summary-panel` design D3): the heights and the gap a Library list
//! and the summary panel that paints the same rows both read.
//!
//! The tree states these at its root as its own row roles, and the summary
//! panel paints its header and its rows at the same heights, so the panel reads
//! them here rather than reaching into the tree's own geometry. A level's other
//! heights are its own: the tree's branch, leaf, spacer, inset, and swatch stay
//! in [`library::tree::geometry`](super::library::tree::geometry), and a flat
//! list's rows are [`library::heights`](super::library::heights).

/// A tree's top-level row height, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2): the row's 40 px thumbnail inside the
/// 2 px either side of it, so the row is the box and the least padding that
/// holds it. The summary panel's List mode rows paint at it too, so a card and
/// its list row read as one row.
pub(super) const TREE_ROOT_ROW_HEIGHT: f32 = 44.0;

/// A podcast episode row's height under a show, in logical pixels: the 34 px
/// line of a row with no art, which the mark, the title, and the date share. A
/// tree whose first root row carries a play state and no art paints every root
/// row at this height.
pub(super) const TREE_EPISODE_ROW_HEIGHT: f32 = 34.0;

/// A collection band's height, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2): the band box, under the 2 px gap
/// its painter fills above it. The summary panel's header band paints at it, so
/// the panel's tab bar reads as the band it sits under.
pub(super) const TREE_BAND_ROW_HEIGHT: f32 = 32.0;

/// The gap between a row's parts, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2, D4, D7): the swatch's or index's side
/// of the title, and the title's side of the facts, the duration, or the count.
/// The summary panel's strip keeps the same gap between its cards, so the panel
/// and the rows under it keep one rhythm.
pub(super) const TREE_GAP_PX: f32 = 10.0;
