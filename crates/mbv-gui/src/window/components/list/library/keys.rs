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
//! (`library-summary-panel` design D7), and this one map routes it too: its rows
//! answer the row keys on the item the pointer marks, through the panel's own
//! list id, and every list key its level turns no capability on for — the
//! movement keys and `/` — is the panel's, so nothing reaches the main list
//! behind it. Its carousel strip is the exception: the two bare arrows over the
//! strip's whole visible box are the strip's own steps, so the map leaves them
//! to the one Keyboard Router. The Mini browse paints no panel at all, so its
//! list is not the map's while it holds (design D9 of `gui-pinned-mini-browse`).

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiListFrame, GuiListId, GuiListShape, GuiRowActionId, GuiRowKey,
};
use crate::bridge::intent::{GuiHeroAct, GuiHeroIntent, GuiListAct, GuiListIntent};
use crate::bridge::keys::DomKey;
use crate::gui_core::GuiListLayout;
use crate::window::channel::CoreLink;
use crate::window::components::list::{ListCap, ListCaps};
use crate::window::input::{KeyOutcome, bare, list_move};
use crate::window::list_states::ListStates;
use crate::window::pointer_target::{PointerList, PointerTarget};

use super::source::{LETTERED_CAPS, PLAIN_CAPS};
use super::tree;

#[cfg(test)]
mod tests;

/// The list the pointer marks, `None` while it marks no list.
fn pointer_list(pointer: &PointerTarget) -> Option<&GuiListId> {
    match pointer.list.as_ref()? {
        PointerList::Neutral(id) => Some(id),
    }
}

/// The mechanics the list `id` turns on (design D2, D7), `None` while the
/// section paints no list with that identity: the shown list's own set, or the
/// summary panel's body, whose level turns no list key on. The Mini browse paints
/// no summary panel (design D9 of `gui-pinned-mini-browse`), so its list is not a
/// painted one while the fact holds.
fn painted_caps(
    section: &GuiLibrarySection,
    id: &GuiListId,
    mini_browse: bool,
) -> Option<ListCaps> {
    if &section.list.id == id {
        let caps = if section.list.letters.is_some() {
            LETTERED_CAPS
        } else {
            PLAIN_CAPS
        };
        return Some(ListCaps::new(caps));
    }
    if mini_browse {
        return None;
    }
    section
        .summary
        .as_ref()
        .is_some_and(|summary| &summary.id == id)
        .then(ListCaps::default)
}

/// Route one key over a Library list (design D7): the act or the scroll the
/// key raises, `None` while the key is not this map's.
///
/// `section` is the neutral section the window paints: the lists it paints —
/// the shown list and the destination's summary panel — and its Hero's
/// Workspace body. A frame that belongs to another list than the pointer's marks
/// no Library list of this map's, so the key falls through.
///
/// The answer is [`KeyOutcome::Handled`] whenever the map acts on the key, even
/// where no row answers it: a Library list consumes its own keys, so a playback
/// chord never runs from the list. A list key the marked list turns no
/// capability on for is consumed and acts on nothing, so a key the summary panel
/// has no use for never reaches the main list behind it.
///
/// `mini_browse` is the window's Mini browse fact (design D9 of
/// `gui-pinned-mini-browse`): while it holds the panel paints no summary panel,
/// so its list is not the map's and a key the pointer still marks it over falls
/// through rather than being consumed with no effect.
pub fn route_library_list_key(
    key: &DomKey,
    pointer: &PointerTarget,
    section: Option<&GuiLibrarySection>,
    states: &ListStates,
    link: &CoreLink,
    mini_browse: bool,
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
    // The mechanics of the list the pointer marks, among the lists the section
    // paints: the panel's body turns no list key on, so its keys stop here.
    let caps = painted_caps(section, id, mini_browse)?;
    // The shown list's frame, while the shown list is the marked one: the tree's
    // own writes and the Thumbnails grid are its facts alone.
    let frame = (&section.list.id == id).then_some(&section.list);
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
        if caps.has(ListCap::Scroll) {
            states.step_painted(id, mv);
        }
        return Some(KeyOutcome::Handled);
    }
    if key.key == "/" {
        if caps.has(ListCap::Filter) {
            states.open_filter(id);
        }
        return Some(KeyOutcome::Handled);
    }
    // A Thumbnails list's Left and Right do nothing (gui-library-first-layout
    // design D9): the layout's rows are tiles, and a tile opens and closes
    // nothing, so neither key is this map's. The key falls through to the core's
    // router unconsumed and sends no Toggle act, so nothing opens, closes, or
    // picks over the grid. A Compact, Large, or tree list keeps its acts.
    if frame.is_some_and(|frame| frame.header.layout == Some(GuiListLayout::Thumbnails))
        && matches!(key.key.as_str(), "ArrowLeft" | "ArrowRight")
    {
        return None;
    }
    // The summary panel's carousel strip: the two bare arrows are the strip's
    // steps while the pointer rests anywhere over its visible box, and the one
    // keyboard router owns them — the key's pointer target names the strip, so
    // it falls through here and the router resolves the step. Every other list
    // key over a card keeps this map's behaviour.
    if pointer.carousel.is_some() && matches!(key.key.as_str(), "ArrowLeft" | "ArrowRight") {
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
            if let Some(frame) = frame
                && frame.shape == GuiListShape::Tree
            {
                tree::key_activate(states, id, &row, frame, link);
            }
            GuiListAct::Activate(row)
        }),
        "a" => row.map(|row| GuiListAct::RowAction(row, GuiRowActionId::Enqueue)),
        // A tree's Right and Left open and close the node they name: the level
        // records the write (task 7.1), and the act goes to the core, whose
        // resolve maps the open to the destination's child load. A list that
        // turns no `Toggle` on has no node to open or close.
        "ArrowRight" | "ArrowLeft" => {
            if !caps.has(ListCap::Toggle) {
                return Some(KeyOutcome::Handled);
            }
            row.map(|row| {
                let open = key.key == "ArrowRight";
                if let Some(frame) = frame
                    && frame.shape == GuiListShape::Tree
                {
                    tree::key_toggle(states, id, &row, open, frame, link);
                }
                GuiListAct::Toggle(row, open)
            })
        }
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
