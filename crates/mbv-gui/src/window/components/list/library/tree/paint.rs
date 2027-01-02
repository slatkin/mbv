//! TREE's painted rows (design D3, D4, D6, D11): the frame's rows under the
//! open nodes, the filter, and the rename draft, and the tree facts the walk
//! assigns — each branch's swatch position, counted from the frame, and each
//! well row's place in its painted run, the inset it sits at, and whether it
//! indents under a branch (change `tree-list-visual-hierarchy` design D5).
//!
//! The walk is one pass: it keeps the pending heading and spacer, the chain of
//! painted open facts, and the well run in progress, so no pass re-reads the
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
use crate::window::components::list::row::{FactColumnCell, WellEdge};
use crate::window::components::list::{ListRow, RowMotion};
use crate::window::list_states::ListState;

use super::super::fact_columns::row_column;
use super::super::rows::filter_match;
use super::rows::sibling_positions;
use super::{TreeExtra, WellInset, narrowing};

/// What one painted row hands the rows below it (change
/// `tree-accordion-animated-toggles`): the chain the walk keeps holds one of
/// these per painted depth, so a row's paint and its motion are two reads.
/// A row below a node that just closed still paints while it shrinks, and every
/// row under a node the write grew or shrank carries that node's mark.
#[derive(Debug, Clone, Copy, Default)]
struct Handed {
    /// The row painted open.
    open: bool,
    /// The role the row painted as: a leaf below it reads whether it is a branch.
    role: Option<GuiRowRole>,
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

/// The well edges of one painted well run (design D3, D5): the run's rows take
/// [`WellEdge::of`] at their place, so a run of one is `Only`, its ends carry
/// the well's gaps, and a middle row carries none. The slots are the run's
/// painted row positions; the rest of each row's facts stay the walk's.
fn close_run(rows: &mut [ListRow<GuiRowKey, TreeExtra>], run: &mut Vec<usize>) {
    let len = run.len();
    for (index, &slot) in run.iter().enumerate() {
        let well = WellEdge::of(index, len);
        let row = &mut rows[slot];
        // The well's gaps are part of the row's painted height (design D1,
        // D3): the viewport reads the fact, and the row's strip keeps the
        // gaps inside the row it paints.
        row.extra_height = well.top_gap() + well.bottom_gap();
        if let TreeExtra::Item { well: held, .. } = &mut row.extra {
            *held = Some(well);
        }
    }
    run.clear();
}

/// Whether a painted row joins a well run (design D1, D5): every `Branch` row
/// and every `Leaf` at depth 1 or more. A `Root`, a `Collection`, a `Heading`, a
/// `Spacer`, a `Field`, and a flat list's `Leaf` at depth 0 end the run, so one
/// well holds the seasons and the episodes of an open season.
fn well_row(row: &GuiListRowFrame) -> bool {
    match row.role {
        GuiRowRole::Branch => true,
        GuiRowRole::Leaf => row.depth >= 1,
        GuiRowRole::Root
        | GuiRowRole::Collection
        | GuiRowRole::Heading
        | GuiRowRole::Spacer
        | GuiRowRole::Field => false,
    }
}

/// Whether the nearest painted row above a leaf at `depth` is a `Branch` (design
/// D5): a leaf under a branch indents once more, and a leaf directly under a
/// root does not. The chain holds each painted item row's role at its depth; a
/// resource row's parent is always a `Root` or a `Branch`, never a heading, a
/// spacer, or a field row.
fn under_branch(chain: &[Handed], depth: usize) -> bool {
    depth
        .checked_sub(1)
        .and_then(|above| chain.get(above))
        .is_some_and(|above| above.role == Some(GuiRowRole::Branch))
}

/// The tree facts of one painted item row (design D1, D3, D4, D5): a `Root`
/// carries its own inset, a `Branch` takes the swatch position `position` names
/// and joins the well run, a `Leaf` at depth 1 or more joins it too and takes its
/// `under_branch` fact, and a `Collection` or a flat list's `Leaf` at depth 0
/// carries no fact. The walk closes the run on every row this gives no well
/// (`well_row`), so the artist roots an open collection holds stay the roots of
/// their own group (`tree-accordion-library-roots` design D5).
/// Leading icon for a row in a Filesystem Folders view (`*:folders` list id).
fn filesystem_folders_row_icon(list_id: &str, key: &str) -> Option<super::TreeRowIcon> {
    use crate::gui_core::{FOLDER_PREFIX, FOLDERS_LIST_SUFFIX, TRACK_PREFIX};
    if !list_id.ends_with(FOLDERS_LIST_SUFFIX) {
        return None;
    }
    if key.starts_with(FOLDER_PREFIX) {
        Some(super::TreeRowIcon::Folder)
    } else if key.starts_with(TRACK_PREFIX) {
        Some(super::TreeRowIcon::Music)
    } else {
        Some(super::TreeRowIcon::Unknown)
    }
}

fn item_extra(
    row: &GuiListRowFrame,
    position: Option<usize>,
    inset: WellInset,
    under_branch: bool,
    icon: Option<super::TreeRowIcon>,
) -> TreeExtra {
    match row.role {
        GuiRowRole::Root => TreeExtra::Item {
            sibling: position,
            well: None,
            inset,
            under_branch: false,
            icon,
        },
        GuiRowRole::Branch => TreeExtra::Item {
            sibling: position,
            well: Some(WellEdge::Only),
            inset,
            under_branch: false,
            icon,
        },
        GuiRowRole::Leaf if row.depth >= 1 => TreeExtra::Item {
            sibling: position,
            well: Some(WellEdge::Only),
            inset,
            under_branch,
            icon,
        },
        GuiRowRole::Leaf if icon.is_some() => TreeExtra::Item {
            sibling: None,
            well: None,
            inset,
            under_branch: false,
            icon,
        },
        GuiRowRole::Collection
        | GuiRowRole::Leaf
        | GuiRowRole::Heading
        | GuiRowRole::Spacer
        | GuiRowRole::Field => TreeExtra::None,
    }
}

/// The walk that picks the tree's painted rows: a row paints when its title
/// matches the filter or a descendant's does, and when every ancestor painted
/// open — or when the ancestor that closed it is a node this render shrinks
/// out; a `Field` row paints under its parent while the draft names it, open
/// parent or not.
pub(super) fn painted(frame: &GuiListFrame, state: &ListState, shown_columns: usize) -> TreePaint {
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
    // The inset of the last painted root (design D1): every well row under it
    // paints from it, so the well starts where the level-1 content starts.
    let mut inset = WellInset::default();
    let mut pending_heading: Option<GuiListRowFrame> = None;
    let mut pending_spacer: Option<GuiListRowFrame> = None;
    let mut emitted = false;
    // The painted row positions of the well run in progress: a row that is not a
    // well row ends the run, and a depth change does not (design D5).
    let mut run: Vec<usize> = Vec::new();
    for (index, row) in frame.rows.iter().enumerate() {
        match row.role {
            GuiRowRole::Heading => pending_heading = Some(row.clone()),
            GuiRowRole::Spacer => {
                if emitted {
                    pending_spacer = Some(row.clone());
                }
            }
            GuiRowRole::Field => paint_field_row(row, state, &mut rows, &mut open_facts, &mut run),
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
                // A root sets the inset its well rows paint from (design D1),
                // and takes it on its own row: a depth-0 root keeps the list's
                // inset, and a root under a band indents from the band's text.
                if row.role == GuiRowRole::Root {
                    inset = WellInset::of(row.depth);
                }
                let joins_well = well_row(row);
                if !joins_well {
                    close_run(&mut rows, &mut run);
                }
                let leaf_under_branch =
                    row.role == GuiRowRole::Leaf && under_branch(&chain, row.depth);
                let icon = filesystem_folders_row_icon(frame.id.as_str(), row.key.as_str());
                let extra = item_extra(row, siblings[index], inset, leaf_under_branch, icon);
                // A row that is shrinking out is no fact of the list's: the
                // window's keys, the accordion, the rail, the drag, and the
                // pinned band name the rows the animation ends with.
                if row.expandable && inherited != RowMotion::Leave {
                    open_facts.insert(row.key.clone(), open);
                }
                let slot = rows.len();
                let mut painted = ListRow::from_frame(row.clone(), extra);
                painted.motion = inherited;
                if row.role == GuiRowRole::Root {
                    painted.fact_columns = root_fact_columns(frame, row, shown_columns);
                }
                rows.push(painted);
                if joins_well {
                    run.push(slot);
                }
                hand_down(&mut chain, row, open, inherited, grow, shrink);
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

/// The Fact columns a tree `Root` row paints (change
/// `movies-grouped-tree-view` design D5): the first `shown` of the header's
/// columns, each with the row's own value at that column's index, so an empty
/// value keeps its cell and the columns align down the rows.
fn root_fact_columns(
    frame: &GuiListFrame,
    row: &GuiListRowFrame,
    shown: usize,
) -> Vec<FactColumnCell> {
    frame
        .header
        .columns
        .iter()
        .take(shown)
        .enumerate()
        .map(|(index, kind)| FactColumnCell {
            column: row_column(*kind),
            value: row.columns.get(index).cloned().flatten(),
        })
        .collect()
}

/// Paint the rename draft's `Field` row (design D6): it paints under its parent
/// while the draft names it, open parent or not — the rename of a closed
/// playlist paints the same way — and its open fact is the parent's, so its
/// guide follows the parent's.
fn paint_field_row(
    row: &GuiListRowFrame,
    state: &ListState,
    rows: &mut Vec<ListRow<GuiRowKey, TreeExtra>>,
    open_facts: &mut HashMap<GuiRowKey, bool>,
    run: &mut Vec<usize>,
) {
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
        close_run(rows, run);
        rows.push(ListRow::from_frame(row.clone(), TreeExtra::None));
    }
}

/// Record the painted row the walk hands down (design D5): its open fact, the
/// motion it gives its children, and its role, which a leaf below it reads for
/// its `under_branch` fact. The chain holds one entry per painted depth, so a
/// shallower row drops what sat below it.
fn hand_down(
    chain: &mut Vec<Handed>,
    row: &GuiListRowFrame,
    open: bool,
    inherited: RowMotion,
    grow: &[GuiRowKey],
    shrink: &[GuiRowKey],
) {
    chain.truncate(row.depth + 1);
    if chain.len() == row.depth {
        chain.push(Handed::default());
    }
    chain[row.depth] = Handed {
        open,
        role: Some(row.role),
        shrinking: shrink.contains(&row.key),
        hands: if grow.contains(&row.key) {
            RowMotion::Enter
        } else if shrink.contains(&row.key) {
            RowMotion::Leave
        } else {
            inherited
        },
    };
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
