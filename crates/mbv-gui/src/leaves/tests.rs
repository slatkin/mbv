//! The leaf adapters' mapping contracts: each act a surface owns resolves to
//! the `Msg` the matching TUI pointer path emits, over the target the window
//! painted.

use super::{PaintedChoices, PlaybackLeaf, QueueLeaf, TransportAvailability};
use crate::bridge::intent::GuiPointerGesture;
use crate::bridge::layout::{QueuePlaybackTargetId, QueueTargetId, RegionTarget};
use mbv_queue::QueueSlotId;
use mbv_surfaces::queue::QueueSurface;
use mbv_ui_model::context_menu::ContextMenuTargets;
use mbv_ui_model::media_list::{MediaKind, MediaListRow, MediaSemanticState};
use mbv_ui_msg::{Msg, PlaybackRequest, ShellRequest};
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

/// A left press on the player menu's auto-hide entry runs the entry
/// through the select request, whose App-side effect applies the same
/// execution the menu's Enter applies and closes the menu with it
/// (gui-player-overlay-menu).
#[test]
fn a_press_on_the_player_menu_entry_selects_it() {
    let painted = PaintedChoices::default();
    let mut leaf = PlaybackLeaf::new(
        TransportAvailability {
            stop: false,
            previous: false,
            next: false,
        },
        &painted,
    );
    assert_eq!(
        leaf.act(
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::PlayerMenuEntry),
            GuiPointerGesture::Press,
        ),
        Some(Msg::Playback(PlaybackRequest::PlayerMenuSelect))
    );
}

/// Contract (spec `gui-client` "A queue row shows a Play control on
/// hover", design D6 of `gui-row-hover-actions`): a press on the row's
/// hover Play control selects the row and emits the double-click's
/// activation request for that slot, so the control and the double-click
/// run one path.
#[test]
fn a_press_on_a_row_play_control_activates_its_slot() {
    let mut surface = queue_of(&[1, 2, 3, 4]);
    let mut leaf = QueueLeaf::new(&mut surface);

    assert_eq!(
        leaf.act(
            RegionTarget::Queue(QueueTargetId::RowPlay(4)),
            GuiPointerGesture::Press,
        ),
        Some(Msg::Shell(Box::new(ShellRequest::QueueRowActivate {
            slot_id: Some(QueueSlotId::from_raw(4)),
        })))
    );
}

/// Contract (spec `gui-client` "A queue row shows a Play control on
/// hover", design D6 of `gui-row-hover-actions`): a double-click resolves
/// to an activation only on a row's own target, so the second press of a
/// pair on the row's chrome plays nothing a second time.
#[rstest]
#[case::row_play(QueueTargetId::RowPlay(1))]
#[case::filter(QueueTargetId::Filter)]
fn a_double_click_on_row_chrome_activates_nothing(#[case] target: QueueTargetId) {
    let mut surface = queue_of(&[1, 2]);
    let mut leaf = QueueLeaf::new(&mut surface);

    assert_eq!(
        leaf.act(RegionTarget::Queue(target), GuiPointerGesture::DoubleClick),
        None
    );
}

/// Contract (design D6 of `gui-row-hover-actions`): a right press on the row's
/// hover Play control is a right press on its row, so it opens that row's menu
/// as a right press on the rest of the row does.
#[test]
fn a_right_press_on_the_row_play_control_opens_its_row_menu() {
    let mut surface = queue_of(&[1, 2]);
    let mut leaf = QueueLeaf::new(&mut surface);

    assert_eq!(
        leaf.act(
            RegionTarget::Queue(QueueTargetId::RowPlay(2)),
            GuiPointerGesture::Context,
        ),
        Some(Msg::Shell(Box::new(ShellRequest::RowContextMenu(
            ContextMenuTargets::Queue(vec![QueueSlotId::from_raw(2)])
        ))))
    );
}
