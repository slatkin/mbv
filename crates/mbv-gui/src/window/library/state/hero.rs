//! The commands a surviving Hero's controls send (`gui-component-architecture`
//! tasks 6.4a, 6.4b, 7.2): Home's, the plain Emby library's, the Favourites
//! view's (which share the plain library's), Audiobooks', Podcasts', and the
//! Music Hero's tracklist's — every destination whose list a level paints
//! while its own Hero still paints (task 8.3, when HERO BASE takes them).
//! The item commands a row act runs (`play_library_item` and its siblings)
//! live here too, because the keys and the hover controls they serve run the
//! same paths the Hero's controls do.
//!
//! Each Hero's Play and Add to queue send the destination's own command over the
//! item the carried detail names, so a Hero's controls and the list's own row
//! acts cannot drift. A command sends only while the destination's carried part
//! holds the window.

use dioxus_native::prelude::ReadableExt;

use crate::bridge::frame::library::{GuiHomeRowIdFrame, GuiMusicHeroSubjectFrame};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::GuiLibraryMenuRow;

use super::super::parts::{
    library_audiobooks_list, library_emby_list, library_music_detail, library_podcasts_list,
};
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

impl LibraryState {
    /// Play a track (`add-gui-library-panel`, the user's double-click contract;
    /// gui-music-artist-page design D6): the one entry the tracklist's
    /// double-click, the hover Play, and Enter share, so one gesture cannot
    /// drift from the other. While the carried Music detail's subject is the
    /// artist page, the command is `PlayArtistTrack` with the page's album ids
    /// in order — the sequence runs through the page's albums and does not stop
    /// at the end of the track's album. Otherwise it is the track's own stable
    /// id through the same play command Enter sends: the Owner's queue is
    /// replaced, and with the library playback policy's autoload on, the
    /// album's tracks replace it from the played track onward.
    pub fn play_library_track(&self, track_id: &str) {
        let detail = self.sections.library_detail.peek();
        let page = library_music_detail(detail.as_deref())
            .and_then(|detail| detail.hero.as_ref())
            .and_then(|hero| match &hero.subject {
                GuiMusicHeroSubjectFrame::Artist(page) => Some(page),
                GuiMusicHeroSubjectFrame::Album(_) => None,
            });
        if let Some(page) = page {
            self.link.library(GuiLibraryCommand::PlayArtistTrack {
                album_ids: page
                    .albums
                    .iter()
                    .map(|album| album.album_id.clone())
                    .collect(),
                track_id: track_id.to_owned(),
            });
            return;
        }
        self.play_library_item(track_id);
    }

    /// Play the item a row names (`add-gui-library-panel` design D2's Enter):
    /// the item's own stable id. A row's Enter, its double-click, and its hover
    /// Play all send it (gui-row-hover-actions design D4).
    pub fn play_library_item(&self, item_id: &str) {
        self.link.library(GuiLibraryCommand::Play {
            item_id: item_id.to_owned(),
        });
    }

    /// Add the item a row names to the queue (`add-gui-library-panel` design
    /// D2's `a`): the item's own stable id. A row's `a` and its hover Add both
    /// send it (gui-row-hover-actions design D4).
    pub fn queue_library_item(&self, item_id: &str) {
        self.link.library(GuiLibraryCommand::AddToQueue {
            item_id: item_id.to_owned(),
        });
    }

    /// Shuffle the row (gui-row-hover-actions design D4): the core runs the
    /// row's own right-click shuffle entry, so the hover Shuffle control and
    /// the menu entry cannot drift apart.
    pub fn shuffle_library_row(&self, row: GuiLibraryMenuRow) {
        self.link.library(GuiLibraryCommand::Shuffle { row });
    }
}
