//! TREE (`gui-component-architecture` design D1, D2, D4, D6, D7, D10, D11):
//! the Library list level whose rows open and close. It extends LIBRARY LIST
//! with what only a tree has: the expansion state machine over the window's
//! list state, the child load an open asks the core for (a `Toggle` intent,
//! which each destination's resolve maps to its own load), and the rename
//! draft's `Field` row over FIELD BASE.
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
//! a new id, so a tree starts closed. The machine's one rule is the level's:
//! [`write_toggle`] below — an open closes the key's siblings, so every level is
//! an accordion (design D1), and the open path names them through the parent
//! index the row build makes from the frame's rows. The open also measures the
//! row's offset in the view before the write, and the render that follows
//! restores it ([`settle_anchor`]), so a sibling closing above the row leaves
//! the row where the user saw it (design D2).
//! The row build carries each painted row's open fact, so the base's rails,
//! its `aria-expanded`, and its hover toggle paint what the machine decided.
//! A write that changes which collection row is open reports that collection to
//! the core (`GuiListAct::OpenCollection`, change `tree-accordion-library-roots`
//! design D10), so the core keeps the open collection and asks a failed one
//! again; no other write reports one, and a toggle under the filter reports
//! nothing because it leaves the open set alone.

use std::collections::HashMap;
use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListId, GuiListNoticeFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct, GuiListIntent};
use crate::window::channel::CoreLink;
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::list::enqueue_source::use_enqueue_source;
use crate::window::components::list::row::{LevelRow, WellEdge};
use crate::window::components::list::viewport::{
    RowLayout, ViewportWiring, list_viewport, reset_scroll_top,
};
use crate::window::components::list::{
    ListCaps, ListRow, ListSink, ListSource, RowExtra, RowFill, RowState,
};
use crate::window::components::list_drag::DragSourceSpec;
use crate::window::components::list_drag::resolve::ListBox;
use crate::window::list_states::{ListStates, PaintedLayout, RenameDraft};
use crate::window::sections::SectionRef;

use super::header::library_list_header;
use super::heights::library_heights;
use super::rail::{LibraryLetterRail, RAIL_WIDTH_PX};
use super::rows::rail_entries;
use super::source::painted_pick;
use super::source::{LETTERED_CAPS, PLAIN_CAPS};
use super::view::{RAIL_PADDING, SECTION_HEADING_TOKENS, SHELL_PADDING};

mod branch;
mod collection;
pub(super) mod geometry;
mod leaf;
mod paint;
mod pinned;
mod rows;

use paint::painted;
use pinned::{BandWiring, pinned_band, pinned_band_height, rail_region};
pub(super) use rows::Collections;
use rows::{Parents, collections, use_tree_rows};

#[cfg(test)]
mod tests;

/// The level's own cells (design D2): a row paints none, or the rename draft's
/// FIELD BASE input the base's `Field`-row box holds. The input's writes come
/// from the view, which owns the draft's state reads; the cells stay data.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum TreeExtra {
    /// The row paints the shared cells alone.
    None,
    /// A painted tree item's place (design D3, D4): the sibling position its
    /// branch painter reads and the well edge its leaf painter reads. The
    /// row's own role says which fact the row has.
    Item {
        /// The 0-based count of the painted `Branch` rows under the row's
        /// root — a branch row's fact, and `None` on every other row. A
        /// filter re-counts it, and a scroll never changes it.
        sibling: Option<usize>,
        /// The leaf's place in its painted run — a nested leaf's fact, and
        /// `None` on every other row. It sets the well's gaps above and below
        /// the row.
        well: Option<WellEdge>,
    },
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
    fn paint_row(paint: &LevelRow<'_, Self>) -> Option<Element> {
        match paint.row.role {
            GuiRowRole::Collection => Some(collection::collection(paint)),
            GuiRowRole::Branch => Some(branch::branch(paint)),
            GuiRowRole::Leaf if paint.row.depth >= 1 => Some(leaf::leaf(paint)),
            GuiRowRole::Root
            | GuiRowRole::Leaf
            | GuiRowRole::Heading
            | GuiRowRole::Spacer
            | GuiRowRole::Field => None,
        }
    }
}

