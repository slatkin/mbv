//! TREE (`gui-component-architecture` design D1, D2, D4, D6, D7, D10, D11):
//! the Library list level whose rows open and close. It extends LIBRARY LIST
//! with what only a tree has: the expansion state machine over the window's
//! list state, the Expand all and Collapse all header presses, the child load
//! an open asks the core for (a `Toggle` intent, which each destination's
//! resolve maps to its own load), and the rename draft's `Field` row over
//! FIELD BASE.
//!
//! The frame carries every row the projection minted, in paint order, with
//! each row's depth. The level paints the rows whose ancestors are open,
//! narrowed by the `/` filter the way the Music and Shows trees narrowed
//! before: a row paints when its title matches or a descendant's does, a node
//! with a kept descendant paints open so no match hides, and a node the user
//! closed under the filter stays shut (`filter_closed`). Outside a filter a
//! node paints open when the window has it open.
//!
//! The state machine's values are the window's list map (design D11), keyed by
//! the list's [`GuiListId`] and each node's key, and a destination change mints
//! a new id, so a tree starts closed. The machine's rules are the level's:
//! [`write_toggle`], [`write_expand_all`], and [`write_collapse_all`] below.
//! The row build carries each painted row's open fact, so the base's guides,
//! its `aria-expanded`, and its hover toggle paint what the machine decided.

use std::collections::HashMap;
use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListId, GuiListNoticeFrame, GuiListRowFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct, GuiListIntent};
use crate::window::channel::CoreLink;
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::list::row::LevelRow;
use crate::window::components::list::viewport::{
    ListRows, ViewportWiring, list_viewport, reset_scroll_top,
};
use crate::window::components::list::{
    ListCaps, ListRow, ListSink, ListSource, RowExtra, RowFill, RowState,
};
use crate::window::list_states::{ListState, ListStates, RenameDraft};
use crate::window::sections::SectionRef;

use super::header::library_list_header;
use super::heights::library_heights;
use super::rail::LibraryLetterRail;
use super::rows::{filter_match, rail_entries};
use super::source::painted_pick;
use super::source::{LETTERED_CAPS, PLAIN_CAPS};
use super::view::{RAIL_PADDING, SECTION_HEADING_TOKENS, SHELL_PADDING};

#[cfg(test)]
mod tests;

/// The level's own cells (design D2): a row paints none, or the rename draft's
/// FIELD BASE input the base's `Field`-row box holds. The input's writes come
/// from the view, which owns the draft's state reads; the cells stay data.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum TreeExtra {
    /// The row paints the shared cells alone.
    None,
    /// The row is the rename draft's: the input paints the draft's text, and
    /// its commit and cancel return to the view.
    Rename {
        /// The draft text the input paints.
        draft: String,
        /// A keystroke: the draft's new text.
        on_input: Callback<String>,
        /// The draft's commit: the view sends the `Rename` act and closes the
        /// draft.
        on_commit: Callback<()>,
        /// The draft's cancel: the view closes the draft and sends nothing.
        on_cancel: Callback<()>,
    },
}

impl RowExtra for TreeExtra {
    fn paint(&self, cells: &GuiRowCellsFrame) -> Option<Element> {
        let TreeExtra::Rename {
            draft,
            on_input,
            on_commit,
            on_cancel,
        } = self
        else {
            return None;
        };
        let on_input = *on_input;
        let on_commit = *on_commit;
        let on_cancel = *on_cancel;
        Some(rsx! {
            div {
                class: "flex min-w-0",
                style: "flex: 1; --field-flex: 1 1 auto; --field-min-width: 0;",
                "data-list-rename": "",
                Field {
                    value: draft.clone(),
                    look: FieldLook::Settings,
                    // The row's cells carry the field's accessible name, so
                    // the base words no destination's field itself.
                    aria_label: cells.title.clone(),
                    // The draft is open while its row paints, so the input
                    // takes the keyboard on its mount, as the rename field
                    // always did.
                    open: Some(true),
                    on_input,
                    on_commit: Some(on_commit),
                    on_cancel: Some(on_cancel),
                }
            }
        })
    }
}

