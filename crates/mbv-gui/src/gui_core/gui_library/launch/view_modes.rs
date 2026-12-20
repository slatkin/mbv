//! Each destination's view mode in the launch file (change
//! `share-tree-accordion-and-view-modes` design D6): the launch file's
//! `view_modes`, one entry per destination the session switched, in the store's
//! order.
//!
//! A mode keys by the destination's stable identity, never a tab or a library
//! position, so it installs before any catalog lands and a mode of a
//! destination this session does not present stays in the store for the next
//! save.

use mbv_config::{GuiLaunchState, GuiLaunchViewMode};

use super::GuiCore;

impl GuiCore {
    /// The saved view modes, in the store's order. A mode of a destination this
    /// session does not present stays in the store, so an early save keeps it.
    pub(super) fn gui_launch_view_modes(&self) -> Vec<GuiLaunchViewMode> {
        self.gui
            .view_modes
            .iter()
            .map(|(destination, mode)| GuiLaunchViewMode {
                destination: destination.clone(),
                mode: mode.to_owned(),
            })
            .collect()
    }

    /// Apply the saved view modes by destination identity, before any catalog
    /// lands. The session's own mode wins, as every other restore's choice
    /// does. A saved key this build does not know installs as it was saved, so
    /// the store keeps it for a later build that knows it.
    pub(super) fn restore_gui_launch_view_modes(&mut self, state: &GuiLaunchState) {
        for saved in &state.view_modes {
            if self.gui.view_modes.get(&saved.destination).is_none() {
                self.gui
                    .view_modes
                    .set(saved.destination.clone(), &saved.mode);
            }
        }
    }
}