/// The level's source (design D2): the tree's painted rows, its capabilities,
/// its sink, the painted open fact of each row, and the drag its rows arm.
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
    /// the rename draft's `Field` row, whose rail follows its parent's. The
    /// row build computed the facts (the machine's answer) and the tree's row
    /// hook shares them, so the source hands the base the facts without
    /// rebuilding the frame's walk.
    open: Arc<HashMap<GuiRowKey, bool>>,
    /// The drag the level's rows arm (`gui-native-drag-and-drop` design D3),
    /// `None` on a tree the panel made no source — the Playlists screen's.
    drag: Option<DragSourceSpec>,
}

impl TreeSource {
    /// The source of one tree: its identity, its painted rows, its one
    /// notice, the window state its rows paint from, the painted open
    /// facts, and the drag its rows arm.
    pub(super) fn new(
        id: GuiListId,
        rows: Arc<[ListRow<GuiRowKey, TreeExtra>]>,
        notice: Option<GuiListNoticeFrame>,
        selected: Option<GuiRowKey>,
        lettered: bool,
        open: Arc<HashMap<GuiRowKey, bool>>,
        sink: ListSink<GuiRowKey>,
        drag: Option<DragSourceSpec>,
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
            drag,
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

    fn pick(&self) -> Option<&GuiRowKey> {
        self.selected.as_ref()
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
            carried: false,
            drop_target: false,
        }
    }

    fn notice(&self) -> Option<&GuiListNoticeFrame> {
        self.notice.as_ref()
    }

    fn drag_source(&self) -> Option<DragSourceSpec> {
        self.drag.clone()
    }
}

/// Whether a filter narrows the rows: its trimmed text holds.
fn narrowing(filter: &str) -> bool {
    !filter.trim().is_empty()
}

/// The siblings one open closes (design D1): every other expandable key the
/// index gives the same parent.
fn siblings_of(parents: &Parents, key: &GuiRowKey) -> Vec<GuiRowKey> {
    let parent = parents.get(key).and_then(|above| above.as_ref());
    parents
        .iter()
        .filter(|(sibling, above)| *sibling != key && above.as_ref() == parent)
        .map(|(sibling, _)| sibling.clone())
        .collect()
}

/// The collection a tree's open set leaves open (change
/// `tree-accordion-library-roots` design D10): the first of the frame's
/// collection rows that is open, in catalog order. At most one is open, because
/// an open closes its siblings, so the first one is the answer.
fn open_collection(collections: &[GuiRowKey], open: &[GuiRowKey]) -> Option<GuiRowKey> {
    collections
        .iter()
        .find(|collection| open.contains(collection))
        .cloned()
}

/// One toggle's write (the machine, design D1): under a narrowing filter the
/// write names the filter's closed set, whose nodes stay shut while the filter
/// opens their matches; outside a filter it names the open set.
///
/// An open also closes the key's siblings — under a filter by adding them to the
/// closed set, so a match of theirs no longer opens them, and outside one by
/// dropping them from the open set. It leaves the siblings' descendants alone, so
/// a sibling reopens with its children as they were. A close closes nothing else.
///
/// An open also arms the one-shot scroll anchor (design D2): a closed sibling
/// above the row drops its painted rows, so the row rises by their height. The
/// offset in view it holds now is what the next render restores
/// ([`settle_anchor`]).
///
/// The write reports the collection the open set holds afterwards when it
/// changed (change `tree-accordion-library-roots` design D10). A toggle under a
/// narrowing filter never touches the open set, so a temporary open of a
/// collection is reported to no one. Every write spends the frame's open seed,
/// so the seed opens the saved collection only while the user has not opened or
/// closed a node of their own.
fn write_toggle(
    states: &ListStates,
    id: &GuiListId,
    parents: &Parents,
    collections: &[GuiRowKey],
    key: &GuiRowKey,
    open: bool,
) -> Option<GuiListAct> {
    let held = states.state(id);
    let filter_narrowing = narrowing(&held.filter);
    let before = open_collection(collections, &held.open);
    let siblings = if open {
        siblings_of(parents, key)
    } else {
        Vec::new()
    };
    let anchor = if open {
        states.anchor_offset_in_view(id, key)
    } else {
        None
    };
    let mut after = before.clone();
    states.update(id, |state| {
        state.seed_spent = true;
        if let Some(offset_in_view) = anchor {
            state.pending_anchor = Some((key.clone(), offset_in_view));
        }
        if filter_narrowing {
            let closed = &mut state.filter_closed;
            closed.retain(|held| held != key);
            if open {
                closed.retain(|held| !siblings.contains(held));
                closed.extend(siblings.iter().cloned());
            } else {
                closed.push(key.clone());
            }
        } else {
            let opened = &mut state.open;
            opened.retain(|held| held != key);
            if open {
                opened.retain(|held| !siblings.contains(held));
                opened.push(key.clone());
            }
        }
        after = open_collection(collections, &state.open);
    });
    (before != after).then_some(GuiListAct::OpenCollection(after))
}

