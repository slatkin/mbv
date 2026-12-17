//! LIBRARY LIST's key map (design D4, D7, D8): the keys a Library list takes
//! over the row the pointer marks, turned into neutral acts, and the movement
//! keys it turns into a scroll.
//!
//! The map names no destination: it reads the list under the pointer — the
//! pointer marker's [`PointerList::Neutral`] token, which the level itself
//! writes — and sends a [`GuiListAct`] for that list through the core link. The
//! core resolves the act to the destination's own behaviour (design D7), so no
//! key here knows what a row's Enter means on any one Service.
//!
//! The acts it raises are the ones a list row offers a key today: Enter
//! activates the row — and over a tree's expandable row it is the row's
//! double-click, whose flip the level records through [`tree::key_activate`] —
//! `a` queues it, Right opens it, Left closes it, and `/` arms the list's
//! filter field. A row key the pointer does not mark raises
//! nothing, and a key while the filter field holds the keyboard is the field's
//! own (its DOM handlers run first), so the map stays out of the way. Over a
//! Thumbnails layout's tile row neither Right nor Left is the map's
//! (gui-library-first-layout design D9): a tile opens and closes nothing, so the
//! key falls through to the router unconsumed and nothing picks.
//!
//! The movement keys are the list's own: Up and Down step by the row at the
//! top edge, Page Up and Page Down by the viewport, and Home and End go to the
//! list's ends, exactly as every Library list scrolled before (design D3, D6).
//! The offset is the window's list state (design D11) and the rule is LIST
//! BASE's [`scroll_step`]; the level builds the painted rows the step measures
//! and reports no cursor, because a Library list paints none (the `gui-client`
//! spec), so nothing but the offset moves. A Thumbnails list needs no key of its
//! own for its grid: the row at the top edge is a tile row, so Down and Up step
//! by the whole tile row (gui-library-first-layout design D9).
//!
//! The tree's open fact is the TREE level's write (task 7.1): this map sends
//! the Toggle act — and, for a tree's frame, lets the level's machine record
//! the state through [`tree::key_toggle`] — so the level owns opening. The
//! level's write also reports the collection it leaves open to the core (change
//! `tree-accordion-library-roots` design D10), which is why the two tree writes
//! take the core link and the frame's collection rows.
//!
//! The destination's summary panel is a list of the panel's own
//! (`library-summary-panel` design D7): its rows answer Enter and `a` on the
//! item the pointer marks, through the panel's own list id, and the keys that
//! would act on the main list behind it answer nothing.

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiListFrame, GuiListId, GuiListShape, GuiRowActionId, GuiRowKey,
};
use crate::bridge::intent::{GuiHeroAct, GuiHeroIntent, GuiListAct, GuiListIntent};
use crate::bridge::keys::DomKey;
use crate::gui_core::GuiListLayout;
use crate::window::channel::CoreLink;
use crate::window::input::{KeyOutcome, bare, list_move};
use crate::window::list_states::ListStates;
use crate::window::pointer_target::{PointerList, PointerTarget};

use super::tree;

#[cfg(test)]
mod tests;

/// The list the pointer marks, `None` while it marks no list.
fn pointer_list(pointer: &PointerTarget) -> Option<&GuiListId> {
    match pointer.list.as_ref()? {
        PointerList::Neutral(id) => Some(id),
    }
}

