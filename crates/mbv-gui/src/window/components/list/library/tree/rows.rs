//! TREE's cached rows (design D1, D4, D11): the painted rows with their layout,
//! the painted row keys, the tree's painted open facts, the expandable rows'
//! parents, and the intent sink every row and header control sends through —
//! built once per revision of the facts the paint reads.
//!
//! The view reads the window's list state, so every native scroll tick
//! re-renders it, and building the rows there would clone every visible frame
//! row once per tick of a tree that can hold thousands. The rows are a function
//! of the frame, the `/` filter, the open nodes, the filter's closed set, and the
//! rename draft, so [`use_tree_rows`] keeps the artifact in the view's own scope
//! until one of those differs. `hover`, the pick, and a header dropdown change a
//! row's fill, never its rows, so they are deliberately not dependencies.
//!
//! The build also counts the frame's branch rows once (`sibling_positions`), so
//! each painted branch carries the swatch position the frame gives it: a filter
//! narrows which branches paint, never what a swatch reads.

use std::collections::HashMap;
use std::sync::Arc;

use dioxus_native::prelude::*;
use num_traits::ToPrimitive as _;

use crate::bridge::frame::list::{GuiListFrame, GuiListRowFrame, GuiRowKey, GuiRowRole};
use crate::window::channel::CoreLink;
use crate::window::components::list::viewport::{ListRows, RowHeights, RowLayout};
use crate::window::components::list::{ListRow, ListSink, RowMotion};
use crate::window::list_states::{ListState, ListStates, RenameDraft, TreeMotion};
use crate::window::sections::SectionRef;

use super::{TreeExtra, intent_sink, painted, rename_cells};

/// The parent index of one frame (design D1): every expandable row key, and the
/// key of the nearest earlier frame row with a smaller depth — `None` for a
/// depth-0 row. The accordion write reads it to name an opened key's siblings,
/// and it is the gate every toggle passes, because a key it does not hold opens
/// and closes nothing.
pub(super) type Parents = Arc<HashMap<GuiRowKey, Option<GuiRowKey>>>;

/// The collection rows one frame carries, in the frame's order (change
/// `tree-accordion-library-roots` design D10): the only rows whose open state
/// the tree reports, so the open-collection report names the first of them the
/// window's open set holds. A frame with no collection rows carries none.
pub(in crate::window::components::list::library) type Collections = Arc<[GuiRowKey]>;

/// One tree revision's painted artifact (design D4): the rows and their layout,
/// the painted open facts, the parents of the expandable rows, and the sink.
#[derive(Clone)]
pub(super) struct TreeRows {
    /// The rows the tree paints, with the layout over them.
    pub cached: ListRows<GuiRowKey, TreeExtra>,
    /// The layout the window's painted facts carry: the same geometry as
    /// `cached.layout`, with a row the tree shrinks out left out, so `keys`
    /// names its spans one to one (change `tree-accordion-animated-toggles`).
    pub layout: RowLayout,
    /// The painted rows' keys, in paint order, shared with the window's painted
    /// facts so the accordion's anchor reads a row's top without a walk and a
    /// render clones no vec (design D2).
    pub keys: Arc<[GuiRowKey]>,
    /// The painted open fact of each row that opens, shared with the source so
    /// a render clones no map.
    pub open: Arc<HashMap<GuiRowKey, bool>>,
    /// The expandable rows' parents, shared with the sink and the window's
    /// painted facts so a render clones no map.
    pub parents: Parents,
    /// The sink every row and header control sends through.
    pub sink: ListSink<GuiRowKey>,
}

/// The facts the tree's paint reads (design D4): everything that changes a
/// painted row, and nothing that changes only its fill. The motion record is a
/// fact of the paint (change `tree-accordion-animated-toggles`): the rows an
/// open or close moves carry their mark, and retiring the record rebuilds them
/// without one.
#[derive(Clone, PartialEq)]
struct Deps {
    section: SectionRef<GuiListFrame>,
    filter: String,
    open: Vec<GuiRowKey>,
    filter_closed: Vec<GuiRowKey>,
    rename: Option<RenameDraft>,
    motion: Option<TreeMotion>,
    /// The viewport height a running motion's trim reads, in whole pixels, or
    /// `None` while no motion runs: a list measured or resized during the
    /// animation rebuilds its rows and retrims them, and a resize at any other
    /// time still rebuilds nothing.
    motion_viewport_px: Option<u32>,
    /// How many of the header's Fact columns the root rows hold at the
    /// measured width: the fit's count, never the raw width, so a tree with no
    /// columns rebuilds on no resize.
    shown_columns: usize,
}

