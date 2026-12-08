//! The insertion anchor a dropping enqueue resolves before it sends anything
//! (`gui-native-drag-and-drop` design D12): the Queue list's drop names a slot,
//! and one resolution turns it into the owner slot the items enter ahead of.

use crate::app::App;
use mbv_ui_msg::QueueInsertAt;

/// The insert anchor names a slot the shown queue no longer holds: the queue
/// moved between the drop's paint and its dispatch, so the caller adds nothing
/// (design D12). The GUI Client reports "The queue changed; nothing was added";
/// the core only refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaleInsert;

impl App {
    /// Resolve the drop's `at` to the owner slot the enqueue enters ahead of
    /// (design D12), against the full order of the displayed queue
    /// (`displayed_queue`: the peer's queue, the shown resting Named queue, or
    /// the current queue's whole order, whichever rows the filter paints):
    /// `Tail` is the tail, `Before(s)` is `s`, and `After(s)` is the slot that
    /// follows `s` — the tail when `s` is last. A slot the displayed queue no
    /// longer holds is [`StaleInsert`].
    pub fn queue_insert_before(&self, at: QueueInsertAt) -> Result<Option<u64>, StaleInsert> {
        let queue = self.displayed_queue();
        match at {
            QueueInsertAt::Tail => Ok(None),
            QueueInsertAt::Before(slot) => {
                queue.slot_index(slot).ok_or(StaleInsert)?;
                Ok(Some(slot.raw()))
            }
            QueueInsertAt::After(slot) => {
                let index = queue.slot_index(slot).ok_or(StaleInsert)?;
                Ok(queue.slots().get(index + 1).map(|next| next.slot_id.raw()))
            }
        }
    }
}
