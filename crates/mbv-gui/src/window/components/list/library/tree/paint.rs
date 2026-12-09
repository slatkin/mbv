//! TREE's painted rows (design D3, D4, D6, D11): the frame's rows under the
//! open nodes, the filter, and the rename draft, and the tree facts the walk
//! assigns — each branch's painted sibling position and each leaf's place in
//! its painted run.
//!
//! The walk is one pass: it keeps the pending heading and spacer, the chain of
//! painted open facts, the painted branch count under the current root, and
//! the leaf run in progress, so no pass re-reads the frame.

use std::collections::HashMap;

use crate::bridge::frame::list::{GuiListFrame, GuiListRowFrame, GuiRowKey, GuiRowRole};
use crate::window::components::list::ListRow;
use crate::window::components::list::row::WellEdge;
use crate::window::list_states::ListState;

use super::super::rows::filter_match;
use super::{TreeExtra, narrowing};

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
/// `Collection` restart the painted branch count and end the leaf run, so the
/// artist roots an open collection holds stay the roots of their own group
/// (`tree-accordion-library-roots` design D5); a `Branch` takes the next sibling
/// position and ends the run, and a `Leaf` at depth 1 or more joins the run — a
/// leaf at another depth starts a new one. A flat list's leaf at depth 0 carries
/// no facts.
fn item_extra(
    row: &GuiListRowFrame,
    rows: &mut [ListRow<GuiRowKey, TreeExtra>],
    run: &mut Vec<usize>,
    run_depth: &mut usize,
    sibling: &mut usize,
) -> TreeExtra {
    match row.role {
        GuiRowRole::Root | GuiRowRole::Collection => {
            close_run(rows, run);
            *sibling = 0;
            TreeExtra::None
        }
        GuiRowRole::Branch => {
            close_run(rows, run);
            let painted_sibling = *sibling;
            *sibling += 1;
            TreeExtra::Item {
                sibling: Some(painted_sibling),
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
/// open; a `Field` row paints under its parent while the draft names it, open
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
    let mut rows: Vec<ListRow<GuiRowKey, TreeExtra>> = Vec::new();
    let mut open_facts: HashMap<GuiRowKey, bool> = HashMap::new();
    let mut chain_open: Vec<bool> = Vec::new();
    let mut pending_heading: Option<GuiListRowFrame> = None;
    let mut pending_spacer: Option<GuiListRowFrame> = None;
    let mut emitted = false;
    // The painted `Branch` rows under the current root, counted from 0: a
    // `Root` row restarts the count (design D4).
    let mut sibling = 0usize;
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
                if (!matches[index] && !subtree_kept[index])
                    || !ancestors_open(&chain_open, row.depth)
                {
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
                if let Some(spacer) = pending_spacer.take() {
                    rows.push(ListRow::from_frame(spacer, TreeExtra::None));
                }
                if let Some(heading) = pending_heading.take() {
                    rows.push(ListRow::from_frame(heading, TreeExtra::None));
                }
                let extra = item_extra(row, &mut rows, &mut run, &mut run_depth, &mut sibling);
                if row.expandable {
                    open_facts.insert(row.key.clone(), open);
                }
                let slot = rows.len();
                rows.push(ListRow::from_frame(row.clone(), extra));
                if row.role == GuiRowRole::Leaf && row.depth >= 1 {
                    run.push(slot);
                }
                chain_open.truncate(row.depth);
                chain_open.push(open);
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

/// Whether every ancestor of a row at `depth` painted open: the walk's chain
/// holds the painted open fact of the current ancestor at each depth.
fn ancestors_open(chain_open: &[bool], depth: usize) -> bool {
    depth == 0 || (chain_open.len() >= depth && chain_open[..depth].iter().all(|&open| open))
}
