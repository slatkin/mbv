//! The window's Mini browse fact (design D9 of `gui-pinned-mini-browse`): the
//! pinned Queue view's Library pick, with no covering screen, paints the Library
//! panel without its summary panel and leaves the panel's list to no key.

use super::super::state::{PinState, PinnedView, mini_browse};
use crate::window::app::views::MiniView;

/// The pinned state the cases read.
fn pinned(view: PinnedView, pick: MiniView) -> PinState {
    PinState::Pinned { view, pick }
}

/// Contract (spec gui-library-summary-panel, *The Mini browse paints no summary
/// panel*; design D9): the fact holds on the pinned Queue view's Library pick
/// with no covering screen, and nowhere else.
#[rstest::rstest]
#[case::the_pinned_library_pick_is_the_mini_browse(
    pinned(PinnedView::Queue, MiniView::Library),
    false,
    true
)]
#[case::the_pinned_queue_pick_is_no_mini_browse(
    pinned(PinnedView::Queue, MiniView::Queue),
    false,
    false
)]
#[case::the_pinned_full_view_is_no_mini_browse(
    pinned(PinnedView::Full, MiniView::Library),
    false,
    false
)]
#[case::a_covering_screen_over_the_pinned_library_pick_is_no_mini_browse(
    pinned(PinnedView::Queue, MiniView::Library),
    true,
    false
)]
#[case::an_unpinned_window_is_no_mini_browse(PinState::Unpinned, false, false)]
fn the_mini_browse_holds_on_the_pinned_library_pick_alone(
    #[case] state: PinState,
    #[case] screen_open: bool,
    #[case] expected: bool,
) {
    assert_eq!(mini_browse(state, screen_open), expected);
}
