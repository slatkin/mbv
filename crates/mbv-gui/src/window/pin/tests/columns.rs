//! The columns a pinned window paints (design D2 of `gui-pinned-mini-browse`):
//! the view and the Queue view's pick together decide them.

use super::super::state::{PinnedColumns, PinnedView, pinned_columns};
use crate::window::app::views::MiniView;

/// Contract (spec gui-pin-window, *The Mini browse shows a list in the Queue's
/// place*; design D2): the Queue view shows the Queue column on the Queue pick
/// and the Library column in its place on the Library pick; the Full view shows
/// both columns on either pick.
#[rstest::rstest]
#[case::queue_view_with_the_queue_pick_shows_the_queue_only(
    PinnedView::Queue,
    MiniView::Queue,
    PinnedColumns {
        queue: true,
        library: false
    }
)]
#[case::queue_view_with_the_library_pick_shows_the_library_in_its_place(
    PinnedView::Queue,
    MiniView::Library,
    PinnedColumns {
        queue: false,
        library: true
    }
)]
#[case::the_full_view_shows_both_columns_on_either_pick(
    PinnedView::Full,
    MiniView::Library,
    PinnedColumns {
        queue: true,
        library: true
    }
)]
fn pinned_columns_picks_by_view_and_pick(
    #[case] view: PinnedView,
    #[case] pick: MiniView,
    #[case] expected: PinnedColumns,
) {
    assert_eq!(pinned_columns(view, pick), expected);
}