/// The one-shot scroll anchor's other half (design D2): after the write rebuilt
/// the rows, the opened row sits at its new top, so the list scrolls to keep the
/// offset in view the write measured, held inside the new rows' range. The write
/// clears the anchor, so a later render settles nothing; `reset_scroll_top` and
/// `reveal` stay the only other scroll an act moves.
pub(super) fn settle_anchor(
    states: &ListStates,
    id: &GuiListId,
    rows: &[ListRow<GuiRowKey, TreeExtra>],
    layout: &RowLayout,
) {
    let Some((key, offset_in_view)) = states.state(id).pending_anchor else {
        return;
    };
    if let Some((top, _)) = rows
        .iter()
        .position(|row| row.key == key)
        .and_then(|index| layout.span(index))
    {
        states.set_scroll(id, layout.total(), top - offset_in_view);
    }
    states.set_pending_anchor(id, None);
}

/// The toggle the shared key map records (design D1, D4, D7): the map's Right
/// and Left keys name the open state a row's key takes, and the level records the
/// write for a tree's frame. Only an expandable row the tree last painted opens
/// or closes, and the parent index it published names them. The write's
/// open-collection report goes to the core ahead of the act the map sends
/// (change `tree-accordion-library-roots` design D10).
pub(super) fn key_toggle(
    states: &ListStates,
    id: &GuiListId,
    key: &GuiRowKey,
    open: bool,
    frame: &GuiListFrame,
    link: &CoreLink,
) {
    let Some(parents) = states.painted_parents(id) else {
        return;
    };
    if !parents.contains_key(key) {
        return;
    }
    let report = write_toggle(states, id, &parents, &collections(frame), key, open);
    if let Some(report) = report {
        link.list(GuiListIntent::new(id.clone(), report));
    }
}

/// The toggle Enter records (design D1, D4, D7): Enter over an expandable painted
/// row flips it, the way the row's double-click does — the flip is the row's
/// painted open fact inverted, the same fact the chevron's press inverts. Only an
/// expandable row the tree last painted flips, and the `Activate` act the map
/// sends still goes to the core, whose resolve owns the destination's behaviour
/// (a parent's resolve runs none, so the flip is the whole answer; a Playlists
/// playlist's resolve opens or collapses the core's one open node, whose frame
/// lands and the screen's mirror follows). The write's open-collection report
/// goes to the core, so an Enter open of a collection reaches it too.
pub(super) fn key_activate(
    states: &ListStates,
    id: &GuiListId,
    key: &GuiRowKey,
    frame: &GuiListFrame,
    link: &CoreLink,
) {
    let Some(parents) = states.painted_parents(id) else {
        return;
    };
    if !parents.contains_key(key) {
        return;
    }
    let open = states.painted_open(id, key).is_some_and(|open| open);
    let report = write_toggle(states, id, &parents, &collections(frame), key, !open);
    if let Some(report) = report {
        link.list(GuiListIntent::new(id.clone(), report));
    }
}