/// The hook's cache: the dependencies the artifact was built from and the
/// artifact itself.
type Cache = CopyValue<Option<(Deps, TreeRows)>>;

/// The tree's artifact for this render: the cached one while `state`'s
/// paint-reading facts and the frame handle are the ones it was built from, and
/// a fresh build otherwise.
///
/// # Panics
///
/// Panics when the cache holds no artifact after the build, which cannot
/// happen: the first call always builds.
pub(super) fn use_tree_rows(
    section: &SectionRef<GuiListFrame>,
    state: &ListState,
    heights: RowHeights,
    link: &CoreLink,
    states: &ListStates,
    shown_columns: usize,
) -> TreeRows {
    // A running motion's trim reads the viewport height, so the rows key on it
    // while one runs: the list can be measured or resized mid-animation, and
    // the rows then retrim. With no motion the height is no fact of the paint,
    // so a resize outside an animation still rebuilds nothing.
    let motion_viewport_px = state
        .motion
        .is_some()
        .then(|| viewport_px(states.scroll(&section.id).viewport_height));
    let deps = Deps {
        section: SectionRef::clone(section),
        filter: state.filter.clone(),
        open: state.open.clone(),
        filter_closed: state.filter_closed.clone(),
        rename: state.rename.clone(),
        motion: state.motion.clone(),
        motion_viewport_px,
        shown_columns,
    };
    let mut cache: Cache = use_hook(|| CopyValue::new(None));
    let dirty = cache.peek().as_ref().is_none_or(|(held, _)| held != &deps);
    if dirty {
        cache.set(Some((
            deps.clone(),
            build(&deps, state, heights, link, states),
        )));
    }
    cache
        .peek()
        .as_ref()
        .map(|(_, tree)| tree.clone())
        .expect("the tree rows hook builds on its first call")
}

/// A viewport height as whole pixels: rounded, never negative, saturating. The
/// trim's cache key reads it, so two sub-pixel measurements of one viewport
/// retrim no more than a whole-pixel change does.
fn viewport_px(height: f32) -> u32 {
    height.round().max(0.0).to_u32().unwrap_or(u32::MAX)
}

/// The parent index one frame builds (design D1): each expandable row's nearest
/// earlier row at a smaller depth, from the frame's rows rather than the painted
/// ones, so the accordion closes a sibling the filter currently hides. The
/// stack holds the open row's ancestors, and a row pops every ancestor at its
/// own depth or deeper first, so one pass over the frame settles it.
pub(super) fn parent_index(frame: &GuiListFrame) -> Parents {
    let mut ancestors: Vec<&GuiListRowFrame> = Vec::new();
    let mut parents: HashMap<GuiRowKey, Option<GuiRowKey>> = HashMap::new();
    for row in frame.rows.iter() {
        while ancestors
            .last()
            .is_some_and(|above| above.depth >= row.depth)
        {
            ancestors.pop();
        }
        if row.expandable {
            parents.insert(
                row.key.clone(),
                ancestors.last().map(|above| above.key.clone()),
            );
        }
        ancestors.push(row);
    }
    Arc::new(parents)
}

/// The swatch position of each frame row (design D4), one entry per frame row:
/// a `Branch` row's place among the frame's `Branch` rows under the same root,
/// from 0, and `None` on every other row. A `Root` and a `Collection` row
/// restart the count — the boundaries the painted count kept. The frame's own
/// rows are counted, not the painted ones, so a filter repaints no swatch; the
/// build makes the list once per revision, so the paint walk reads a row's
/// position by its own index and counts nothing.
pub(super) fn sibling_positions(frame: &GuiListFrame) -> Vec<Option<usize>> {
    let mut positions = Vec::with_capacity(frame.rows.len());
    let mut sibling = 0usize;
    for row in frame.rows.iter() {
        positions.push(match row.role {
            GuiRowRole::Root | GuiRowRole::Collection => {
                sibling = 0;
                None
            }
            GuiRowRole::Branch => {
                let position = sibling;
                sibling += 1;
                Some(position)
            }
            GuiRowRole::Leaf | GuiRowRole::Heading | GuiRowRole::Spacer | GuiRowRole::Field => None,
        });
    }
    positions
}

