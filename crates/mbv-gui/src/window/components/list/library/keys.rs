//! LIBRARY LIST's key map (design D4, D7, D8): the keys a Library list takes
//! over the row the pointer marks, turned into neutral acts.
//!
//! The map names no destination: it reads the list under the pointer — the
//! pointer marker's [`PointerList::Neutral`] token, which the level itself
//! writes — and sends a [`GuiListAct`] for that list through the core link. The
//! core resolves the act to the destination's own behaviour (design D7), so no
//! key here knows what a row's Enter means on any one Service.
//!
//! The acts it raises are the ones a list row offers a key today: Enter
//! activates the row, `a` queues it, Right opens it, Left closes it, and `/`
//! arms the list's filter field. A row key the pointer does not mark raises
//! nothing, and a key while the filter field holds the keyboard is the field's
//! own (its DOM handlers run first), so the map stays out of the way.
//!
//! The tree's open fact is the TREE level's write (task 7.1): this map sends
//! the Toggle act and lets the level that owns opening record the state.

use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::bridge::keys::DomKey;
use crate::window::channel::CoreLink;
use crate::window::input::KeyOutcome;
use crate::window::list_states::ListStates;
use crate::window::pointer_target::{PointerList, PointerTarget};

/// Whether a key carries no modifier.
fn bare(key: &DomKey) -> bool {
    !key.modifiers.ctrl_key && !key.meta_key && !key.modifiers.alt_key && !key.modifiers.shift_key
}

/// The list the pointer marks, `None` while it marks no Library list or one of
/// the old destination lists.
fn pointer_list(pointer: &PointerTarget) -> Option<&crate::bridge::frame::list::GuiListId> {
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

/// Route one key over a Library list (design D7): the act the row the pointer
/// marks raises, `None` while the key is not this map's.
///
/// The answer is [`KeyOutcome::Handled`] whenever the map acts on the key, even
/// where no row answers it: a Library list consumes its own keys, so a playback
/// chord never runs from the list.
pub fn route_library_list_key(
    key: &DomKey,
    pointer: &PointerTarget,
    states: &ListStates,
    link: &CoreLink,
) -> Option<KeyOutcome> {
    let id = pointer_list(pointer)?;
    if !bare(key) {
        return None;
    }
    let state = states.state(id);
    // The filter field takes the keyboard while it holds: its own DOM handlers
    // act on Enter and Esc, so the map leaves every key to it.
    if state.filter_open {
        return None;
    }
    if key.key == "/" {
        states.open_filter(id);
        return Some(KeyOutcome::Handled);
    }
    let row = pointer.row.as_deref().map(GuiRowKey::new);
    let act = match key.key.as_str() {
        "Enter" => row.map(GuiListAct::Activate),
        "a" => row.map(|row| GuiListAct::RowAction(row, GuiRowActionId::Enqueue)),
        "ArrowRight" => row.map(|row| GuiListAct::Toggle(row, true)),
        "ArrowLeft" => row.map(|row| GuiListAct::Toggle(row, false)),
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
