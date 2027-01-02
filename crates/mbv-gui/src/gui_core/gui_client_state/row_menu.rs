//! The queue row menu's App-side open and entry activation (the
//! context-menu key and right-click, and the `ContextMenuSelect` request's
//! App-side effect, add-tauri-gui-client row 6.5).

use mbv_queue::{QueueItem, QueueSlotId};
use mbv_ui_model::context_menu::{ContextAction, ContextMenuEntry};

use super::overlay::{GuiOverlay, GuiRowMenu};
use crate::gui_core::GuiCore;
use mbv_client_core::App;

impl GuiCore {
    /// Open the GUI Client's row menu over a queue row. `targets` are the
    /// rows the opening gesture resolved — the queue surface's context-menu
    /// key or right-click, which name one row (the first of a marked
    /// selection). A multi-selection takes the shared selection menu the
    /// TUI's right-click builds (its bulk `Remove` names every marked
    /// slot); a single row takes the canvas's per-row entries: Play now,
    /// the mark entry the row's own state picks, the `Find in Library` entry,
    /// Shuffle, Remove, and Clear queue — the mark entry only for a non-music
    /// Emby row, per the TUI queue menu's rules, and `Find in Library` for
    /// every library-backed row, which omits it on a Twitch row
    /// (change `item-library-navigation`).
    pub(crate) fn open_gui_row_menu(&mut self, targets: &[QueueSlotId]) {
        if targets.len() > 1 {
            let Some(menu) = self.app.build_queue_selection_menu(targets) else {
                return;
            };
            self.gui.overlay = Some(GuiOverlay::RowMenu(GuiRowMenu {
                anchor_slot: targets[0],
                cursor: 0,
                pending_delete: false,
                entries: menu.entries,
            }));
            return;
        }
        let Some(slot) = targets.first().copied() else {
            return;
        };
        let Some(index) = self.app.displayed_queue().slot_index(slot) else {
            return;
        };
        let item = self.app.displayed_queue().emby_item_at(index);
        let mut entries = Vec::with_capacity(5);
        entries.push(ContextMenuEntry {
            label: "Play now",
            action: Some(ContextAction::PlayQueue(index)),
            key_hint: Some("Enter"),
        });
        if let Some(item) = item
            && !item.is_music()
        {
            let (label, action) = if App::context_menu_play_state(item) {
                (
                    "Mark unplayed",
                    ContextAction::MarkUnplayed(item.id.clone()),
                )
            } else {
                ("Mark played", ContextAction::MarkPlayed(item.id.clone()))
            };
            entries.push(ContextMenuEntry {
                label,
                action: Some(action),
                key_hint: Some("w"),
            });
        }
        // Every library-backed queue item (Emby including music, Subsonic,
        // Filesystem, Audiobookshelf books/podcasts, and Feeds) offers "Find in
        // Library".
        if let Some(queue_item) = self.app.displayed_queue().item_at(index)
            && let Some(request) =
                mbv_ui_model::context_menu::FindInLibraryRequest::from_queue_item(queue_item)
        {
            entries.push(ContextMenuEntry {
                label: "Find in Library",
                action: Some(ContextAction::FindInLibrary(request)),
                key_hint: Some("g"),
            });
        }
        // The Queue list Shuffle entry (queue-content-shuffle): the same
        // entry the TUI's Queue row menu offers, gated on the owner's
        // `queue-shuffle` ctrl capability. It reorders the existing queue
        // once and keeps the playing slot first; the shared action executor
        // sends the ctrl command and the next queue snapshot reports the
        // new order. It lists before the removals so the menu's destructive
        // tone still opens at the remove entry.
        if self.app.supports_queue_shuffle() {
            entries.push(ContextMenuEntry {
                label: "Shuffle",
                action: Some(ContextAction::ShuffleQueue),
                key_hint: None,
            });
        }
        entries.push(ContextMenuEntry {
            label: "Remove from queue",
            action: Some(ContextAction::RemoveFromQueue(index)),
            key_hint: Some("dd"),
        });
        // A local Filesystem track offers its disk Rename and Delete (change
        // `filesystem-item-rename-delete`, task 4.3, design D4 item 4): the
        // eligibility gate omits them for a remote/shared track, a disabled
        // Service, or a removed folder.
        if let Some(QueueItem::Filesystem(track)) = self.app.displayed_queue().item_at(index)
            && let Some(target) = self.app.filesystem_item_target_for_queue_item(track)
        {
            entries.push(ContextMenuEntry {
                label: "Rename file",
                action: Some(ContextAction::FilesystemRename(target.clone())),
                key_hint: None,
            });
            entries.push(ContextMenuEntry {
                label: "Delete file",
                action: Some(ContextAction::FilesystemDelete(vec![target])),
                key_hint: None,
            });
        }
        // The clear entry names the whole queue, not the row: the same
        // prompt the `c` chord raises (`App::request_clear_queue`). An
        // empty queue has nothing to clear, so the entry does not list.
        if self
            .app
            .queue_for_link(self.app.playing_queue_link())
            .total_queue_len()
            > 0
        {
            entries.push(ContextMenuEntry {
                label: "Clear queue",
                action: Some(ContextAction::ClearQueue),
                key_hint: Some("c"),
            });
        }
        self.gui.overlay = Some(GuiOverlay::RowMenu(GuiRowMenu {
            anchor_slot: slot,
            cursor: 0,
            pending_delete: false,
            entries,
        }));
    }

    /// Activate the open row menu's entry at `index` (the
    /// `ContextMenuSelect` request's App-side effect, add-tauri-gui-client row
    /// 6.5): the same execution the menu's Enter applies
    /// (`execute_gui_overlay_entry`), gated on the open overlay being the row
    /// menu — a stale entry press while another overlay or none holds the
    /// slot executes nothing. The menu's entries carry their resolved queue
    /// targets, so the index executes what the frame painted.
    pub(crate) fn select_gui_row_menu_entry(&mut self, index: usize) {
        if matches!(self.gui.overlay, Some(GuiOverlay::RowMenu(_))) {
            self.execute_gui_overlay_entry(index);
        }
    }
}