/// The collection rows `frame` carries, in its own order (change
/// `tree-accordion-library-roots` design D10). The tree never walks the frame
/// for a key press: the build makes the list once per revision, and the key
/// map hands the same list to the tree's own writes.
pub(in crate::window::components::list::library) fn collections(
    frame: &GuiListFrame,
) -> Collections {
    frame
        .rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Collection)
        .map(|row| row.key.clone())
        .collect()
}

/// The expandable ancestors of `target` from shallowest to deepest, plus
/// whether `target` itself is expandable, or `None` when `target` is absent
/// from `frame.rows`.
pub(super) fn row_ancestors(
    frame: &GuiListFrame,
    target: &GuiRowKey,
) -> Option<(Vec<GuiRowKey>, bool)> {
    let mut ancestors: Vec<&GuiListRowFrame> = Vec::new();
    for row in frame.rows.iter() {
        while ancestors
            .last()
            .is_some_and(|above| above.depth >= row.depth)
        {
            ancestors.pop();
        }
        if &row.key == target {
            let expandable = ancestors
                .iter()
                .filter(|above| above.expandable)
                .map(|above| above.key.clone())
                .collect();
            return Some((expandable, row.expandable));
        }
        ancestors.push(row);
    }
    None
}

/// The expandable ancestors of `frame.selected` from shallowest to deepest, or
/// `None` when `frame.selected` is unset or has not landed in `frame.rows` yet.
pub(super) fn selected_ancestors(frame: &GuiListFrame) -> Option<(&GuiRowKey, Vec<GuiRowKey>)> {
    let selected = frame.selected.as_ref()?;
    let (ancestors, _) = row_ancestors(frame, selected)?;
    Some((selected, ancestors))
}

/// One revision's artifact (design D4): the paint walk, the parent index and the
/// two key vecs the sink's acts gate on, the sink, and the rename draft's cells.
/// The build runs the walk once, so the scroll ticks that follow read what it
/// left.
fn build(
    deps: &Deps,
    state: &ListState,
    heights: RowHeights,
    link: &CoreLink,
    states: &ListStates,
) -> TreeRows {
    let frame = &*deps.section;
    let id = frame.id.clone();
    let paint = painted(frame, state, deps.shown_columns);
    let open = Arc::new(paint.open);
    let mut rows = paint.rows;
    // The rows this render shrinks out are no published fact of the list's
    // (change `tree-accordion-animated-toggles`): the window's keys, the
    // accordion, the rail, the drag, and the pinned band name the rows the
    // animation ends with, so a row that is only still painted to animate out
    // reaches none of them. The published layout leaves those rows out with the
    // keys, so a key's index still names its span.
    let leaving = leaving_keys(&rows);
    let keys = painted_keys(&rows);
    // The trim reads the height this render measured: the value
    // `Deps::motion_viewport_px` keys the rows on, read again at full precision,
    // so a list measured mid-animation retrims on the build it causes.
    if let Some(motion) = state.motion.as_ref() {
        trim_leaving(
            &mut rows,
            motion,
            heights,
            states.scroll(&id).viewport_height,
        );
    }
    let layout = if leaving.is_empty() {
        None
    } else {
        Some(RowLayout::still(&rows, heights))
    };
    let parents = without(parent_index(frame), &leaving);
    // The sink's gate (design D1, D4, D7): the expandable keys are a toggle's.
    let intent_send = intent_sink(
        CoreLink::clone(link),
        id.clone(),
        states.clone(),
        Arc::clone(&parents),
        collections(frame),
    );
    let sink = ListSink::new(id.clone(), intent_send, Callback::new(|key: GuiRowKey| key));
    if let Some(draft) = state.rename.clone() {
        rename_cells(&mut rows, &draft, states, &id, &sink);
    }
    let cached = ListRows::new(rows, heights, Some(&sink));
    let layout = layout.unwrap_or_else(|| cached.layout.clone());
    TreeRows {
        cached,
        layout,
        keys,
        open,
        parents,
        sink,
    }
}

