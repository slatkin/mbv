//! TREE's painted rows (design D3, D4, D6, D11): the frame's rows under the
//! open nodes, the filter, and the rename draft, and the tree facts the walk
//! assigns — each branch's swatch position, counted from the frame, and each
//! leaf's place in its painted run.
//!
//! The walk is one pass: it keeps the pending heading and spacer, the chain of
//! painted open facts, and the leaf run in progress, so no pass re-reads the
//! frame. A branch row's swatch position is no paint fact at all: the frame's
//! own branch rows under its root count it (change
//! `artist-page-album-sections`), so a filter narrows which branches paint
//! without moving a swatch.
//!
//! The chain also carries the motion the last open or close recorded (change
//! `tree-accordion-animated-toggles`): every row under a node the write grew
//! paints `Enter`, and every row under a node it closed paints `Leave` — such a
//! node's rows still paint while they shrink, where the plain rule would drop
//! them at once.

use std::collections::HashMap;

use crate::bridge::frame::list::{GuiListFrame, GuiListRowFrame, GuiRowKey, GuiRowRole};
use crate::window::components::list::row::WellEdge;
use crate::window::components::list::{ListRow, RowMotion};
use crate::window::list_states::ListState;

use super::super::rows::filter_match;
use super::rows::sibling_positions;
use super::{TreeExtra, narrowing};

/// What one painted row hands the rows below it (change
/// `tree-accordion-animated-toggles`): the chain the walk keeps holds one of
/// these per painted depth, so a row's paint and its motion are two reads.
/// A row below a node that just closed still paints while it shrinks, and every
/// row under a node the write grew or shrank carries that node's mark.
#[derive(Debug, Clone, Copy, Default)]
struct Handed {
    /// The row painted open.
    open: bool,
    /// The row is a key the write closed: the rows under it paint while they
    /// shrink, so a node the accordion closed still animates out.
    shrinking: bool,
    /// The mark the rows under this one carry: the node's own mark, or the mark
    /// this row inherited from above it.
    hands: RowMotion,
}

/// The tree's painted rows and their open facts (design D6, D11): the frame's
/// rows under the open nodes, the filter, and the rename draft.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct TreePaint {
    /// The rows the tree paints, in paint order.
    pub rows: Vec<ListRow<GuiRowKey, TreeExtra>>,
    /// The painted open fact of each row that opens, keyed by its key.
    pub open: HashMap<GuiRowKey, bool>,
}

/// The subtree scan (design D6): for each row, whether a descendant's title
/// matches the filter, so a match is never orphaned. The reverse walk folds
/// each row's kept fact into its depth's slot, so a shallower row reads its
/// whole subtree.
pub(super) fn subtree_kept(frame: &GuiListFrame, matches: &[bool]) -> Vec<bool> {
    let mut kept_below: Vec<bool> = Vec::new();
    let mut kept = vec![false; frame.rows.len()];
    for (index, row) in frame.rows.iter().enumerate().rev() {
        let depth = row.depth;
        kept[index] = kept_below
            .get(depth + 1..)
            .is_some_and(|below| below.iter().any(|&below| below));
        let row_kept = matches[index] || kept[index];
        if kept_below.len() < depth + 1 {
            kept_below.resize(depth + 1, false);
        }
        kept_below[depth] = kept_below.get(depth).is_some_and(|&held| held) || row_kept;
        kept_below.truncate(depth + 1);
    }
    kept
}

/// The painted open fact of one item row (the machine's answer): under a
/// narrowing filter a node with a kept descendant paints open unless the user
/// closed it; outside a filter the window's open set decides.
fn row_open(state: &ListState, narrowing: bool, kept: bool, key: &GuiRowKey) -> bool {
    if narrowing {
        kept && !state.filter_closed.contains(key)
    } else {
        state.open.contains(key)
    }
}

