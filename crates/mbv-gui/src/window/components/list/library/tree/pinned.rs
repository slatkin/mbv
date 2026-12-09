//! TREE's pinned rows (`tree-accordion-library-roots` design D3): the rows of
//! the open nodes a scrolled tree keeps at the top of its viewport.
//!
//! The chain is data the tree already holds — the cached painted rows, their
//! layout, and the painted open facts — so the walk runs on each scroll tick
//! with no DOM measurement and no rebuild. [`pinned_chain`] is pure; the band
//! that paints what it names reads it.

use std::collections::HashMap;

use crate::bridge::frame::list::GuiRowKey;
use crate::window::components::list::ListRow;
use crate::window::components::list::viewport::RowLayout;

use super::TreeExtra;

/// The painted rows the band keeps at the top for the scroll offset `top`, as
/// their indexes in `rows`, outermost first (design D3).
///
/// The band starts at the first painted row whose bottom edge is below `top`:
/// that row is the one the viewport's top edge covers, so its open ancestors are
/// the nodes the user has scrolled past. Each ancestor is the nearest earlier
/// painted row at its depth, and only an expandable row the tree painted open
/// counts. The walk keeps an ancestor only while its own top is above the band
/// the rows it already pinned fill — a band that grows by one row height per
/// pinned row — and runs from the outermost ancestor down, so one pass settles
/// it. A node whose last row the viewport has scrolled past is nobody's
/// ancestor, so its row drops.
///
/// Every pinned row is an ancestor of the row in view, so the walk steps back no
/// more than that row's depth, after one binary search for it.
pub(super) fn pinned_chain(
    rows: &[ListRow<GuiRowKey, TreeExtra>],
    open: &HashMap<GuiRowKey, bool>,
    layout: &RowLayout,
    top: f32,
) -> Vec<usize> {
    let Some(in_view) = first_row_below(layout, top) else {
        return Vec::new();
    };
    let mut innermost_first = ancestors_of(rows, open, in_view);
    innermost_first.reverse();
    let mut band = 0.0;
    let mut chain = Vec::with_capacity(innermost_first.len());
    for index in innermost_first {
        let Some((row_top, height)) = layout.span(index) else {
            break;
        };
        // The band has already covered this row, or the pointer cannot see it:
        // every deeper ancestor sits lower, so none of them pins either.
        if row_top >= top + band {
            break;
        }
        chain.push(index);
        band += height;
    }
    chain
}

/// The painted open ancestors of the row at `index`, innermost first: one row at
/// each depth below the row's own, from the nearest earlier painted row at that
/// depth, and only while that row is expandable and open.
fn ancestors_of(
    rows: &[ListRow<GuiRowKey, TreeExtra>],
    open: &HashMap<GuiRowKey, bool>,
    index: usize,
) -> Vec<usize> {
    let mut ancestors = Vec::new();
    let mut want = rows.get(index).map_or(0, |row| row.depth);
    let mut cursor = index;
    while want > 0 && cursor > 0 {
        want -= 1;
        while cursor > 0 {
            cursor -= 1;
            let row = &rows[cursor];
            if row.depth == want {
                if row.expandable && open.get(&row.key).copied() == Some(true) {
                    ancestors.push(cursor);
                }
                break;
            }
            // No row of this depth paints above the cursor, so no row deeper
            // into the row in view has an ancestor either.
            if row.depth < want {
                return ancestors;
            }
        }
    }
    ancestors
}

/// The first painted row whose bottom edge is below `bound`, `None` once every
/// row ends above it. The bottom edges are non-decreasing in paint order — a
/// Thumbnails tile row's tiles share one display row — so one partition point
/// finds the row the top edge covers.
fn first_row_below(layout: &RowLayout, bound: f32) -> Option<usize> {
    let mut low = 0;
    let mut high = layout.len();
    while low < high {
        let middle = low + (high - low) / 2;
        if layout
            .span(middle)
            .is_some_and(|(top, height)| top + height > bound)
        {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    (low < layout.len()).then_some(low)
}
