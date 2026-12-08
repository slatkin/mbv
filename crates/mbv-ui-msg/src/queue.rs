//! Queue-link request and intent types. Split from `msg.rs` (task 8.3) to
//! keep the central `Msg` file below the 800-line cap.
//!
//! The queue can be reordered by the Player between paint and dispatch, so
//! these types carry slot identity (or the focused link), not a snapshot
//! index.

use mbv_queue::QueueSlotId;

/// Queue requests carry slot identity, not a snapshot index. The queue can be
/// reordered by the Player between paint and dispatch.
#[derive(Debug, Clone, PartialEq)]
pub enum QueueRequest {
    Cursor {
        link: mbv_ui_model::playback::QueueLink,
        slot_id: QueueSlotId,
    },
    Play {
        link: mbv_ui_model::playback::QueueLink,
        slot_id: QueueSlotId,
    },
    Remove {
        link: mbv_ui_model::playback::QueueLink,
        slot_id: QueueSlotId,
    },
    /// Remove the selected queue slots, resolving each slot position when the
    /// shell executes the request because the queue may have changed since it
    /// was painted.
    RemoveSelection {
        link: mbv_ui_model::playback::QueueLink,
        slot_ids: Vec<QueueSlotId>,
    },
    Move {
        link: mbv_ui_model::playback::QueueLink,
        slot_id: QueueSlotId,
        direction: QueueMove,
    },
    MoveTo {
        link: mbv_ui_model::playback::QueueLink,
        slot_id: QueueSlotId,
        onto: QueueSlotId,
    },
    /// Move the slot to a resolved index: the row drag's drop
    /// (add-tauri-gui-client row 6.5). `to_index` is the slot's final queue
    /// index once the move applies, counted in the list with the slot
    /// removed — the index the Owner's slot move takes as its insert
    /// position. The slot is addressed by identity, so a queue reorder
    /// between the pointer's release and the dispatch cannot move a
    /// neighbour; the index is the drop the window painted.
    MoveToIndex {
        link: mbv_ui_model::playback::QueueLink,
        slot_id: QueueSlotId,
        to_index: usize,
    },
    /// Move the named slots, in the order given, to `at` in the queue on
    /// `link` (gui-native-drag-and-drop design D13). One request per group
    /// drop: the anchor and the run are resolved when the shell executes the
    /// request, because the queue may have changed since it was painted, and
    /// the Owner applies the whole run as one edit.
    MoveSlots {
        link: mbv_ui_model::playback::QueueLink,
        slot_ids: Vec<QueueSlotId>,
        at: QueueInsertAt,
    },
    Undo {
        link: mbv_ui_model::playback::QueueLink,
    },
    ResizeColumnLive(u16),
    ResizeColumnEnd(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueMove {
    Up,
    Down,
}

/// Where items or moved slots go in a queue (gui-native-drag-and-drop design
/// D12): at the tail, or directly before or after a slot the queue holds now.
///
/// The slot identity is the anchor the drop painted, so a reorder between
/// paint and dispatch cannot name a neighbour by a stale index. `Before(s)`
/// and `After(s)` both resolve to an insertion point; `After` is the slot
/// that follows `s`, and the tail when `s` is last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueInsertAt {
    Tail,
    Before(QueueSlotId),
    After(QueueSlotId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueIntent {
    Clear,
    Navigate {
        link: mbv_ui_model::playback::QueueLink,
        slot_id: QueueSlotId,
    },
    PlayNow,
    SavePlaylist,
    ResizeColumn(QueueColumnResize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueColumnResize {
    Narrower,
    Wider,
}
