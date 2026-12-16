//! The feed home-video group view's rolling window (`IncomingWindow`): the
//! videos the age predicate includes, one window at a time.

use mbv_ui_model::feed::IncomingWindow;
use rstest::rstest;

/// One day in seconds: the unit the windows' durations count.
const DAY: i64 = 86_400;

/// The clock reading the predicate measures every case against.
const NOW: u64 = 1_800_000_000;

/// The predicate includes a video added exactly one window ago and excludes one
/// added a second earlier, and a future-dated added timestamp stays included
/// because the age saturates (change `homevideos-grouped-tree-view` design D3).
#[rstest]
#[case::just_inside_seven_days(IncomingWindow::Days7, 7 * DAY, true)]
#[case::just_outside_seven_days(IncomingWindow::Days7, 7 * DAY + 1, false)]
#[case::inside_fourteen_days(IncomingWindow::Days14, 10 * DAY, true)]
#[case::outside_fourteen_days(IncomingWindow::Days14, 15 * DAY, false)]
#[case::inside_thirty_days(IncomingWindow::Days30, 20 * DAY, true)]
#[case::outside_thirty_days(IncomingWindow::Days30, 31 * DAY, false)]
#[case::future_dated(IncomingWindow::Days7, -DAY, true)]
fn the_window_includes_the_ages_it_covers(
    #[case] window: IncomingWindow,
    #[case] age: i64,
    #[case] expected: bool,
) {
    // A positive age is how long ago the video was added; a negative one is a
    // future-dated server timestamp.
    let added = NOW.saturating_add_signed(-age);

    assert_eq!(window.is_within_window(NOW, added), expected);
}