impl crate::window::components::list::private::Sealed for TreeExtra {}

impl crate::window::components::list::private::RowPainter for TreeExtra {
    fn paint_row(_paint: &LevelRow<'_, Self>) -> Option<Element> {
        None
    }
}

/// The level's source (design D2): the tree's painted rows, its capabilities,
/// its sink, and the painted open fact of each row.
pub(super) struct TreeSource {
    /// The list instance the core minted.
    id: GuiListId,
    /// The rows the list paints, in paint order.
    rows: Arc<[ListRow<GuiRowKey, TreeExtra>]>,
    /// The mechanics the level turns on.
    caps: ListCaps,
    /// Where the list's acts go.
    sink: ListSink<GuiRowKey>,
    /// The one notice the list paints above its rows.
    notice: Option<GuiListNoticeFrame>,
    /// The row the list fills, `None` while it fills none.
    selected: Option<GuiRowKey>,
    /// The painted open fact of each row that opens — an expandable row, and
    /// the rename draft's `Field` row, whose guide follows its parent's. The
    /// row build computed the facts (the machine's answer), so the source
    /// hands the base the facts without rebuilding the frame's walk.
    open: HashMap<GuiRowKey, bool>,
}

impl TreeSource {
    /// The source of one tree: its identity, its painted rows, its one
    /// notice, the window state its rows paint from, and the painted open
    /// facts.
    pub(super) fn new(
        id: GuiListId,
        rows: Arc<[ListRow<GuiRowKey, TreeExtra>]>,
        notice: Option<GuiListNoticeFrame>,
        selected: Option<GuiRowKey>,
        lettered: bool,
        open: HashMap<GuiRowKey, bool>,
        sink: ListSink<GuiRowKey>,
    ) -> Self {
        let caps = if lettered { LETTERED_CAPS } else { PLAIN_CAPS };
        Self {
            id,
            rows,
            caps: ListCaps::new(caps),
            sink,
            notice,
            selected,
            open,
        }
    }
}

impl crate::window::components::list::private::Sealed for TreeSource {}

impl ListSource for TreeSource {
    type Key = GuiRowKey;
    type Extra = TreeExtra;

    fn id(&self) -> &GuiListId {
        &self.id
    }

    fn rows(&self) -> &[ListRow<GuiRowKey, TreeExtra>] {
        &self.rows
    }

    fn caps(&self) -> ListCaps {
        self.caps
    }

    fn sink(&self) -> ListSink<GuiRowKey> {
        self.sink.clone()
    }

    fn row_state(&self, row: &ListRow<GuiRowKey, TreeExtra>) -> RowState {
        RowState {
            fill: if self.selected.as_ref() == Some(&row.key) {
                RowFill::Selected
            } else {
                RowFill::Rest
            },
            cursor: false,
            open: self.open.get(&row.key).copied(),
        }
    }

    fn notice(&self) -> Option<&GuiListNoticeFrame> {
        self.notice.as_ref()
    }
}

/// Whether a filter narrows the rows: its trimmed text holds.
fn narrowing(filter: &str) -> bool {
    !filter.trim().is_empty()
}

/// One toggle's write (the machine): under a narrowing filter the write names
/// the filter's closed set, whose nodes stay shut while the filter opens their
/// matches; outside a filter it names the open set.
fn write_toggle(states: &ListStates, id: &GuiListId, key: &GuiRowKey, open: bool) {
    let filter_narrowing = narrowing(&states.state(id).filter);
    states.update(id, |state| {
        if filter_narrowing {
            state.filter_closed.retain(|held| held != key);
            if !open {
                state.filter_closed.push(key.clone());
            }
        } else {
            state.open.retain(|held| held != key);
            if open {
                state.open.push(key.clone());
            }
        }
    });
}

/// Expand all's write (the machine): every painted top-level parent row opens,
/// and its key leaves the filter's closed set, so the row stays open after the
/// filter clears. A nested parent's open state stays as it was, so the press
/// opens no album and no season.
fn write_expand_all(states: &ListStates, id: &GuiListId, tops: &[GuiRowKey]) {
    states.update(id, |state| {
        for key in tops {
            state.open.retain(|held| held != key);
            state.open.push(key.clone());
            state.filter_closed.retain(|held| held != key);
        }
    });
}

