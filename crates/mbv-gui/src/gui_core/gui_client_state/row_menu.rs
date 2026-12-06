//! The queue row menu's App-side open and entry activation (the
//! context-menu key and right-click, and the `ContextMenuSelect` request's
//! App-side effect, add-tauri-gui-client row 6.5).

use mbv_queue::QueueSlotId;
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
    /// the mark entry the row's own state picks, the go-to entry, Remove,
    /// and Clear queue — the mark and go-to entries only for a non-music
    /// Emby row, per the TUI queue menu's rules, and the go-to entry alone
    /// for a queued Subsonic track (change `add-subsonic-service`).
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
                    "Mark unwatched",
                    ContextAction::MarkUnplayed(item.id.clone()),
                )
            } else {
                ("Mark watched", ContextAction::MarkPlayed(item.id.clone()))
            };
            entries.push(ContextMenuEntry {
                label,
                action: Some(action),
                key_hint: Some("w"),
            });
            entries.push(ContextMenuEntry {
                label: "Go to episode",
                action: Some(ContextAction::GoToLibrary(
                    item.id.clone(),
                    item.item_type.clone(),
                )),
                key_hint: Some("g"),
            });
        }
        // A queued Subsonic track is no Emby row, so it takes its own go-to
        // entry (change `add-subsonic-service`, design D13): the item names its
        // own folder, album, and track, so the landing resolves with no
        // request.
        if let Some(mbv_queue::QueueItem::Subsonic(track)) =
            self.app.displayed_queue().item_at(index)
        {
            entries.push(ContextMenuEntry {
                label: "Go to Library",
                action: Some(ContextAction::SubsonicGoToLibrary {
                    library_id: track.library_id.clone(),
                    group_id: track.group_id.clone(),
                    album_id: track.album_id.clone(),
                    track_id: track.track_id.clone(),
                }),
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
