//! The command a row's hover Shuffle control runs (`gui-row-hover-actions`
//! design D4): the core runs the row's own right-click shuffle entry, so the
//! hover control and the menu entry cannot drift apart. The Hero controls'
//! play and queue commands are HERO BASE's neutral intents now
//! (`gui-component-architecture` task 8.3), resolved in the core.

use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::GuiLibraryMenuRow;

use super::LibraryState;

impl LibraryState {
    /// Shuffle the row (gui-row-hover-actions design D4): the core runs the
    /// row's own right-click shuffle entry, so the hover Shuffle control and
    /// the menu entry cannot drift apart.
    pub fn shuffle_library_row(&self, row: GuiLibraryMenuRow) {
        self.link.library(GuiLibraryCommand::Shuffle { row });
    }
}
