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
//! own (its DOM handlers run first), so the map stays out of the way.
//!
//! The movement keys are the list's own: Up and Down step by the row at the
//! top edge, Page Up and Page Down by the viewport, and Home and End go to the
//! list's ends, exactly as every Library list scrolled before (design D3, D6).
//! The offset is the window's list state (design D11) and the rule is LIST
//! BASE's [`scroll_step`]; the level builds the painted rows the step measures
//! and reports no cursor, because a Library list paints none (the `gui-client`
//! spec), so nothing but the offset moves.
//!
//! The tree's open fact is the TREE level's write (task 7.1): this map sends
//! the Toggle act — and, for a tree's frame, lets the level's machine record
//! the state through [`tree::key_toggle`] — so the level owns opening.

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiChoiceId, GuiChoiceKey, GuiListFrame, GuiListId, GuiListShape, GuiRowActionId, GuiRowKey,
};
use crate::bridge::intent::{GuiHeroAct, GuiHeroIntent, GuiListAct, GuiListIntent};
use crate::bridge::keys::DomKey;
use crate::window::channel::CoreLink;
use crate::window::components::list::viewport::ListMove;
use crate::window::input::KeyOutcome;
use crate::window::list_states::ListStates;
use crate::window::pointer_target::{PointerList, PointerTarget};

use super::heights::library_heights;
use super::rows::painted_rows;
use super::tree;

/// Whether a key carries no modifier.
fn bare(key: &DomKey) -> bool {
    !key.modifiers.ctrl_key && !key.meta_key && !key.modifiers.alt_key && !key.modifiers.shift_key
}

/// The list the pointer marks, `None` while it marks no Library list or one of
/// the old destination lists.
fn pointer_list(pointer: &PointerTarget) -> Option<&GuiListId> {
    match pointer.list.as_ref()? {
        PointerList::Neutral(id) => Some(id),
        PointerList::Music
        | PointerList::Home
        | PointerList::Shows
        | PointerList::Favourites
        | PointerList::Emby
        | PointerList::Audiobooks
        | PointerList::Podcasts
        | PointerList::Feeds
        | PointerList::Tracklist
        | PointerList::Workspace => None,
    }
}

/// The list movement a key names (design D3): the six keys every Library list
/// scrolls by.
fn list_move(key: &str) -> Option<ListMove> {
    match key {
        "ArrowUp" => Some(ListMove::Up),
        "ArrowDown" => Some(ListMove::Down),
        "PageUp" => Some(ListMove::PageUp),
        "PageDown" => Some(ListMove::PageDown),
        "Home" => Some(ListMove::Home),
        "End" => Some(ListMove::End),
        _ => None,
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
        && let Some(outcome) = route_body_key(key, pointer, body, id, link)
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
        // A tree's movement keys measure the rows its open nodes paint (design
        // D4): the level's walk, not the frame's flat narrow. A flat list's
        // rows are the frame's, narrowed by the filter.
        let rows = if frame.shape == GuiListShape::Tree {
            tree::key_rows(frame, &state)
        } else {
            painted_rows(frame, &state.filter)
        };
        states.step(id, &rows, library_heights(frame), mv);
        return Some(KeyOutcome::Handled);
    }
    if key.key == "/" {
        states.open_filter(id);
        return Some(KeyOutcome::Handled);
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
                tree::key_activate(frame, states, id, &row);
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
                tree::key_toggle(frame, states, id, &row, open);
            }
            GuiListAct::Toggle(row, open)
        }),
        _ => return None,
    };
    if let Some(act) = act {
        link.list(GuiListIntent {
            list: id.clone(),
            act,
        });
    }
    Some(KeyOutcome::Handled)
}
/// The Hero's Workspace body (task 8.3): the shown Hero's body list, or `None`
/// while the Hero paints none.
fn hero_body(section: &GuiLibrarySection) -> Option<&GuiListFrame> {
    match &section.hero.as_ref()?.body {
        crate::bridge::frame::hero::GuiHeroBodyFrame::Workspace(body) => Some(body),
        crate::bridge::frame::hero::GuiHeroBodyFrame::None => None,
    }
}

/// Route one key over the Hero's Workspace body (design D7, task 8.3): Enter
/// and `a` act on the row the pointer marks through the Hero's own identity,
/// Left and Right step the body's one radio choice — the Shows season — while
/// it carries one, and the movement keys change nothing, because the body
/// keeps no cursor. Every other key falls through to the core, as the
/// destination routes answer it today.
fn route_body_key(
    key: &DomKey,
    pointer: &PointerTarget,
    body: &GuiListFrame,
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
        "ArrowRight" | "ArrowLeft" => stepped_choice(body, key.key == "ArrowRight")
            .map(|(choice, entry)| GuiListAct::Choose(choice, entry)),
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

/// The body's one radio choice stepped to the checked entry's neighbour
/// (design D7): the choice's id and the neighbour entry's key. `None` while
/// the body carries no radio choice, the checked entry is the end the step
/// runs past, or the body carries none at all — the step clamps, as the
/// season step did.
fn stepped_choice(body: &GuiListFrame, next: bool) -> Option<(GuiChoiceId, GuiChoiceKey)> {
    let choice = body.header.choices.first()?;
    let at = choice.entries.iter().position(|entry| entry.checked)?;
    let neighbour = if next { at + 1 } else { at.checked_sub(1)? };
    let entry = choice.entries.get(neighbour)?;
    Some((choice.id.clone(), entry.key.clone()))
}