/// Collapse all's write (the machine): every open row closes at every level.
/// While the filter narrows the rows, the painted parent rows also enter the
/// filter's closed set, so the rows the filter opened stay shut after it
/// clears.
fn write_collapse_all(states: &ListStates, id: &GuiListId, parents: &[GuiRowKey]) {
    let filter_narrowing = narrowing(&states.state(id).filter);
    states.update(id, |state| {
        state.open.clear();
        if filter_narrowing {
            for key in parents {
                if !state.filter_closed.contains(key) {
                    state.filter_closed.push(key.clone());
                }
            }
        }
    });
}

/// The toggle the shared key map records (design D4, D7): the map's Right and
/// Left keys name the open state a row's key takes, and the level records the
/// write for a tree's frame. Only an expandable row the frame still holds
/// opens or closes.
pub(super) fn key_toggle(
    frame: &GuiListFrame,
    states: &ListStates,
    id: &GuiListId,
    key: &GuiRowKey,
    open: bool,
) {
    if !frame
        .rows
        .iter()
        .any(|row| &row.key == key && row.expandable)
    {
        return;
    }
    write_toggle(states, id, key, open);
}

/// The toggle Enter records (design D4, D7): Enter over an expandable painted
/// row flips it, the way the row's double-click does — the flip is the row's
/// painted open fact inverted, the same fact the chevron's press inverts. Only
/// an expandable row the frame still holds flips, and the `Activate` act the
/// map sends still goes to the core, whose resolve owns the destination's
/// behaviour (a parent's resolve runs none, so the flip is the whole answer;
/// a Playlists playlist's resolve opens or collapses the core's one open
/// node, whose frame lands and the screen's mirror follows).
pub(super) fn key_activate(
    frame: &GuiListFrame,
    states: &ListStates,
    id: &GuiListId,
    key: &GuiRowKey,
) {
    if !frame
        .rows
        .iter()
        .any(|row| &row.key == key && row.expandable)
    {
        return;
    }
    let state = states.state(id);
    let open = painted(frame, &state)
        .open
        .get(key)
        .is_some_and(|&open| open);
    write_toggle(states, id, key, !open);
}

/// The rows the shared key map measures its movement keys against (design D4):
/// the tree's painted rows, as the base's rows without the level's own cells.
pub(super) fn key_rows(frame: &GuiListFrame, state: &ListState) -> Vec<ListRow<GuiRowKey, ()>> {
    painted(frame, state)
        .rows
        .into_iter()
        .map(|row| {
            let ListRow {
                key,
                role,
                depth,
                cells,
                play,
                playing,
                span,
                art,
                expandable,
                hover_actions,
                ..
            } = row;
            ListRow {
                key,
                role,
                depth,
                cells,
                play,
                playing,
                span,
                art,
                expandable,
                hover_actions,
                extra: (),
            }
        })
        .collect()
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
fn subtree_kept(frame: &GuiListFrame, matches: &[bool]) -> Vec<bool> {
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

/// The walk that picks the tree's painted rows: a row paints when its title
/// matches the filter or a descendant's does, and when every ancestor painted
/// open; a `Field` row paints under its parent while the draft names it, open
/// parent or not.
fn painted(frame: &GuiListFrame, state: &ListState) -> TreePaint {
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
                    rows.push(ListRow::from_frame(row.clone(), TreeExtra::None));
                }
            }
            GuiRowRole::Root | GuiRowRole::Branch | GuiRowRole::Leaf => {
                if (!matches[index] && !subtree_kept[index])
                    || !ancestors_open(&chain_open, row.depth)
                {
                    continue;
                }
                let open = row_open(state, filter_narrowing, subtree_kept[index], &row.key);
                if let Some(spacer) = pending_spacer.take() {
                    rows.push(ListRow::from_frame(spacer, TreeExtra::None));
                }
                if let Some(heading) = pending_heading.take() {
                    rows.push(ListRow::from_frame(heading, TreeExtra::None));
                }
                if row.expandable {
                    open_facts.insert(row.key.clone(), open);
                }
                rows.push(ListRow::from_frame(row.clone(), TreeExtra::None));
                chain_open.truncate(row.depth);
                chain_open.push(open);
                emitted = true;
            }
        }
    }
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

