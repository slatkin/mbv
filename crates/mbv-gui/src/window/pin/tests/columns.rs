//! The columns a pinned window paints (design D2 of `gui-pinned-mini-browse`):
//! the view and the Queue view's pick together decide them, and the rail and
//! the Library panel's content narrow them.

use super::super::state::{PinnedColumns, PinnedView, pinned_columns};
use crate::window::app::views::MiniView;

/// Contract (spec gui-pin-window, *A pinned window has a Queue view and a Full
/// view*, *The Mini browse shows a list in the Queue's place*, and *A pinned
/// Queue view collapses to the rail*; design D2): the Queue view shows the
/// Queue column on the Queue pick and the Library column in its place on the
/// Library pick; the Full view shows both columns on either pick. The collapsed
/// rail and a Library pick with no content each show the Queue column alone, so
/// they keep separate cases: a regression of either rule leaves the other
/// green.
#[rstest::rstest]
#[case::queue_view_with_the_queue_pick_shows_the_queue_only(
    PinnedView::Queue,
    MiniView::Queue,
    false,
    true,
    PinnedColumns {
        queue: true,
        library: false
    }
)]
#[case::queue_view_with_the_library_pick_shows_the_library_in_its_place(
    PinnedView::Queue,
    MiniView::Library,
    false,
    true,
    PinnedColumns {
        queue: false,
        library: true
    }
)]
#[case::the_full_view_shows_both_columns_on_either_pick(
    PinnedView::Full,
    MiniView::Library,
    false,
    true,
    PinnedColumns {
        queue: true,
        library: true
    }
)]
// Code review of PR 1150, finding 1: the rail paints the Queue column whatever
// the pick, so the expand control keeps its window.
#[case::the_collapsed_rail_shows_the_queue_on_the_library_pick(
    PinnedView::Queue,
    MiniView::Library,
    true,
    true,
    PinnedColumns {
        queue: true,
        library: false
    }
)]
// Code review of PR 1150, finding 2: the Library column needs its content, so
// with none the Queue column shows instead of nothing.
#[case::a_library_pick_with_no_content_shows_the_queue(
    PinnedView::Queue,
    MiniView::Library,
    false,
    false,
    PinnedColumns {
        queue: true,
        library: false
    }
)]
fn pinned_columns_picks_by_view_and_pick(
    #[case] view: PinnedView,
    #[case] pick: MiniView,
    #[case] collapsed: bool,
    #[case] panel_shows: bool,
    #[case] expected: PinnedColumns,
) {
    assert_eq!(pinned_columns(view, pick, collapsed, panel_shows), expected);
}
