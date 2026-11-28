//! The Feeds Hero's key routing (`add-gui-library-panel` design D3, D12, row
//! 11.1): the Library keys the Hero's entries Workspace takes
//! (`gui-component-architecture` task 6.4c). [`super::keys`] stays the panel's
//! one routing site and hands a Feeds key here after the window keys and the
//! open-field checks, so this module never installs a router.
//!
//! The entry list takes its own keys through LIBRARY LIST's one map (task 6.3),
//! which runs before the destination routes, so this module answers only while
//! the pointer marks the Workspace: Enter plays the entry it marks and `a`
//! queues it. The Workspace keeps no cursor, so no movement key moves a row, and
//! `n` is not a Library key, so it goes to the core's router.

use crate::bridge::keys::{DomKey, KeyTarget};
use crate::window::input::KeyOutcome;
use crate::window::pointer_target::{PointerList, PointerTarget};

use super::keys_shared::{core_target, is_list_and_hero_key};
use super::state::LibraryState;

/// Route a key to the Feeds Hero's entries Workspace (row 11.1; task 6.4c):
/// Enter plays the entry the pointer marks and `a` queues it, both through the
/// commands the Hero's own controls run. No movement key moves a row, because
/// the Workspace keeps no cursor; `n` goes to the core. A key the pointer does
/// not rest on the Workspace sends is the core's.
#[must_use]
pub fn route_feeds_panel_key(
    state: &LibraryState,
    key: &DomKey,
    pointer: &PointerTarget,
) -> KeyOutcome {
    let target = core_target(pointer);
    if pointer.list != Some(PointerList::Workspace) {
        return KeyOutcome::Core(target);
    }
    route_workspace_key(state, key, pointer, target)
}

/// The Workspace's keys (row 11.1).
fn route_workspace_key(
    state: &LibraryState,
    key: &DomKey,
    pointer: &PointerTarget,
    target: KeyTarget,
) -> KeyOutcome {
    match key.key.as_str() {
        "Enter" | "a" => {
            route_workspace_item_key(state, key, pointer);
            KeyOutcome::Handled
        }
        _ if is_list_and_hero_key(&key.key) => KeyOutcome::Handled,
        _ => KeyOutcome::Core(target),
    }
}

/// Run Enter or `a` against the Workspace entry the pointer marks (design D2):
/// the marker carries the entry's stable id, and a marker that names no painted
/// entry sends nothing.
fn route_workspace_item_key(state: &LibraryState, key: &DomKey, pointer: &PointerTarget) {
    let Some(entry) = pointer
        .row
        .as_deref()
        .and_then(|row| state.feeds_hero_row_at(row))
    else {
        return;
    };
    if key.key == "a" {
        state.queue_feeds_row(&entry.id);
        return;
    }
    state.play_feeds_row(&entry.id);
}
