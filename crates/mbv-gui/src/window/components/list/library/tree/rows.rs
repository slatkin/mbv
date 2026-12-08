//! TREE's cached rows (design D4, D11): the painted rows with their layout, the
//! tree's painted open facts, and the intent sink every row and header control
//! sends through — built once per revision of the facts the paint reads.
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

use crate::bridge::frame::list::{GuiListFrame, GuiRowKey};
use crate::window::channel::CoreLink;
use crate::window::components::list::ListSink;
use crate::window::components::list::viewport::{ListRows, RowHeights};
use crate::window::list_states::{ListState, ListStates, RenameDraft};
use crate::window::sections::SectionRef;

use super::{TreeExtra, intent_sink, painted, rename_cells};

/// One tree revision's painted artifact (design D4): the rows and their layout,
/// the painted open facts, and the sink.
#[derive(Clone)]
pub(super) struct TreeRows {
    /// The rows the tree paints, with the layout over them.
    pub cached: ListRows<GuiRowKey, TreeExtra>,
    /// The painted open fact of each row that opens, shared with the source so
    /// a render clones no map.
    pub open: Arc<HashMap<GuiRowKey, bool>>,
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

/// One revision's artifact (design D4): the paint walk, the two key vecs the
/// sink's acts gate on, the sink, and the rename draft's cells. The build runs
/// the walk once, so the scroll ticks that follow read what it left.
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
    let mut rows = paint.rows;
    // The sink's gates (design D4, D7): the expandable keys are the toggle's
    // and Collapse all's, the top-level ones Expand all's.
    let expandable: Vec<GuiRowKey> = rows
        .iter()
        .filter(|row| row.expandable)
        .map(|row| row.key.clone())
        .collect();
    let tops: Vec<GuiRowKey> = rows
        .iter()
        .filter(|row| row.expandable && row.depth == 0)
        .map(|row| row.key.clone())
        .collect();
    let intent_send = intent_sink(
        CoreLink::clone(link),
        id.clone(),
        states.clone(),
        expandable,
        tops,
    );
    let sink = ListSink::new(id.clone(), intent_send, Callback::new(|key: GuiRowKey| key));
    if let Some(draft) = state.rename.clone() {
        rename_cells(&mut rows, &draft, states, &id, &sink);
    }
    let cached = ListRows::new(rows, heights, Some(&sink));
    TreeRows { cached, open, sink }
}