/// The tree's own half of its acts (design D7): the write each act does to the
/// window's list state before the core sees it. A press picks the row; a
/// toggle records the open state of an expandable painted row; Expand all and
/// Collapse all write the machine; a sort returns the list to its first row.
/// Every act still goes to the core, whose resolve owns the destination's
/// behaviour.
fn write_act(
    act: &GuiListAct,
    states: &ListStates,
    id: &GuiListId,
    expandable: &[GuiRowKey],
    tops: &[GuiRowKey],
) {
    match act {
        GuiListAct::Press(key) => states.select(id, Some(key.clone())),
        GuiListAct::Toggle(key, open) => {
            if expandable.contains(key) {
                write_toggle(states, id, key, *open);
            }
        }
        GuiListAct::Header(GuiListHeaderAct::ExpandAll) => write_expand_all(states, id, tops),
        GuiListAct::Header(GuiListHeaderAct::CollapseAll) => {
            write_collapse_all(states, id, expandable);
        }
        GuiListAct::Header(GuiListHeaderAct::Sort(_)) => reset_scroll_top(states.store(id)),
        _ => {}
    }
}

/// The rename draft's cells (design D11): the field row the draft names paints
/// the input, and its writes keep the draft in the window's list state. The
/// commit sends the `Rename` act and closes the draft; a cancel closes it and
/// sends nothing.
fn rename_cells(
    rows: &mut [ListRow<GuiRowKey, TreeExtra>],
    draft: &RenameDraft,
    states: &ListStates,
    id: &GuiListId,
    sink: &ListSink<GuiRowKey>,
) {
    for row in rows {
        if row.role != GuiRowRole::Field || row.key != draft.key {
            continue;
        }
        let input_key = row.key.clone();
        let input_states = states.clone();
        let input_id = id.clone();
        let commit_key = row.key.clone();
        let commit_sink = sink.clone();
        let commit_states = states.clone();
        let commit_id = id.clone();
        let cancel_states = states.clone();
        let cancel_id = id.clone();
        let draft_text = draft.draft.clone();
        row.extra = TreeExtra::Rename {
            draft: draft_text.clone(),
            on_input: Callback::new(move |text: String| {
                input_states.set_rename(
                    &input_id,
                    Some(RenameDraft {
                        key: input_key.clone(),
                        draft: text,
                    }),
                );
            }),
            on_commit: Callback::new(move |()| {
                commit_sink.send(GuiListAct::Rename(commit_key.clone(), draft_text.clone()));
                commit_states.set_rename(&commit_id, None);
            }),
            on_cancel: Callback::new(move |()| {
                cancel_states.set_rename(&cancel_id, None);
            }),
        };
    }
}

/// The tree's acts (design D7): every act writes the tree's own half into the
/// window's list state, then goes to the core, whose resolve owns the
/// destination's behaviour.
fn intent_sink(
    link: CoreLink,
    id: GuiListId,
    states: ListStates,
    expandable: Vec<GuiRowKey>,
    tops: Vec<GuiRowKey>,
) -> Callback<GuiListIntent> {
    Callback::new(move |intent: GuiListIntent| {
        write_act(&intent.act, &states, &id, &expandable, &tops);
        link.list(intent);
    })
}

