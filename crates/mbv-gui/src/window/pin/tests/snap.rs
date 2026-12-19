//! The inner edge's pull between the pinned views (design D8 of
//! `gui-pinned-mini-browse`): a drag past a clamp's own limit by the pull snaps
//! to the other view, and a drag inside the limit resizes as usual.

use super::super::edge_handle::pinned_drag_snap;
use super::super::state::PinnedView;
use crate::window::resize::DraggedWidths;

/// The widths the drag starts from: the Queue column at its 400 px default, so
/// the Full view's minimum is 880 px and its pull ends at 832 px.
fn dragged() -> DraggedWidths {
    DraggedWidths {
        queue: Some(400.0),
        ..DraggedWidths::default()
    }
}

/// Contract (spec gui-pin-window, *The inner edge resizes the pinned window*;
/// design D8): a Queue drag inside the Queue panel's maximum resizes as usual
/// and snaps to the Full view past it by the pull; a Full drag above the Full
/// view's minimum resizes as usual and snaps to the Queue view below it by the
/// pull.
#[rstest::rstest]
#[case::queue_inside_the_clamp(PinnedView::Queue, 700.0, None)]
#[case::queue_past_the_pull(PinnedView::Queue, 900.0, Some(PinnedView::Full))]
#[case::full_above_the_minimum(PinnedView::Full, 900.0, None)]
#[case::full_below_the_pull(PinnedView::Full, 700.0, Some(PinnedView::Queue))]
fn the_pull_switches_the_view_past_the_clamp(
    #[case] view: PinnedView,
    #[case] pointer_width: f32,
    #[case] expected: Option<PinnedView>,
) {
    assert_eq!(pinned_drag_snap(view, pointer_width, &dragged()), expected);
}