/// The well edges of one painted leaf run (design D3): the run's leaves take
/// [`WellEdge::of`] at their place, so a run of one is `Only`, its ends carry
/// the well's gaps, and a middle leaf carries none. The slots are the run's
/// painted row positions.
fn close_run(rows: &mut [ListRow<GuiRowKey, TreeExtra>], run: &mut Vec<usize>) {
    let len = run.len();
    for (index, &slot) in run.iter().enumerate() {
        let well = WellEdge::of(index, len);
        let row = &mut rows[slot];
        // The well's gaps are part of the row's painted height (design D1,
        // D3): the viewport reads the fact, and the leaf's strip keeps the
        // gaps inside the row it paints.
        row.extra_height = well.top_gap() + well.bottom_gap();
        row.extra = TreeExtra::Item {
            sibling: None,
            well: Some(well),
        };
    }
    run.clear();
}

/// The tree facts of one painted item row (design D3, D4): a `Root` and a
/// `Collection` end the leaf run, so the artist roots an open collection holds
/// stay the roots of their own group (`tree-accordion-library-roots` design D5);
/// a `Branch` takes the swatch position `position` names and ends the run, and a
/// `Leaf` at depth 1 or more joins the run — a leaf at another depth starts a
/// new one. A flat list's leaf at depth 0 carries no facts.
fn item_extra(
    row: &GuiListRowFrame,
    position: Option<usize>,
    rows: &mut [ListRow<GuiRowKey, TreeExtra>],
    run: &mut Vec<usize>,
    run_depth: &mut usize,
) -> TreeExtra {
    match row.role {
        GuiRowRole::Root | GuiRowRole::Collection => {
            close_run(rows, run);
            TreeExtra::None
        }
        GuiRowRole::Branch => {
            close_run(rows, run);
            TreeExtra::Item {
                sibling: position,
                well: None,
            }
        }
        GuiRowRole::Leaf if row.depth == 0 => {
            close_run(rows, run);
            TreeExtra::None
        }
        GuiRowRole::Leaf => {
            if !run.is_empty() && *run_depth != row.depth {
                close_run(rows, run);
            }
            *run_depth = row.depth;
            TreeExtra::Item {
                sibling: None,
                well: Some(WellEdge::Only),
            }
        }
        GuiRowRole::Heading | GuiRowRole::Spacer | GuiRowRole::Field => TreeExtra::None,
    }
}