/// Route one key over a Library list (design D7): the act or the scroll the
/// key raises, `None` while the key is not this map's.
///
/// `section` is the neutral section the window paints: its list, which the
/// movement keys measure, and its Hero's Workspace body. A frame that belongs
/// to another list than the pointer's marks no Library list of this map's, so
/// the key falls through.
///
/// The answer is [`KeyOutcome::Handled`] whenever the map acts on the key, even
/// where no row answers it: a Library list consumes its own keys, so a playback
/// chord never runs from the list.
pub fn route_library_list_key(
    key: &DomKey,
    pointer: &PointerTarget,
    section: Option<&GuiLibrarySection>,
    states: &ListStates,
    link: &CoreLink,
) -> Option<KeyOutcome> {
    let section = section?;
    let id = pointer_list(pointer)?;
    if !bare(key) {
        return None;
    }
    // The Hero's Workspace body (task 8.3): the body's list identity is the
    // pointer's marker, and its keys are this map's too.
    if let Some(body) = hero_body(section)
        && &body.id == id
        && let Some(outcome) = route_body_key(key, pointer, id, link)
    {
        return Some(outcome);
    }
    // The destination's summary panel (`library-summary-panel` design D7): its
    // rows are the main list's rows, so a row key acts on them the same way, on
    // the panel's own list identity.
    if section
        .summary
        .as_ref()
        .is_some_and(|summary| &summary.id == id)
        && let Some(outcome) = route_summary_key(key, pointer, id, link)
    {
        return Some(outcome);
    }
    let frame = &section.list;
    if &frame.id != id {
        return None;
    }
    let state = states.state(id);
    // The filter field takes the keyboard while it holds: its own DOM handlers
    // act on Enter and Esc, so the map leaves every key to it.
    if state.filter_open {
        return None;
    }
    if let Some(mv) = list_move(&key.key) {
        // A movement key measures against the rows the list last painted
        // (design D3, D5): the view publishes its layout once per revision, so
        // the key costs one store read and O(log n) geometry, and neither the
        // tree's walk nor a row build runs here.
        states.step_painted(id, mv);
        return Some(KeyOutcome::Handled);
    }
    if key.key == "/" {
        states.open_filter(id);
        return Some(KeyOutcome::Handled);
    }
    // A Thumbnails list's Left and Right do nothing (gui-library-first-layout
    // design D9): the layout's rows are tiles, and a tile opens and closes
    // nothing, so neither key is this map's. The key falls through to the core's
    // router unconsumed and sends no Toggle act, so nothing opens, closes, or
    // picks over the grid. A Compact, Large, or tree list keeps its acts.
    if frame.header.layout == Some(GuiListLayout::Thumbnails)
        && matches!(key.key.as_str(), "ArrowLeft" | "ArrowRight")
    {
        return None;
    }
    let row = pointer.row.as_deref().map(GuiRowKey::new);
    let act = match key.key.as_str() {
        // Enter on a tree row acts the row's double-click (design D4, D7): an
        // expandable row flips its open node, which the level records here the
        // way Right and Left record theirs, and the `Activate` act still goes
        // to the core, whose resolve owns the destination's behaviour — a leaf
        // plays, and a parent's resolve runs none where the flip is the whole
        // answer.
        "Enter" => row.map(|row| {
            if frame.shape == GuiListShape::Tree {
                tree::key_activate(states, id, &row, frame, link);
            }
            GuiListAct::Activate(row)
        }),
        "a" => row.map(|row| GuiListAct::RowAction(row, GuiRowActionId::Enqueue)),
        // A tree's Right and Left open and close the node they name: the level
        // records the write (task 7.1), and the act goes to the core, whose
        // resolve maps the open to the destination's child load.
        "ArrowRight" | "ArrowLeft" => row.map(|row| {
            let open = key.key == "ArrowRight";
            if frame.shape == GuiListShape::Tree {
                tree::key_toggle(states, id, &row, open, frame, link);
            }
            GuiListAct::Toggle(row, open)
        }),
        _ => return None,
    };
    if let Some(act) = act {
        link.list(GuiListIntent::new(id.clone(), act));
    }
    Some(KeyOutcome::Handled)
}
/// The Hero's body list (task 8.3): the shown Hero's body, or `None` while the
/// Hero paints none.
fn hero_body(section: &GuiLibrarySection) -> Option<&GuiListFrame> {
    section.hero.as_ref()?.body.list()
}

/// Route one key over the summary panel's list (design D7 of
/// `library-summary-panel`): Enter and `a` act on the item the pointer marks
/// through the panel's own identity, exactly as they act on a main-list row, and
/// the keys that would act on the list behind the panel answer nothing — the
/// panel keeps no cursor of its own, opens no filter, and has no node to open
/// or close, so the movement, `/`, and Left and Right keys are consumed where
/// they are and the main list never takes them. Every other key falls through to
/// the core, as the body's route leaves it.
fn route_summary_key(
    key: &DomKey,
    pointer: &PointerTarget,
    id: &GuiListId,
    link: &CoreLink,
) -> Option<KeyOutcome> {
    if list_move(&key.key).is_some() || matches!(key.key.as_str(), "/" | "ArrowLeft" | "ArrowRight")
    {
        return Some(KeyOutcome::Handled);
    }
    let row = pointer.row.as_deref().map(GuiRowKey::new);
    let act = match key.key.as_str() {
        "Enter" => row.map(GuiListAct::Activate),
        "a" => row.map(|row| GuiListAct::RowAction(row, GuiRowActionId::Enqueue)),
        _ => return None,
    };
    if let Some(act) = act {
        link.list(GuiListIntent::new(id.clone(), act));
    }
    Some(KeyOutcome::Handled)
}

/// Route one key over the Hero's body (design D7, task 8.3): Enter
/// and `a` act on the row the pointer marks through the Hero's own identity,
/// and the movement keys change nothing, because the body keeps no cursor.
/// Every other key falls through to the core, as the destination routes answer
/// it today.
fn route_body_key(
    key: &DomKey,
    pointer: &PointerTarget,
    id: &GuiListId,
    link: &CoreLink,
) -> Option<KeyOutcome> {
    if list_move(&key.key).is_some() {
        return Some(KeyOutcome::Handled);
    }
    let row = pointer.row.as_deref().map(GuiRowKey::new);
    let act = match key.key.as_str() {
        "Enter" => row.map(GuiListAct::Activate),
        "a" => row.map(|row| GuiListAct::RowAction(row, GuiRowActionId::Enqueue)),
        // The body keeps no cursor: any other key of the Library's answers
        // nothing, so it falls through to the destination route and the core.
        _ => return None,
    };
    if let Some(act) = act {
        link.hero(GuiHeroIntent {
            list: id.clone(),
            act: GuiHeroAct::Body(act),
        });
    }
    Some(KeyOutcome::Handled)
}
