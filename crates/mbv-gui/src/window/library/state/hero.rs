//! The commands a surviving Hero's controls send (`gui-component-architecture`
//! tasks 6.4a, 6.4b): Home's, the plain Emby library's, the Favourites view's
//! (which share the plain library's), Audiobooks', and Podcasts' — every
//! destination whose list LIBRARY LIST paints while its own Hero still paints
//! (task 8.3, when HERO BASE takes them).
//!
//! Each Hero's Play and Add to queue send the destination's own command over the
//! item the carried detail names, so a Hero's controls and the list's own row
//! acts cannot drift. A command sends only while the destination's carried part
//! holds the window.

use dioxus_native::prelude::ReadableExt;

use crate::bridge::frame::library::GuiHomeRowIdFrame;
use crate::bridge::library::GuiLibraryCommand;

use super::super::parts::{library_audiobooks_list, library_emby_list, library_podcasts_list};
use super::LibraryState;

impl LibraryState {
    /// Play a Home row (design D12): Enter's play, and a double-click's. The
    /// Home Hero's own Play control sends the same command, so the two cannot
    /// drift.
    pub fn play_home_row(&self, row_id: GuiHomeRowIdFrame) {
        self.link
            .library(GuiLibraryCommand::HomePlay { row: row_id.into() });
    }

    /// Add a Home row to the queue's tail (design D12): `a` and the Hero's Add
    /// to queue.
    pub fn queue_home_row(&self, row_id: GuiHomeRowIdFrame) {
        self.link
            .library(GuiLibraryCommand::HomeQueue { row: row_id.into() });
    }

    /// The plain Emby library the destination's commands name, or `None` while
    /// another destination holds the window. The frame is the section's carried
    /// value; a caller copies only the index. The list paints through LIBRARY
    /// LIST (task 6.4b), whose resolver names the index itself, so only the
    /// surviving Hero's controls read this (task 8.3).
    fn emby_lib_idx(&self) -> Option<usize> {
        let list = self.sections.library_list.peek();
        library_emby_list(list.as_deref()).map(|emby| emby.lib_idx)
    }

    /// Play a plain Emby library row: the surviving Emby Hero's Play control
    /// (task 8.3), over the item's stable Service id. The list's own play sends
    /// the same command through its resolver.
    pub fn play_emby_row(&self, row_id: &str) {
        let Some(lib_idx) = self.emby_lib_idx() else {
            return;
        };
        self.link.library(GuiLibraryCommand::EmbyPlay {
            lib_idx,
            item_id: row_id.to_owned(),
        });
    }

    /// Add a plain Emby library row to the queue's tail: the surviving Emby
    /// Hero's Add to queue (task 8.3).
    pub fn queue_emby_row(&self, row_id: &str) {
        let Some(lib_idx) = self.emby_lib_idx() else {
            return;
        };
        self.link.library(GuiLibraryCommand::EmbyQueue {
            lib_idx,
            item_id: row_id.to_owned(),
        });
    }
}

impl LibraryState {
    /// The Audiobooks library the destination's commands name, or `None` while
    /// another destination holds the window. The list paints through LIBRARY
    /// LIST (task 6.4b), whose resolver names the index itself, so only the
    /// surviving Hero's controls read this (task 8.3).
    fn audiobooks_lib_idx(&self) -> Option<usize> {
        let list = self.sections.library_list.peek();
        library_audiobooks_list(list.as_deref()).map(|audiobooks| audiobooks.lib_idx)
    }

    /// Play a book: the surviving Audiobooks Hero's Play control (task 8.3).
    /// The Owner replaces the queue with the book at its saved position, through
    /// the shared play path's admission.
    pub fn play_audiobooks_row(&self, book_id: &str) {
        let Some(lib_idx) = self.audiobooks_lib_idx() else {
            return;
        };
        self.link.library(GuiLibraryCommand::AbsPlay {
            lib_idx,
            item_id: book_id.to_owned(),
        });
    }

    /// Add a book to the queue's tail: the surviving Audiobooks Hero's Add to
    /// queue (task 8.3).
    pub fn queue_audiobooks_row(&self, book_id: &str) {
        let Some(lib_idx) = self.audiobooks_lib_idx() else {
            return;
        };
        self.link.library(GuiLibraryCommand::AbsQueue {
            lib_idx,
            item_id: book_id.to_owned(),
        });
    }
}

impl LibraryState {
    /// The Podcasts library the destination's commands name, or `None` while
    /// another destination holds the window. The list paints through LIBRARY
    /// LIST (task 6.4b), whose resolver names the index itself, so only the
    /// surviving Hero's controls read this (task 8.3).
    fn podcasts_lib_idx(&self) -> Option<usize> {
        let list = self.sections.library_list.peek();
        library_podcasts_list(list.as_deref()).map(|podcasts| podcasts.lib_idx)
    }

    /// Play an episode: the surviving Podcasts Hero's Play control (task 8.3).
    /// The queue is replaced under the Audiobookshelf admission rule, through
    /// the shared play path.
    pub fn play_podcasts_row(&self, item_id: &str) {
        let Some(lib_idx) = self.podcasts_lib_idx() else {
            return;
        };
        self.link.library(GuiLibraryCommand::PodcastsPlay {
            lib_idx,
            item_id: item_id.to_owned(),
        });
    }

    /// Add an episode to the queue's tail: the surviving Podcasts Hero's Add to
    /// queue (task 8.3).
    pub fn queue_podcasts_row(&self, item_id: &str) {
        let Some(lib_idx) = self.podcasts_lib_idx() else {
            return;
        };
        self.link.library(GuiLibraryCommand::PodcastsQueue {
            lib_idx,
            item_id: item_id.to_owned(),
        });
    }
}
