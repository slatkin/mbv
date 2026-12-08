//! The slot-run move rule: one queue edit that lands several slots, in the
//! order each run lists them, directly before an anchor slot or at the tail,
//! and the inverse runs that put them back for an undo.

use std::collections::HashSet;

use crate::ids::QueueSlotId;

/// One group of slots to move together. The run's slots land directly before
/// `before`, or at the tail when it names none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotRun {
    /// The slots the run moves, in the order they land.
    pub slots: Vec<QueueSlotId>,
    /// The slot the run lands before, or `None` for the tail.
    pub before: Option<QueueSlotId>,
}

/// Why [`apply_slot_runs`] refused a move whole: nothing moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotRunError {
    /// The move names a slot, as a moved slot or as an anchor, that the order
    /// does not hold.
    Missing(QueueSlotId),
    /// The move names this slot more than once, in two runs or inside one.
    Duplicate(QueueSlotId),
    /// A run anchors on this slot, and the same move also moves it.
    AnchorMoved(QueueSlotId),
}

impl std::fmt::Display for SlotRunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(slot) => {
                write!(f, "the move names slot {}, which is not here", slot.raw())
            }
            Self::Duplicate(slot) => {
                write!(f, "the move names slot {} more than once", slot.raw())
            }
            Self::AnchorMoved(slot) => write!(
                f,
                "the move anchors on slot {}, which it also moves",
                slot.raw()
            ),
        }
    }
}

impl std::error::Error for SlotRunError {}

/// Applies `runs` to `order` as one edit: each run's slots, in the order the
/// run lists them, land directly before the run's anchor, or at the tail when
/// it names none, and every other slot keeps its relative order.
///
/// The move is checked whole before anything moves, in three steps: every moved
/// slot and every anchor must be present, no slot may appear twice, and no
/// anchor may be a moved slot. A move that fails a step returns the matching
/// [`SlotRunError`]. A run that moves nothing inserts nothing.
pub fn apply_slot_runs(
    order: &[QueueSlotId],
    runs: &[SlotRun],
) -> Result<Vec<QueueSlotId>, SlotRunError> {
    let held: HashSet<QueueSlotId> = order.iter().copied().collect();
    for run in runs {
        for slot in run.slots.iter().chain(run.before.iter()) {
            if !held.contains(slot) {
                return Err(SlotRunError::Missing(*slot));
            }
        }
    }
    let mut moved = HashSet::new();
    for slot in runs.iter().flat_map(|run| &run.slots) {
        if !moved.insert(*slot) {
            return Err(SlotRunError::Duplicate(*slot));
        }
    }
    for run in runs {
        if let Some(anchor) = run.before.filter(|anchor| moved.contains(anchor)) {
            return Err(SlotRunError::AnchorMoved(anchor));
        }
    }

    let mut order: Vec<QueueSlotId> = order
        .iter()
        .copied()
        .filter(|slot| !moved.contains(slot))
        .collect();
    for run in runs {
        let at = run
            .before
            .and_then(|anchor| order.iter().position(|slot| *slot == anchor))
            .unwrap_or(order.len());
        let tail = order.split_off(at);
        order.extend(run.slots.iter().copied());
        order.extend(tail);
    }
    Ok(order)
}

/// The runs that put `moved` back where `old_order` held them: one run per
/// maximal group of moved slots in `old_order`, each anchored on the slot that
/// followed the group then, or on the tail when none followed it.
///
/// Every anchor is a slot that did not move, so the runs apply in any order and
/// [`apply_slot_runs`] on the moved order gives `old_order` back. A moved slot
/// that `old_order` does not hold contributes no run.
#[must_use]
pub fn inverse_slot_runs(old_order: &[QueueSlotId], moved: &[QueueSlotId]) -> Vec<SlotRun> {
    let moved: HashSet<QueueSlotId> = moved.iter().copied().collect();
    let mut runs = Vec::new();
    let mut index = 0;
    while index < old_order.len() {
        if !moved.contains(&old_order[index]) {
            index += 1;
            continue;
        }
        let mut slots = Vec::new();
        while index < old_order.len() && moved.contains(&old_order[index]) {
            slots.push(old_order[index]);
            index += 1;
        }
        let before = old_order[index..]
            .iter()
            .find(|slot| !moved.contains(*slot))
            .copied();
        runs.push(SlotRun { slots, before });
    }
    runs
}