/// The walk that picks the tree's painted rows: a row paints when its title
/// matches the filter or a descendant's does, and when every ancestor painted
/// open — or when the ancestor that closed it is a node this render shrinks
/// out; a `Field` row paints under its parent while the draft names it, open
/// parent or not.
pub(super) fn painted(frame: &GuiListFrame, state: &ListState) -> TreePaint {
    let filter_narrowing = narrowing(&state.filter);
    // A field row carries no searchable text: its title is the input's
    // accessible name, so the filter keeps it whatever the user typed.
    let matches: Vec<bool> = frame
        .rows
        .iter()
        .map(|row| row.role == GuiRowRole::Field || filter_match(&row.cells.title, &state.filter))
        .collect();
    let subtree_kept = subtree_kept(frame, &matches);
    // The rows this render moves: the children of a node the write grew, and the
    // children of a node it closed (change
    // `tree-accordion-animated-toggles`).
    let motion = state.motion.as_ref();
    let grow: &[GuiRowKey] = motion.map_or(&[], |held| &held.grow);
    let shrink: &[GuiRowKey] = motion.map_or(&[], |held| &held.shrink);
    // The swatch position of every frame row, counted from the frame before the
    // filter drops any: the walk reads a position by the row's own index, so a
    // filtered branch keeps the swatch it had unfiltered (design D4).
    let siblings = sibling_positions(frame);
    let mut rows: Vec<ListRow<GuiRowKey, TreeExtra>> = Vec::new();
    let mut open_facts: HashMap<GuiRowKey, bool> = HashMap::new();
    let mut chain: Vec<Handed> = Vec::new();
    let mut pending_heading: Option<GuiListRowFrame> = None;
    let mut pending_spacer: Option<GuiListRowFrame> = None;
    let mut emitted = false;
    // The painted row positions of the leaf run in progress, and the depth the
    // run's leaves sit at: a row that is not a leaf, or a leaf at another
    // depth, ends the run (design D3).
    let mut run: Vec<usize> = Vec::new();
    let mut run_depth = 0usize;
    for (index, row) in frame.rows.iter().enumerate() {
        match row.role {
            GuiRowRole::Heading => pending_heading = Some(row.clone()),
            GuiRowRole::Spacer => {
                if emitted {
                    pending_spacer = Some(row.clone());
                }
            }
            // The draft's row paints under its parent while the draft names
            // it, open parent or not — the rename of a closed playlist paints
            // the same way (design D6). Its open fact is the parent's, so its
            // guide follows the parent's.
            GuiRowRole::Field => {
                let named = state
                    .rename
                    .as_ref()
                    .is_some_and(|draft| draft.key == row.key);
                let parent_open = rows
                    .last()
                    .filter(|last| last.depth + 1 == row.depth)
                    .and_then(|last| open_facts.get(&last.key).copied());
                if named && let Some(parent_open) = parent_open {
                    open_facts.insert(row.key.clone(), parent_open);
                    close_run(&mut rows, &mut run);
                    rows.push(ListRow::from_frame(row.clone(), TreeExtra::None));
                }
            }
            GuiRowRole::Root | GuiRowRole::Branch | GuiRowRole::Leaf | GuiRowRole::Collection => {
                let inherited = inherited_motion(&chain, row.depth);
                if (!matches[index] && !subtree_kept[index]) || !descends(&chain, row.depth) {
                    continue;
                }
                // A collection row drops a pending letter heading before it
                // paints (`tree-accordion-library-roots` design D5): the last
                // letter of a closed collection heads nothing the reader can
                // see, so it does not paint above the next collection row.
                if row.role == GuiRowRole::Collection {
                    pending_heading = None;
                }
                let open = row_open(state, filter_narrowing, subtree_kept[index], &row.key);
                if pending_spacer.is_some() || pending_heading.is_some() {
                    close_run(&mut rows, &mut run);
                }
                // A heading or spacer moves with the row it comes before.
                for above in [pending_spacer.take(), pending_heading.take()]
                    .into_iter()
                    .flatten()
                {
                    let mut above = ListRow::from_frame(above, TreeExtra::None);
                    above.motion = inherited;
                    rows.push(above);
                }
                let extra = item_extra(row, siblings[index], &mut rows, &mut run, &mut run_depth);
                // A row that is shrinking out is no fact of the list's: the
                // window's keys, the accordion, the rail, the drag, and the
                // pinned band name the rows the animation ends with.
                if row.expandable && inherited != RowMotion::Leave {
                    open_facts.insert(row.key.clone(), open);
                }
                let slot = rows.len();
                let mut painted = ListRow::from_frame(row.clone(), extra);
                painted.motion = inherited;
                rows.push(painted);
                if row.role == GuiRowRole::Leaf && row.depth >= 1 {
                    run.push(slot);
                }
                chain.truncate(row.depth + 1);
                if chain.len() == row.depth {
                    chain.push(Handed::default());
                }
                chain[row.depth] = Handed {
                    open,
                    shrinking: shrink.contains(&row.key),
                    hands: if grow.contains(&row.key) {
                        RowMotion::Enter
                    } else if shrink.contains(&row.key) {
                        RowMotion::Leave
                    } else {
                        inherited
                    },
                };
                emitted = true;
            }
        }
    }
    close_run(&mut rows, &mut run);
    TreePaint {
        rows,
        open: open_facts,
    }
}

/// The motion the row at `depth` inherits: the mark the painted row above it
/// hands down, and `None` at the top level.
fn inherited_motion(chain: &[Handed], depth: usize) -> RowMotion {
    depth
        .checked_sub(1)
        .and_then(|above| chain.get(above))
        .map_or(RowMotion::None, |above| above.hands)
}

/// Whether a row at `depth` paints: every ancestor above it is open, or the
/// ancestor that closed it is a node the write closed, whose rows paint while
/// they shrink out (change `tree-accordion-animated-toggles`). A row under any
/// other closed node paints nothing, so a node that was already shut never
/// reappears inside a shrinking subtree.
fn descends(chain: &[Handed], depth: usize) -> bool {
    (0..depth).all(|above| {
        chain
            .get(above)
            .is_some_and(|held| held.open || held.shrinking)
    })
}
