//! The pinned window's navigation-rail pins in the launch file (change
//! `add-miniview-navigation-rail` design D5): the launch file's `rail_pins`, in
//! the store's order — the order the user pinned them.
//!
//! A pin keys by the Queue, the Playlists screen, or a destination's stable
//! identity, never a tab or a library position, so a pin of a library this
//! session does not present stays in the store and in the saved file, and
//! simply resolves to no section when the rail is built. The restore installs
//! the saved pins only while the session has not changed them, because the
//! catalog lands after the first restore and a later one must not undo an
//! unpin (`GuiRailPins::seed`).

use mbv_config::{GuiLaunchState, GuiRailPin};

use super::GuiCore;

impl GuiCore {
    /// The saved rail pins, in the store's order. A pin of a library this
    /// session does not present stays in the store, so an early save keeps it
    /// and the next launch that presents the library shows its section again.
    pub(super) fn gui_launch_rail_pins(&self) -> Vec<GuiRailPin> {
        self.gui.rail_pins.saved().to_vec()
    }

    /// Apply the saved rail pins in their order, before any catalog lands. The
    /// session's own pin change wins, so a later restore leaves an unpin
    /// unpinned, and a saved pin this launch's catalog does not present stays
    /// in the store for the next save.
    pub(super) fn restore_gui_launch_rail_pins(&mut self, state: &GuiLaunchState) {
        self.gui.rail_pins.seed(&state.rail_pins);
    }
}
