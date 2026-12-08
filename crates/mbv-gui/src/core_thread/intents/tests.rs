//! The Queue reorder act's index contract (design D7): a drop before or after
//! an anchor row sends the move index that places the dragged slot there,
//! counted after the dragged slot leaves the list, whether the drag goes down
//! the list or up it.

use super::queue_reorder;
use crate::bridge::frame::queue::queue_row_key;
use crate::bridge::intent::GuiRowAnchor;
use mbv_queue::QueueSlotId;
use mbv_surfaces::queue::QueueSurface;
use mbv_ui_model::media_list::{MediaKind, MediaListRow, MediaSemanticState};
use mbv_ui_msg::{Msg, QueueRequest};
use rstest::rstest;

/// One item row for `slot`.
fn item_row(slot: u64) -> MediaListRow<QueueSlotId> {
    MediaListRow::Item {
        target: QueueSlotId::from_raw(slot),
        primary: format!("Item {slot}"),
        secondary: None,
        trailing: None,
        duration: None,
        kind: MediaKind::Media,
        semantic_state: MediaSemanticState::Ordinary,
    }
}

/// A Queue Surface holding the rows named by `slots`, in order.
fn queue_of(slots: &[u64]) -> QueueSurface {
    let mut surface = QueueSurface::new();
    surface
        .list_mut()
        .set_content(slots.iter().copied().map(item_row).collect());
    surface
}

/// The move index a drop sends: the pre-move insertion point shifts one place
/// left when the dragged row sat above it, so the down cases and the up cases
/// name the index that puts the row just before or after its anchor.
#[rstest]
#[case::down_before(1, 3, true, 1)]
#[case::down_after(1, 3, false, 2)]
#[case::up_before(4, 2, true, 1)]
#[case::up_after(4, 2, false, 2)]
fn a_reorder_sends_the_drop_index(
    #[case] dragged: u64,
    #[case] anchor: u64,
    #[case] before: bool,
    #[case] to_index: usize,
) {
    let mut queue = queue_of(&[1, 2, 3, 4]);
    let anchor_key = queue_row_key(QueueSlotId::from_raw(anchor));
    let anchor = if before {
        GuiRowAnchor::Before(anchor_key)
    } else {
        GuiRowAnchor::After(anchor_key)
    };
    let dragged = QueueSlotId::from_raw(dragged);
    let msg = queue_reorder(&mut queue, &[queue_row_key(dragged)], &anchor);
    assert_eq!(
        msg,
        Some(Msg::Queue(QueueRequest::MoveToIndex {
            link: queue.link(),
            slot_id: dragged,
            to_index,
        }))
    );
}
