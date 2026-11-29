//! The window's UI-reset fold (D14, the port of `reset.ts`): one frame's
//! `uiResetEpoch` folded into the window's presentation — the panel widths,
//! the Library interaction stores, the window's list map, and the Settings
//! interaction state, all on the same fact.
//!
//! The fold reads the `panel` section only: a read of the width store's own
//! `uiResetEpoch` signal would re-queue the effect forever, since every signal
//! write marks its subscribers, an equal value included.

use dioxus_native::prelude::ReadableExt;

use crate::window::library::reset::reset_library_interaction;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::Sections;
use crate::window::settings::state::SettingsState;

/// Fold one frame's `uiResetEpoch` into the width store (D14): the effect
/// body the root runs, shared with the headless test that proves it
/// settles.
#[must_use]
pub(super) fn note_panel_ui_reset(store: &mut PanelWidthsStore, sections: &Sections) -> bool {
    let panel = sections.panel.cloned();
    store.note_ui_reset_epoch(panel.ui_reset_epoch)
}

/// Fold one frame's `uiResetEpoch` into the window's presentation (D14): a
/// changed value resets the panel widths, the Library interaction stores, the
/// window's list map, and the Settings interaction state on the same fact.
pub(super) fn note_ui_reset(
    store: &mut PanelWidthsStore,
    sections: &Sections,
    library: &LibraryState,
    lists: &ListStates,
    settings: &SettingsState,
) {
    let reset = note_panel_ui_reset(store, sections);
    if reset {
        reset_library_interaction(library, lists);
        settings.reset_settings_ui();
    }
}
