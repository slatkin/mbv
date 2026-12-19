//! The header press rule of a pinned window (design D3 of
//! `gui-pinned-mini-browse`): the view and the Queue view's pick the press
//! leaves behind.

use super::super::state::{PinnedView, pinned_header_press};
use crate::window::app::views::MiniView;
use crate::window::components::library_top_bar::HeaderPress;

/// Contract (spec gui-pin-window, *The header browses in place in the Queue
/// view* and *The active tab closes the Full view*; design D3): in the Queue
/// view a destination press browses in place and a second press on the browsed
/// destination, or the Queue row, shows the Queue; in the Full view a press on
/// the active destination closes the view and any other keeps it, either way on
/// the pick it held.
#[rstest::rstest]
#[case::a_second_press_on_the_browsed_destination_shows_the_queue(
    PinnedView::Queue,
    MiniView::Library,
    HeaderPress::Destination(3),
    true,
    (PinnedView::Queue, MiniView::Queue)
)]
#[case::a_destination_press_while_the_queue_shows_browses_in_place(
    PinnedView::Queue,
    MiniView::Queue,
    HeaderPress::Destination(3),
    true,
    (PinnedView::Queue, MiniView::Library)
)]
#[case::the_playlists_icon_browses_in_place(
    PinnedView::Queue,
    MiniView::Queue,
    HeaderPress::Playlists { screen_shows: false },
    false,
    (PinnedView::Queue, MiniView::Library)
)]
#[case::a_second_playlists_press_shows_the_queue(
    PinnedView::Queue,
    MiniView::Library,
    HeaderPress::Playlists { screen_shows: true },
    true,
    (PinnedView::Queue, MiniView::Queue)
)]
#[case::the_queue_row_shows_the_queue(
    PinnedView::Queue,
    MiniView::Library,
    HeaderPress::Queue,
    false,
    (PinnedView::Queue, MiniView::Queue)
)]
#[case::the_active_tab_closes_the_full_view(
    PinnedView::Full,
    MiniView::Library,
    HeaderPress::Destination(3),
    true,
    (PinnedView::Queue, MiniView::Library)
)]
#[case::another_tab_keeps_the_full_view(
    PinnedView::Full,
    MiniView::Queue,
    HeaderPress::Destination(3),
    false,
    (PinnedView::Full, MiniView::Queue)
)]
#[case::a_playlists_press_closing_its_screen_closes_the_full_view(
    PinnedView::Full,
    MiniView::Library,
    HeaderPress::Playlists { screen_shows: true },
    true,
    (PinnedView::Queue, MiniView::Library)
)]
#[case::the_queue_row_cannot_come_from_the_full_view(
    PinnedView::Full,
    MiniView::Library,
    HeaderPress::Queue,
    false,
    (PinnedView::Queue, MiniView::Queue)
)]
fn pinned_header_press_picks_the_view_and_the_pick(
    #[case] view: PinnedView,
    #[case] pick: MiniView,
    #[case] press: HeaderPress,
    #[case] already_active: bool,
    #[case] expected: (PinnedView, MiniView),
) {
    assert_eq!(
        pinned_header_press(view, pick, press, already_active),
        expected
    );
}