/// Drop the rows shrinking out that no frame can show: only the ones the
/// viewport reaches keep their mark, so a closed node's children animate at
/// most one viewport's worth above and below the row the write names.
///
/// A closed Movies letter group can hold a hundred rows. They all lay out at
/// no height, so they share one top edge: the window holds every one of them,
/// the shell mounts them all, and every one of them animates its own height on
/// every frame. A direct close has no opened row to measure from, so the first
/// row the write closes is the reference; the rows above it keep only the
/// height the opened row's offset in view leaves visible, which is the height
/// that animates above it.
pub(super) fn trim_leaving(
    rows: &mut Vec<ListRow<GuiRowKey, TreeExtra>>,
    motion: &TreeMotion,
    heights: RowHeights,
    viewport_height: f32,
) {
    let Some(reference) = reference_row(rows, motion) else {
        return;
    };
    // A viewport that was never measured paints no row, and nothing says where
    // its window ends: every leaving row stays, as it did before the cap.
    let below = if viewport_height > 0.0 {
        viewport_height
    } else {
        f32::INFINITY
    };
    let start = covered_above(rows, reference, motion.anchor.unwrap_or(0.0), heights);
    let end = covered_below(rows, reference, below, heights);
    let mut index = 0;
    rows.retain(|row| {
        let held = index >= start && index < end;
        index += 1;
        held || row.motion != RowMotion::Leave
    });
}

/// The row the trim measures from: the row the write opened, or the first row
/// it closes when it opened none, which is a direct close.
fn reference_row(rows: &[ListRow<GuiRowKey, TreeExtra>], motion: &TreeMotion) -> Option<usize> {
    rows.iter()
        .position(|row| motion.grow.contains(&row.key))
        .or_else(|| rows.iter().position(|row| row.motion == RowMotion::Leave))
}

/// The first row the trim keeps: the rows from `reference` up to `height`
/// pixels of leaving rows above it.
fn covered_above(
    rows: &[ListRow<GuiRowKey, TreeExtra>],
    reference: usize,
    height: f32,
    heights: RowHeights,
) -> usize {
    let mut covered = 0.0;
    let mut start = reference;
    while start > 0 && covered < height {
        start -= 1;
        if rows[start].motion == RowMotion::Leave {
            covered += heights.of(&rows[start]);
        }
    }
    start
}

/// One past the last row the trim keeps: the rows from `reference` down to
/// `height` pixels of leaving rows below it, or the list's end.
fn covered_below(
    rows: &[ListRow<GuiRowKey, TreeExtra>],
    reference: usize,
    height: f32,
    heights: RowHeights,
) -> usize {
    let mut covered = 0.0;
    let mut end = reference;
    while end < rows.len() && covered < height {
        if rows[end].motion == RowMotion::Leave {
            covered += heights.of(&rows[end]);
        }
        end += 1;
    }
    end
}

/// The keys of the rows one revision shrinks out, in paint order.
fn leaving_keys(rows: &[ListRow<GuiRowKey, TreeExtra>]) -> Vec<GuiRowKey> {
    rows.iter()
        .filter(|row| row.motion == RowMotion::Leave)
        .map(|row| row.key.clone())
        .collect()
}

/// The keys the window's painted facts name: the rows a key can reach, in paint
/// order, which is every painted row but the ones shrinking out.
pub(super) fn painted_keys(rows: &[ListRow<GuiRowKey, TreeExtra>]) -> Arc<[GuiRowKey]> {
    rows.iter()
        .filter(|row| row.motion != RowMotion::Leave)
        .map(|row| row.key.clone())
        .collect()
}

/// The parent index without the rows a revision shrinks out, which no toggle
/// reaches while they animate: a map with no such key is the map itself.
pub(super) fn without(parents: Parents, leaving: &[GuiRowKey]) -> Parents {
    if leaving.is_empty() {
        return parents;
    }
    Arc::new(
        parents
            .iter()
            .filter(|(key, _)| !leaving.contains(key))
            .map(|(key, above)| (key.clone(), above.clone()))
            .collect(),
    )
}
