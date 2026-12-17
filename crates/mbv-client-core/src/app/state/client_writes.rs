//! The core state only one Client changes.
//!
//! A Client reaches no `App` field (change `split-tui-gui-clients`, design
//! D4/D4b rules 1 and 2). Each method here names the intent one Client runs —
//! the window Client, whose own core holds no mirror of the state — and keeps
//! the field, its guard, and its ordering in the core: the queue filter's
//! text-entry rules, the queue-rename hand-off it presents, the overlay
//! hand-off it drops on a reset, the row-art cache touch, and the
//! Audiobookshelf browse records its opens settle.

use crate::app::App;
use mbv_queue::NamedQueueId;
use mbv_ui_model::audiobookshelf_browse::PodcastDetailScope;

impl App {
    /// Close the queue filter's text entry and clear its text: Esc, or a
    /// Backspace that emptied it.
    pub fn close_queue_filter(&mut self) {
        self.queue_filter_active = false;
        self.queue_filter.clear();
    }

    /// Close the queue filter's text entry and keep its text: Enter, so the
    /// filter keeps narrowing the rows while the keyboard returns to the
    /// panel.
    pub fn finish_queue_filter_edit(&mut self) {
        self.queue_filter_active = false;
    }

    /// Append one typed character to the queue filter's text.
    pub fn push_queue_filter_char(&mut self, character: char) {
        self.queue_filter.push(character);
    }

    /// Drop the queue filter's last character. A Backspace on empty text
    /// closes the entry and clears it.
    pub fn pop_queue_filter_char(&mut self) {
        if self.queue_filter.pop().is_none() {
            self.close_queue_filter();
        }
    }

    /// Take the queue a new-queue request created and the rename draft its
    /// name opens with, if the core holds one for this Client.
    pub fn take_pending_queue_rename(&mut self) -> Option<(NamedQueueId, String)> {
        self.pending_queue_rename.take()
    }

    /// Drop the overlay request the core handed to its Client: a GUI reset
    /// discards the pending shell request with the open overlay.
    pub fn clear_pending_overlay(&mut self) {
        self.pending_overlay = None;
    }

    /// Mark the row-art cache entry stored under `key` as read, so the row
    /// cache evicts rows the Client still paints last.
    pub fn touch_row_image(&mut self, key: &str) {
        self.images.touch_row_image(key);
    }

    /// Clear the failure record a cancelled or retried podcast catalog load
    /// left on the browse state at `index`.
    pub fn clear_audiobookshelf_browse_error(&mut self, index: usize) {
        if let Some(state) = self.audiobookshelf_browse.get_mut(index) {
            state.error = None;
        }
    }

    /// Clear the failure record a cancelled or retried book catalog load left
    /// on the browse state at `index`.
    pub fn clear_audiobookshelf_book_error(&mut self, index: usize) {
        if let Some(state) = self.audiobookshelf_book_browse.get_mut(index) {
            state.error = None;
        }
    }

    /// Commit the podcast tree's open-group scope for the browse state at
    /// `index` (design D2 of `podcasts-grouped-tree-view`): `None` while every
    /// group is closed (zero per-show episode fetches), `AllShows` while the
    /// `Incoming` group is open, and `Show(id)` while that show's group is the
    /// only open one. The scope is a value the fan-out reads; committing it
    /// fetches nothing by itself.
    pub fn set_audiobookshelf_podcast_scope(&mut self, index: usize, scope: PodcastDetailScope) {
        if let Some(state) = self.audiobookshelf_browse.get_mut(index)
            && state.detail_scope != scope
        {
            state.detail_scope = scope;
        }
    }

    /// Clear the per-show episode fetch failures held for the browse state at
    /// `index` — one show's mark when `show_id` is `Some`, or every mark when
    /// it is `None` — so reopening the group retries the failed shows instead
    /// of keeping them empty for the session.
    pub fn clear_audiobookshelf_detail_failed(&mut self, index: usize, show_id: Option<&str>) {
        let Some(state) = self.audiobookshelf_browse.get_mut(index) else {
            return;
        };
        match show_id {
            Some(id) => {
                state.detail_failed_ids.remove(id);
            }
            None => state.detail_failed_ids.clear(),
        }
    }

    /// The retired pill seam: the podcast tree commits its open-group scope
    /// through [`App::set_audiobookshelf_podcast_scope`] instead. Kept for the
    /// mounted component's pill resolution until the tree replaces it: a show
    /// pill scopes the fan-out to that show, no pill to every listed show (a
    /// closed tree is unreachable from here).
    pub fn set_audiobookshelf_show_pill(&mut self, index: usize, show: Option<String>) {
        let scope = match show {
            Some(id) => PodcastDetailScope::Show(id),
            None => PodcastDetailScope::AllShows,
        };
        self.set_audiobookshelf_podcast_scope(index, scope);
    }
}
