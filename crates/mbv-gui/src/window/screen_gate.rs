//! The window's screen gates (task 9.4; `add-gui-library-panel` design D2,
//! step 1): the keys no Library step may answer, answered at the window level
//! before the Library router runs. The order is the design's: an open core
//! overlay or an armed prefix, the Queue filter's text entry, the Settings
//! screen, the Search field's keyboard hold, the Snapcast screen's own keys
//! (`add-snapcast-service` design D8), the Playlists screen, and a window that
//! carries no Library panel. `None` when none of them answers the key, so the
//! Library keys run.
//!
//! These gates name the window's screens and hold facts, never a Library
//! destination, so they live beside the window root and not in the Library
//! module. The section facts are the window's own section stores
//! (`gui-change-driven-sections` design D6), read through `peek` — a keydown
//! copies none of their values.

use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::keys::{DomKey, KeyTarget};
use crate::window::arrangement::GuiArrangement;
use crate::window::components::snapcast::{SnapcastControls, route_snapcast_key};
use crate::window::input::{KeyOutcome, bare};
use crate::window::library::keys::route_search_hold_key;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::sections::Sections;
use crate::window::settings::keys::route_settings_key;
use crate::window::settings::state::SettingsState;
use dioxus_native::prelude::*;

/// Route the key when a screen of the window, or a hold fact of it, answers the
/// key instead of the Library panel (design D2, step 1). `target` is the panel
/// the core answer names, resolved from the pointer by the caller, and `anchor`
/// is the window's pointer-anchored menu, which the Snapcast rows' Esc
/// closes with their own menu.
#[must_use]
pub(crate) fn route_screen_key(
    key: &DomKey,
    sections: &Sections,
    state: &LibraryState,
    settings: Option<&SettingsState>,
    snapcast: Option<&SnapcastControls>,
    lists: &ListStates,
    anchor: MenuAnchor,
    arrangement: GuiArrangement,
    target: KeyTarget,
) -> Option<KeyOutcome> {
    // (1) An open core overlay or an armed prefix keeps the keyboard with the
    // core: both are section facts, and the core's own router answers them.
    let overlay = sections.overlay.peek();
    if overlay.is_some() || sections.status.peek().prefix_armed {
        // The window-modal rename dialog (change
        // `filesystem-item-rename-delete`, design D5): its field takes every
        // key but a bare Escape as text, so native text editing works without
        // triggering the core's shortcuts. A bare Escape routes to the core,
        // whose overlay rule cancels the dialog even when the focus has left
        // the input.
        if matches!(&*overlay, Some(GuiOverlayFrame::RenameFilesystem { .. })) {
            if bare(key) && key.key == "Escape" {
                return Some(KeyOutcome::Core(target));
            }
            return Some(KeyOutcome::Text);
        }
        return Some(KeyOutcome::Core(target));
    }
    // The Queue filter's text entry is the core's, so while it holds the
    // keyboard every key is the core's to type (`text_entry_focused` in
    // `src/app/input/gui.rs`). It is the Queue's wherever the pointer is: the
    // keys the filter does not consume reach the Queue leaf (design D2).
    if sections.summary.peek().filter_active {
        return Some(KeyOutcome::Core(KeyTarget::Queue));
    }
    // The Settings screen takes every key the overlay step leaves while its
    // frame section is present (add-gui-settings-screen design D11): the
    // window paints the screen in place of the two panels then, so no Library
    // step runs. The Settings steps route ahead of the Library ones (row
    // 8.1); a harness that carries no Settings store answers the core.
    if let Some(frame) = sections.settings.peek().as_ref() {
        return Some(match settings {
            Some(settings) => route_settings_key(key, frame, settings, target),
            None => KeyOutcome::Core(target),
        });
    }
    // The Search field's keyboard hold runs before the Playlists gate: the
    // top bar's Search control paints above that screen too, so a focused
    // field types there instead of handing its keystrokes to the screen's keys
    // or the core's keybinds. Global search is disabled in Mini view.
    if arrangement != GuiArrangement::Mini
        && let Some(outcome) = route_search_hold_key(key, sections, state)
    {
        return Some(outcome);
    }
    // The Snapcast screen's rows take their own keys (design D8 of
    // `add-snapcast-service`, task 7.8): they are window-local and not
    // rebindable, and the screen paints in the Library panel's slot, so no
    // Library step runs under it. The screen's `None` answer is the core's key,
    // as the Playlists screen's is.
    if sections.snapcast.peek().screen_open
        && let Some(snapcast) = snapcast
    {
        let snapcast_frame = &*sections.snapcast.peek();
        return Some(
            route_snapcast_key(key, snapcast_frame, snapcast, lists, anchor)
                .unwrap_or(KeyOutcome::Core(target)),
        );
    }
    // The Playlists screen takes the keys of the rename draft its tree paints
    // (task 7.4, design D11): the FIELD's own handlers answer Enter and Esc,
    // and the router lets the rest type, as every open list field's keys run.
    // Every other key is the core's: the Library panel is not painted, so no
    // Library step runs.
    if let Some(frame) = sections.playlists.peek().as_ref() {
        // The screen paints its one tree, so only that list's field may hold
        // the keyboard: an entry the map kept for a list the screen no longer
        // paints takes no key.
        if lists.any_filter_open(std::slice::from_ref(&frame.id)) {
            return Some(KeyOutcome::Text);
        }
        return Some(KeyOutcome::Core(target));
    }
    // A missing Library section means no Library panel and no Library keys:
    // the core takes every one of them. The panel's presence is one fact for
    // the window and the router (design D2, D10): a missing Library section
    // takes no Library key, even while the window still holds the content of an
    // earlier frame. The section names the active destination's content
    // (design D12).
    if !LibraryState::library_shown(sections.library.peek().as_deref()) {
        return Some(KeyOutcome::Core(target));
    }
    None
}

#[cfg(test)]
mod tests;
