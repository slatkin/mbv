//! TREE's writes to the window's list state (design D1, D2, D4, D7, D11): the
//! expansion machine one toggle runs, the rows it moves (change
//! `tree-accordion-animated-toggles`), the one-shot scroll anchor an open arms,
//! the key toggles Enter and Left/Right record, the rename draft's cells, and the
//! act sink every row and header control sends through.
//!
//! The write is the level's, not the map's: `ListStates` holds the values, and
//! this module owns the rules read from them. Each act still goes to the core,
//! whose resolve owns the destination's behaviour; a write only answers the
//! open-collection report it owes it (change `tree-accordion-library-roots`
//! design D10) and the frame's open seed.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListFrame, GuiListId, GuiRowKey, GuiRowRole};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct, GuiListIntent};
use crate::window::channel::CoreLink;
use crate::window::components::list::viewport::{RowHeights, RowLayout, reset_scroll_top};
use crate::window::components::list::{ListRow, ListSink, RowMotion};
use crate::window::list_states::{ListState, ListStates, RenameDraft, SelectionSeed, TreeMotion};

use super::rows::{Collections, Parents, collections};
use super::{TreeExtra, narrowing};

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
/// The write also records the rows it moves (change
/// `tree-accordion-animated-toggles`): an open grows the children the row
/// reveals and shrinks its open siblings, above it or below it. A close shrinks its node's children, and the
/// chevron and `aria-expanded` follow the write at once. A write that changes
/// nothing records nothing, so a key the row already answers moves no row.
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
    let motion = toggle_motion(states, id, &held, &siblings, key, open).map(|motion| TreeMotion {
        anchor,
        alternate: held
            .motion
            .as_ref()
            .is_some_and(|running| !running.alternate),
        ..motion
    });
    let mut after = before.clone();
    states.update(id, |state| {
        state.seed_spent = true;
        state.selection_seed = SelectionSeed::Spent;
        if let Some(offset_in_view) = anchor {
            state.pending_anchor = Some((key.clone(), offset_in_view));
        }
        let opened_before = state.open.clone();
        let closed_before = state.filter_closed.clone();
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
        if state.open != opened_before || state.filter_closed != closed_before {
            state.motion = motion;
        }
        after = open_collection(collections, &state.open);
    });
    (before != after).then_some(GuiListAct::OpenCollection(after))
}

/// The rows one toggle moves (change `tree-accordion-animated-toggles`): an open
/// grows the row it reveals, and shrinks the open siblings the tree painted; a
/// close shrinks the row's own children. `None` on a toggle that opens a row
/// already open, which moves nothing.
fn toggle_motion(
    states: &ListStates,
    id: &GuiListId,
    held: &ListState,
    siblings: &[GuiRowKey],
    key: &GuiRowKey,
    open: bool,
) -> Option<TreeMotion> {
    if !open {
        return Some(TreeMotion {
            shrink: vec![key.clone()],
            ..TreeMotion::default()
        });
    }
    if states.painted_open(id, key) == Some(true) {
        return None;
    }
    Some(TreeMotion {
        grow: vec![key.clone()],
        shrink: siblings
            .iter()
            .filter(|sibling| held.open.contains(sibling))
            .filter(|sibling| states.painted_top(id, sibling).is_some())
            .cloned()
            .collect(),
        ..TreeMotion::default()
    })
}

/// The one-shot scroll anchor's other half (design D2): after the write rebuilt
/// the rows, the opened row sits at its new top, so the list scrolls to keep the
/// offset in view the write measured, held inside the new rows' range. The write
/// clears the anchor, so a later render settles nothing; `reset_scroll_top` and
/// `reveal` stay the only other scroll an act moves.
///
/// Rows shrinking out above the opened row would carry it down by their height,
/// so the record takes the part of that height the opened row does not itself
/// travel as its `shift`, which the list slides back from over the same span.
pub(in crate::window::components::list::library) fn settle_anchor(
    states: &ListStates,
    id: &GuiListId,
    rows: &[ListRow<GuiRowKey, TreeExtra>],
    layout: &RowLayout,
    heights: RowHeights,
) {
    let Some((key, offset_in_view)) = states.state(id).pending_anchor else {
        return;
    };
    if let Some(index) = rows.iter().position(|row| row.key == key)
        && let Some((top, _)) = layout.span(index)
    {
        states.set_scroll(id, layout.total(), top - offset_in_view);
        let leaving: f32 = rows[..index]
            .iter()
            .filter(|row| row.motion == RowMotion::Leave)
            .map(|row| heights.of(row))
            .sum();
        if leaving > 0.0 {
            let travel = offset_in_view - (top - states.scroll(id).scroll_top);
            states.update(id, |state| {
                if let Some(motion) = state.motion.as_mut() {
                    motion.shift = (leaving - travel).max(0.0);
                }
            });
        }
    }
    states.set_pending_anchor(id, None);
}

/// The toggle the shared key map records (design D1, D4, D7): the map's Right
/// and Left keys name the open state a row's key takes, and the level records the
/// write for a tree's frame. Only an expandable row the tree last painted opens
/// or closes, and the parent index it published names them. The write's
/// open-collection report goes to the core ahead of the act the map sends
/// (change `tree-accordion-library-roots` design D10).
pub(in crate::window::components::list::library) fn key_toggle(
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
pub(in crate::window::components::list::library) fn key_activate(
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
        // The remaining acts write no window list state here: a double-click, a
        // row menu, a hover control, a switch option, a rename draft, and a
        // header refresh are the core's to resolve; a reorder and a cross-list
        // drop are the drag session's; the open-collection report is this
        // match's answer, never its input; the tree paints no dropdown and no
        // List layout; and the rows-in-view and open-parent reports belong to
        // LIST BASE.
        GuiListAct::Activate(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::Menu(..)
        | GuiListAct::RowAction(..)
        | GuiListAct::RowChoice(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::Drop(..)
        | GuiListAct::Choose(..)
        | GuiListAct::Layout(_)
        | GuiListAct::SetMarks(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::Header(_) => None,
    }
}

/// The rename draft's cells (design D11): the field row the draft names paints
/// the input, and its writes keep the draft in the window's list state. The
/// commit sends the `Rename` act and closes the draft; a cancel closes it and
/// sends nothing.
pub(in crate::window::components::list::library) fn rename_cells(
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
pub(in crate::window::components::list::library) fn intent_sink(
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
