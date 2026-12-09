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

use std::collections::HashMap;
use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListFrame, GuiListRowFrame, GuiRowKey, GuiRowRole};
use crate::window::channel::CoreLink;
use crate::window::components::list::ListSink;
use crate::window::components::list::viewport::{ListRows, RowHeights};
use crate::window::list_states::{ListState, ListStates, RenameDraft};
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
/// painted row, and nothing that changes only its fill.
#[derive(Clone, PartialEq)]
struct Deps {
    section: SectionRef<GuiListFrame>,
    filter: String,
    open: Vec<GuiRowKey>,
    filter_closed: Vec<GuiRowKey>,
    rename: Option<RenameDraft>,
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
) -> TreeRows {
    let deps = Deps {
        section: SectionRef::clone(section),
        filter: state.filter.clone(),
        open: state.open.clone(),
        filter_closed: state.filter_closed.clone(),
        rename: state.rename.clone(),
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
    let paint = painted(frame, state);
    let open = Arc::new(paint.open);
    let keys: Arc<[GuiRowKey]> = paint.rows.iter().map(|row| row.key.clone()).collect();
    let parents = parent_index(frame);
    let mut rows = paint.rows;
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
    TreeRows {
        cached,
        keys,
        open,
        parents,
        sink,
    }
}