/// The tree's own half of its acts (design D1, D7): the write each act does to
/// the window's list state before the core sees it. A press picks the row; a
/// toggle records the open state of an expandable painted row; a sort returns
/// the list to its first row. Every act still goes to the core, whose resolve
/// owns the destination's behaviour. A toggle's write answers the
/// open-collection report it owes the core, if any (design D10).
fn write_act(
    act: &GuiListAct,
    states: &ListStates,
    id: &GuiListId,
    parents: &Parents,
    collections: &[GuiRowKey],
) -> Option<GuiListAct> {
    match act {
        GuiListAct::Press(key) => {
            states.select(id, Some(key.clone()));
            None
        }
        GuiListAct::Toggle(key, open) => {
            if !parents.contains_key(key) {
                return None;
            }
            write_toggle(states, id, parents, collections, key, *open)
        }
        GuiListAct::Header(GuiListHeaderAct::Sort(_)) => {
            reset_scroll_top(states.store(id));
            None
        }
        _ => None,
    }
}

/// The rename draft's cells (design D11): the field row the draft names paints
/// the input, and its writes keep the draft in the window's list state. The
/// commit sends the `Rename` act and closes the draft; a cancel closes it and
/// sends nothing.
pub(super) fn rename_cells(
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

/// The tree's acts (design D1, D7): every act writes the tree's own half into
/// the window's list state, then goes to the core, whose resolve owns the
/// destination's behaviour. The parent index gates the toggles and names the
/// siblings each open closes, and the collection rows name the collection a
/// write reports to the core (design D10).
pub(super) fn intent_sink(
    link: CoreLink,
    id: GuiListId,
    states: ListStates,
    parents: Parents,
    collections: Collections,
) -> Callback<GuiListIntent> {
    Callback::new(move |intent: GuiListIntent| {
        if let Some(report) = write_act(&intent.act, &states, &id, &parents, &collections) {
            link.list(GuiListIntent::new(id.clone(), report));
        }
        link.list(intent);
    })
}

/// One tree Library destination's list (design D1, D4): the header band, the
/// rows over native scroll, and the letter rail where the frame carries one and
/// the open collection the viewport's first row belongs to scopes it
/// (`tree-accordion-library-roots` design D7). The list reads its carried
/// frame through the section handle, so a panel repaint never deep-clones the
/// frame's rows for it.
///
/// `drag` makes the level an `Enqueue` drag source (`gui-native-drag-and-drop`
/// design D3): the Library panel passes it to the list it paints, and the
/// Playlists screen passes nothing, so its rows arm no drag.
#[component]
pub fn LibraryTreeView(section: SectionRef<GuiListFrame>, #[props(default)] drag: bool) -> Element {
    let states = consume_context::<ListStates>();
    let link = consume_context::<CoreLink>();
    let frame = &*section;
    let id = frame.id.clone();
    // The frame's open seed (change `tree-accordion-library-roots` design D10):
    // the core's saved collection opens one time, and the user's own open or
    // close spends the seed, so an older frame cannot reopen what they closed.
    states.apply_open_seed(&id, frame.open_seed.as_ref());
    let state = states.state(&id);
    let heights = library_heights(frame);
    let lettered = frame.letters.is_some();

    // The painted rows and the machine's inputs (design D4, D6, D11): the
    // tree's row hook builds them once per revision of the frame, the filter,
    // the open nodes, the filter's closed set, and the rename draft, so a
    // scroll tick rebuilds none of them. The published facts are what the
    // window's movement keys and Enter measure against, so no key press walks
    // the frame.
    let tree = use_tree_rows(&section, &state, heights, &link, &states);
    let cached = tree.cached.clone();
    let rows: Arc<[ListRow<GuiRowKey, TreeExtra>]> = Arc::clone(&cached.rows);
    let open = Arc::clone(&tree.open);
    states.publish_painted(
        &id,
        PaintedLayout {
            layout: cached.layout.clone(),
            keys: Some(Arc::clone(&tree.keys)),
            open: Some(Arc::clone(&open)),
            parents: Some(Arc::clone(&tree.parents)),
        },
    );
    // The accordion's one shot (design D2): an open that closed a sibling above
    // moved this row up the painted rows, so it keeps the offset in view the
    // write measured.
    settle_anchor(&states, &id, &rows, &cached.layout);
    let send = Callback::new({
        let sink = tree.sink.clone();
        move |act: GuiListAct| sink.send(act)
    });

    // The drag the level's rows arm (`gui-native-drag-and-drop` design D3): the
    // panel's flag decides whether this tree is a source at all, so the
    // Playlists screen paints the same level and arms none.
    let drag_source = use_enqueue_source(drag, Arc::clone(&rows), &tree.sink);
    let pick = painted_pick(frame, &state);
    let source = TreeSource::new(
        id.clone(),
        Arc::clone(&rows),
        frame.notice.clone(),
        pick.clone(),
        lettered,
        Arc::clone(&open),
        tree.sink.clone(),
        drag_source,
    );

    // The three DOM reports (design D11): the measured viewport, the native
    // offset, and the rows in view.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    let selected = state.selected.clone();
    let on_measure = Callback::new(move |(width, height): (f32, f32)| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            &measure_layout,
            selected.as_ref(),
            width,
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
    // The rail's scope (`tree-accordion-library-roots` design D7): a tree that
    // paints collection rows shows the rail only while the first row in view
    // belongs to an open collection, and its letters cover that collection's rows
    // alone. A tree with no collection row keeps the rail it paints today.
    let entries = rail_region(&rows, &open, &cached.layout, states.scroll(&id).scroll_top)
        .and_then(|scoped| {
            frame.letters.as_ref().map(|letters| {
                rail_entries(scoped, letters, frame.header.layout.unwrap_or_default())
            })
        });
    // Whether the rail paints: the scroller's padding and the band's span follow
    // this fact rather than the frame's letters, so the rows keep a rail's edge
    // only while the rail is beside them. The tree's rows are laid out by role, so
    // the padding moves no row and no scroll offset with it.
    let railed = entries.as_ref().is_some_and(|entries| !entries.is_empty());
    let wiring = ViewportWiring {
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        viewport: use_signal(ListBox::default),
        padding: if railed { RAIL_PADDING } else { SHELL_PADDING },
        on_measure,
        on_scroll,
        report_rows_in_view: reports_art,
    };

    // The rail (design D6): a name-sorted tree's letters, each anchored on its
    // first painted row; a press scrolls that row into view.
    let rail = entries.map(|entries| {
        let jump_states = states.clone();
        let jump_id = id.clone();
        let jump_rows = Arc::clone(&rows);
        let jump_layout = cached.layout.clone();
        let jump_open = Arc::clone(&open);
        let jump = Callback::new(move |key: GuiRowKey| {
            // The band covers the viewport's first rows (design D3), so the jump
            // asks for the offset above the height it covers there and its target
            // lands below it.
            let band = pinned_band_height(&jump_rows, &jump_open, &jump_layout, &key);
            jump_states.reveal(&jump_id, &jump_rows, &jump_layout, &key, band);
        });
        rsx! {
            LibraryLetterRail {
                letters: entries,
                jump,
            }
        }
    });

    // The pinned band (design D3): the open path the viewport has scrolled past,
    // painted at the viewport's top. It is no part of the scroller, so it takes
    // no layout space and the list's scroll range stays the rows' own.
    let band = pinned_band(&BandWiring {
        rows: &rows,
        layout: &cached.layout,
        open: open.as_ref(),
        heights,
        scroll: states.scroll(&id),
        total,
        store: states.store(&id),
        sender: tree.sink.sender(),
        pick,
        rail: if railed { RAIL_WIDTH_PX } else { 0.0 },
    });

    // The base or the rail, inside the row that holds both, with the band over
    // the viewport's column.
    let shell = rsx! {
        div {
            class: "flex min-h-0 flex-1",
            style: "position: relative; overflow: hidden;",
            {list_viewport(&wiring)}
            {rail}
            {band}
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
