//! The Audiobooks Hero's key routing (`add-gui-library-panel` design D3, D12,
//! row 9.1): the Library keys the Hero's chapter Workspace takes
//! (`gui-component-architecture` task 6.4b). [`super::keys`] stays the panel's
//! one routing site and hands an Audiobooks key here after the window keys and
//! the open-field checks, so this module never installs a router.
//!
//! The book list takes its own keys through LIBRARY LIST's one map (task 6.3),
//! which runs before the destination routes, so this module answers only while
//! the pointer marks the Workspace: Enter plays or seeks from the chapter the
//! pointer marks, `a` queues the selected book, and every other key is the
//! core's. The Workspace keeps no cursor, so no movement key moves a row.

use dioxus_native::prelude::ReadableExt;

use crate::bridge::keys::{DomKey, KeyTarget};
use crate::window::input::KeyOutcome;
use crate::window::pointer_target::{PointerList, PointerTarget};

use super::audiobooks_workspace::{abs_chapter_at, play_abs_chapter, queue_abs_book};
use super::keys_shared::{core_target, is_list_and_hero_key};
use super::parts::{library_audiobooks_detail, library_audiobooks_list};
use super::state::LibraryState;

/// Route a key to the Audiobooks Hero's chapter Workspace (row 9.1; task
/// 6.4b): Enter plays or seeks from the chapter the pointer marks, and `a`
/// queues the selected book. No movement key moves a row, because the Workspace
/// keeps no cursor; `n` goes to the core. A key the pointer does not rest on the
/// Workspace sends is the core's.
#[must_use]
pub fn route_audiobooks_panel_key(
    state: &LibraryState,
    key: &DomKey,
    pointer: &PointerTarget,
) -> KeyOutcome {
    let target = core_target(pointer);
    if pointer.list != Some(PointerList::Workspace) {
        return KeyOutcome::Core(target);
    }
    let Some(lib_idx) = audiobooks_lib_idx(state) else {
        return KeyOutcome::Core(target);
    };
    route_workspace_key(state, key, lib_idx, pointer, target)
}

/// The Audiobooks library index the Hero's commands name, or `None` while
/// another destination holds the window.
fn audiobooks_lib_idx(state: &LibraryState) -> Option<usize> {
    let list = state.sections.library_list.peek();
    library_audiobooks_list(list.as_deref()).map(|audiobooks| audiobooks.lib_idx)
}

/// The Workspace's keys (row 9.1).
fn route_workspace_key(
    state: &LibraryState,
    key: &DomKey,
    lib_idx: usize,
    pointer: &PointerTarget,
    target: KeyTarget,
) -> KeyOutcome {
    let detail_section = state.sections.library_detail.peek();
    let Some(detail) = library_audiobooks_detail(detail_section.as_deref()) else {
        return KeyOutcome::Core(target);
    };
    match key.key.as_str() {
        "Enter" => {
            let chapter = pointer
                .row
                .as_deref()
                .and_then(|row| abs_chapter_at(detail, row))
                .map(|row| row.chapter);
            if let Some(chapter) = chapter {
                play_abs_chapter(state, lib_idx, detail, chapter);
            }
            KeyOutcome::Handled
        }
        "a" => {
            queue_abs_book(state, lib_idx, detail);
            KeyOutcome::Handled
        }
        _ if is_list_and_hero_key(&key.key) => KeyOutcome::Handled,
        _ => KeyOutcome::Core(target),
    }
}