/// One tree Library destination's list (design D1, D4): the header band with
/// its Expand all and Collapse all presses, the rows over native scroll, and
/// the letter rail where the frame carries one. The list reads its carried
/// frame through the section handle, so a panel repaint never deep-clones the
/// frame's rows for it.
#[component]
pub fn LibraryTreeView(section: SectionRef<GuiListFrame>) -> Element {
    let states = consume_context::<ListStates>();
    let link = consume_context::<CoreLink>();
    let frame = &*section;
    let id = frame.id.clone();
    let state = states.state(&id);
    let heights = library_heights(frame);
    let lettered = frame.letters.is_some();

    // The painted rows and the machine's inputs (design D6, D11): the frame's
    // rows under the open nodes, the filter, and the rename draft. The
    // expandable keys are the toggle's gate and Collapse all's, the top-level
    // ones Expand all's.
    let paint = painted(frame, &state);
    let expandable: Vec<GuiRowKey> = paint
        .rows
        .iter()
        .filter(|row| row.expandable)
        .map(|row| row.key.clone())
        .collect();
    let tops: Vec<GuiRowKey> = paint
        .rows
        .iter()
        .filter(|row| row.expandable && row.depth == 0)
        .map(|row| row.key.clone())
        .collect();

    // The tree's acts (design D7): a press picks; a toggle records the open
    // state (whose open asks the core for the row's children); Expand all and
    // Collapse all write the machine; a sort returns the list to its first row
    // as the flat list's does.
    let intent_send = intent_sink(
        CoreLink::clone(&link),
        id.clone(),
        states.clone(),
        expandable.clone(),
        tops.clone(),
    );
    let send = Callback::new({
        let id = id.clone();
        move |act: GuiListAct| {
            intent_send.call(GuiListIntent::new(id.clone(), act));
        }
    });
    let sink = ListSink::new(id.clone(), intent_send, Callback::new(|key: GuiRowKey| key));

    // The rename draft's cells (design D11): the field row the draft names
    // paints the input, and its writes keep the draft in the window's list
    // state.
    let mut rows = paint.rows;
    if let Some(draft) = state.rename.clone() {
        rename_cells(&mut rows, &draft, &states, &id, &sink);
    }
    let cached = ListRows::new(rows, heights, None);
    let rows: Arc<[ListRow<GuiRowKey, TreeExtra>]> = Arc::clone(&cached.rows);

    let source = TreeSource::new(
        id.clone(),
        Arc::clone(&rows),
        frame.notice.clone(),
        painted_pick(frame, &state),
        lettered,
        paint.open,
        sink,
    );

    // The three DOM reports (design D11): the measured viewport, the native
    // offset, and the rows in view.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let selected = state.selected.clone();
    let on_measure = Callback::new(move |height: f32| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            heights,
            selected.as_ref(),
            height,
        );
    });
    let scroll_states = states.clone();
    let scroll_id = id.clone();
    let total = cached.layout.total();
    let on_scroll = Callback::new(move |top: f32| {
        scroll_states.set_scroll(&scroll_id, total, top);
    });
    let reports_art = frame.rows.iter().any(|row| row.art.is_some());
    let wiring = ViewportWiring {
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        padding: if lettered {
            RAIL_PADDING
        } else {
            SHELL_PADDING
        },
        on_measure,
        on_scroll,
        report_rows_in_view: reports_art,
    };

    // The rail (design D6): a name-sorted tree's letters, each anchored on its
    // first painted row; a press scrolls that row into view.
    let rail = frame.letters.as_ref().map(|letters| {
        let entries = rail_entries(&rows, letters);
        let jump_states = states.clone();
        let jump_id = id.clone();
        let jump_rows = Arc::clone(&rows);
        let jump = Callback::new(move |key: GuiRowKey| {
            jump_states.reveal(&jump_id, &jump_rows, heights, &key);
        });
        (!entries.is_empty()).then(|| {
            rsx! {
                LibraryLetterRail {
                    letters: entries,
                    jump,
                }
            }
        })
    });
    let rail = rail.flatten();

    // The base or the rail, inside the row that holds both.
    let shell = rsx! {
        div {
            class: "flex min-h-0 flex-1",
            style: "overflow: hidden;",
            {list_viewport(&wiring)}
            {rail}
        }
    };

    let tokens = if lettered { "" } else { SECTION_HEADING_TOKENS };
    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            style: "{tokens}",
            "data-library-tree": "",
            {library_list_header(frame, &state, &states, send)}
            {shell}
        }
    }
}
