//! The Snapcast section's measure (`SettingsSnapcast`'s pane width): the
//! section's one computed value, which the volume tracks and the header's
//! narrow drop read.

use super::pane_width;
use crate::bridge::layout::LayoutSize;

/// Contract: a Mini screen's content pane is the whole window, so the section
/// drops the sidebar from its measure; a two-pane screen subtracts it. Both
/// clamp to the content column's cap and least width.
#[rstest::rstest]
#[case::wide_with_sidebar(1300.0, false, 900.0)]
#[case::narrow_with_sidebar(800.0, false, 464.0)]
#[case::least_with_sidebar(500.0, false, 320.0)]
#[case::mini_full_width(800.0, true, 704.0)]
fn the_pane_width_drops_the_sidebar_in_mini_and_clamps(
    #[case] window_width: f32,
    #[case] mini: bool,
    #[case] expected: f32,
) {
    let window = LayoutSize {
        width: window_width,
        height: 600.0,
    };
    assert_eq!(pane_width(window, mini), expected);
}
