//! The Feeds destination's window commands (`add-gui-library-panel` design
//! D12, row 11.1): the entry the Hero shows, and the play and queue commands
//! the Hero's controls and its entries Workspace run.
//!
//! The list paints through LIBRARY LIST (`gui-component-architecture` task
//! 6.4c), so its filter, scroll, hover, and rows are the window's list state
//! keyed by the list's own id (design D11), and its acts resolve in the core
//! (design D7). Nothing here mirrors a frame: a press sends the select command,
//! and the frame carries the choice back. A Client holds one feed tab, so no
//! library index rides the commands.

use dioxus_native::prelude::*;

use crate::bridge::frame::library::GuiEntryRowFrame;
use crate::bridge::library::GuiLibraryCommand;
use crate::window::library::parts::library_feeds_list;

use super::parts::library_feeds_detail;
use super::state::LibraryState;

impl LibraryState {
    /// The Hero's feed entry the pointer's marker names (design D1, D2): the
    /// Hero's list band paints the carried rows whose subscription is the
    /// selected feed's, and the marker carries the entry's id, so a stale or
    /// foreign id names no entry. `None` while the Hero paints no such entry.
    #[must_use]
    pub fn feeds_hero_row_at(&self, row_id: &str) -> Option<GuiEntryRowFrame> {
        let detail_section = self.sections.library_detail.peek();
        let parent = library_feeds_detail(detail_section.as_deref())?
            .hero
            .as_ref()?
            .parent
            .clone()?;
        let list_section = self.sections.library_list.peek();
        let rows = library_feeds_list(list_section.as_deref())?;
        rows.rows
            .iter()
            .find(|row| row.id == row_id && row.subtitle.as_deref() == Some(parent.as_str()))
            .cloned()
    }

    /// Select the row the id names (design D12): the Hero's Workspace table
    /// press and the list's select act name the entry's stable identity, so
    /// the command names a row, never a position.
    pub fn select_feeds_row_id(&self, row_id: &str) {
        self.link.library(GuiLibraryCommand::FeedsSelect {
            row: row_id.to_owned(),
        });
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.item_menu_open = false;
            ui.row_menu = None;
        });
    }

    /// Play an entry (design D12): the Hero's Play control, and Enter on the
    /// hovered Workspace row. The queue is replaced, as the TUI's feeds play
    /// replaces it. The row id is the entry's stable identity the frame
    /// carried.
    pub fn play_feeds_row(&self, item_id: &str) {
        self.link.library(GuiLibraryCommand::FeedsPlay {
            item_id: item_id.to_owned(),
        });
    }

    /// Add an entry to the queue's tail (design D12): the Hero's Add to queue,
    /// and `a` on the hovered Workspace row.
    pub fn queue_feeds_row(&self, item_id: &str) {
        self.link.library(GuiLibraryCommand::FeedsQueue {
            item_id: item_id.to_owned(),
        });
    }
}
