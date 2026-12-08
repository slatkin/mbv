//! The Queue group move (`gui-native-drag-and-drop` design D13): one drop of
//! one or more rows becomes one slot-run move on the Player owner the shown
//! queue reaches, or the one-row fallback an owner without the capability
//! takes.
//!
//! The run and its anchor resolve against the order the shown queue view holds
//! when the drop dispatches, not the order it painted: the owner moves slots by
//! identity, and a slot the view no longer holds is simply not carried.

use super::{App, QueueLink, QueueOpEdit, QueueTarget, ToastSeverity, UndoEntry};
use mbv_queue::{QueueSlotId, SlotRun};
use mbv_ui_msg::QueueInsertAt;

/// The refusal a drop of several rows flashes at an owner that moves one slot
/// at a time (`gui-drag-and-drop`, "A group move to an owner without group
/// moves is refused"): a group move's undo flashes it too, because an owner
/// without the capability drops the slot-run command.
pub(super) const NO_GROUP_MOVE_MESSAGE: &str = "This player cannot move several rows at once";

impl App {
    /// Move `slot_ids` to `at` as one owner edit (design D13). The slots the
    /// shown queue view holds move, in the order the view holds them; a drop
    /// that carries none of them, or that leaves the order as it is, sends
    /// nothing.
    ///
    /// A capable owner takes one `MoveSlots` for the whole run and one undo
    /// entry holding its inverse runs. An owner without `queue-move-slots`
    /// takes the one-row `MoveSlot` path when a single slot moves, and refuses
    /// a bigger run with a warning toast, because it moves one row at a time.
    pub(in crate::app) fn move_queue_slots(
        &mut self,
        link: QueueLink,
        slot_ids: &[QueueSlotId],
        at: QueueInsertAt,
    ) {
        // A peer entry outlives its peer by a frame: once no direct remote
        // queue exists, the request names a queue that is gone.
        if link == QueueLink::Peer && !self.has_direct_remote_queue() {
            return;
        }
        let target = self.queue_target(link);
        let Some(view) = self.view_for(target) else {
            return;
        };
        let order: Vec<QueueSlotId> = view.slots().iter().map(|slot| slot.slot_id).collect();
        let moved: Vec<QueueSlotId> = order
            .iter()
            .copied()
            .filter(|slot| slot_ids.contains(slot))
            .collect();
        if moved.is_empty() {
            return;
        }
        let before = match move_anchor(&order, &moved, at) {
            Anchor::Slot(before) => before,
            // The anchor names a slot the view no longer holds: the queue
            // changed between the drop's paint and its dispatch.
            Anchor::Stale => return,
        };
        let run = SlotRun {
            slots: moved.clone(),
            before,
        };
        let Ok(new_order) = mbv_queue::apply_slot_runs(&order, std::slice::from_ref(&run)) else {
            // The run names slots of this order, once each, and never anchors
            // on one, so the rule cannot refuse it; nothing is sent when it
            // does.
            return;
        };
        if new_order == order {
            return;
        }
        // The capability is the owner's that receives the edit, not the
        // active connection's: while a peer holds the active link, a `Local`
        // edit reaches the suspended home link, and the peer's answer says
        // nothing about it.
        if self
            .queue_owner_player(target.link)
            .supports_queue_move_slots()
        {
            let sent = self.send_slot_runs(target, std::slice::from_ref(&run));
            if sent != QueueOpEdit::NotApplied {
                self.record_undoable_queue_edit(UndoEntry::MoveRuns {
                    target,
                    runs: mbv_queue::inverse_slot_runs(&order, &moved),
                });
            }
            return;
        }
        if moved.len() > 1 {
            self.flash(NO_GROUP_MOVE_MESSAGE.to_string(), ToastSeverity::Warning);
            return;
        }
        // One row, one-slot owner: today's path, with the index the slot takes
        // once it is removed from the order (design D13 step 5).
        let (Some(from), Some(to)) = (
            order.iter().position(|slot| *slot == moved[0]),
            new_order.iter().position(|slot| *slot == moved[0]),
        ) else {
            return;
        };
        self.move_queue_item_to(target, from, to);
    }

    /// Send `runs` to `target`'s owner as one slot-run move (design D13 step 4,
    /// and the whole of a group move's undo).
    pub(super) fn send_slot_runs(&mut self, target: QueueTarget, runs: &[SlotRun]) -> QueueOpEdit {
        self.queue_op(
            target,
            mbv_remote_player::QueueOp::MoveSlots {
                runs: runs.iter().map(wire_run).collect(),
            },
        )
    }
}

/// A drop's resolved anchor: the slot the run lands before (`None` is the
/// tail), or a name the shown view no longer holds.
enum Anchor {
    Slot(Option<QueueSlotId>),
    Stale,
}

/// The anchor `at` resolves to in `order` for the `moved` slots (design D13
/// step 2): the run never anchors on a slot it moves, so `Before(s)` takes the
/// first slot at or after `s` that stays, `After(s)` the first slot after `s`
/// that stays, and `Tail` the tail — also when no such slot exists.
fn move_anchor(order: &[QueueSlotId], moved: &[QueueSlotId], at: QueueInsertAt) -> Anchor {
    let (anchor, after) = match at {
        QueueInsertAt::Tail => return Anchor::Slot(None),
        QueueInsertAt::Before(slot) => (slot, false),
        QueueInsertAt::After(slot) => (slot, true),
    };
    let Some(named) = order.iter().position(|slot| *slot == anchor) else {
        return Anchor::Stale;
    };
    // The slots that stay, in queue order: the run lands before one of them.
    let stays: Vec<QueueSlotId> = order
        .iter()
        .copied()
        .filter(|slot| !moved.contains(slot))
        .collect();
    let kept = order[..named]
        .iter()
        .filter(|slot| !moved.contains(slot))
        .count();
    // `After` steps past an anchor that stays; a moved anchor is already left
    // out of `stays`, so the slot at `kept` is the first one after it.
    let index = if after && !moved.contains(&anchor) {
        kept + 1
    } else {
        kept
    };
    Anchor::Slot(stays.get(index).copied())
}

/// One run on the wire: raw slot ids, and the raw anchor id or `None` for the
/// tail.
fn wire_run(run: &SlotRun) -> mbv_ctrl::UnifiedQueueSlotRun {
    mbv_ctrl::UnifiedQueueSlotRun {
        slot_ids: run
            .slots
            .iter()
            .copied()
            .map(mbv_ctrl::slot_id_to_u64)
            .collect(),
        before: run.before.map(mbv_ctrl::slot_id_to_u64),
    }
}
