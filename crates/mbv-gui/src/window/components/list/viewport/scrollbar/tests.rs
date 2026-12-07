//! Headless tests of the list scrollbar's geometry: the thumb's length and top
//! edge from the list's painted height and scroll offset, the offset a press on
//! the track names, and the offset a drag leaves. Every rule here is range math
//! over the two sizes the store holds, so no test paints a track or drags a
//! pointer.

use rstest::rstest;

use super::{ScrollbarGeometry, ThumbDrag};
use crate::window::components::list::viewport::scroll::ListScroll;

/// A list in a `viewport` pixels high box, scrolled to `scroll_top`.
fn view(viewport: f32, scroll_top: f32) -> ListScroll {
    ListScroll {
        scroll_top,
        viewport_height: viewport,
        viewport_width: 0.0,
    }
}

/// Contract: a list whose content fits its viewport paints no scrollbar, and
/// a measured one that overflows paints one.
#[rstest]
#[case::fits(400.0, 400.0, 0.0, false)]
#[case::overflows(401.0, 400.0, 0.0, true)]
#[case::unmeasured(900.0, 0.0, 0.0, false)]
fn the_scrollbar_paints_only_over_overflowing_content(
    #[case] total: f32,
    #[case] viewport: f32,
    #[case] scroll_top: f32,
    #[case] painted: bool,
) {
    let geometry = ScrollbarGeometry::of(total, view(viewport, scroll_top));

    assert_eq!(geometry.is_some(), painted);
}

/// Contract: the thumb's length is the viewport's share of the content, held
/// at the least grabbable length and never past the track.
#[rstest]
#[case::proportional(1000.0, 500.0, 250.0)]
#[case::least(10_000.0, 500.0, 32.0)]
#[case::tiny_viewport(100.0, 20.0, 20.0)]
fn the_thumb_length_is_the_viewports_share_of_the_content(
    #[case] total: f32,
    #[case] viewport: f32,
    #[case] thumb: f32,
) {
    let geometry =
        ScrollbarGeometry::of(total, view(viewport, 0.0)).expect("the list overflows its viewport");

    assert_eq!(geometry.thumb_len(), thumb);
}

/// Contract: the thumb's top edge runs from the track's top at the list's first
/// row to the track's bottom at its last, in proportion to the scroll offset.
#[rstest]
#[case::top(0.0, 0.0)]
#[case::middle(250.0, 125.0)]
#[case::end(500.0, 250.0)]
fn the_thumb_top_follows_the_scroll_offset(#[case] scroll_top: f32, #[case] top: f32) {
    // A 1000 px list in a 500 px viewport: a 250 px thumb over 250 px of play,
    // and 500 px of range.
    let geometry = ScrollbarGeometry::of(1000.0, view(500.0, scroll_top))
        .expect("the list overflows its viewport");

    assert_eq!(geometry.thumb_top(), top);
}

/// Contract: a press beside the thumb puts the thumb's middle under the pointer,
/// held inside the list's range.
#[rstest]
#[case::top_edge(0.0, 0.0)]
#[case::middle(250.0, 250.0)]
#[case::bottom_edge(500.0, 500.0)]
#[case::past_the_end(900.0, 500.0)]
fn a_track_press_centres_the_thumb_under_the_pointer(#[case] y: f32, #[case] scroll_top: f32) {
    let geometry = ScrollbarGeometry::of(1000.0, view(500.0, 0.0)).expect("the list overflows");

    assert_eq!(geometry.jump_to(y), scroll_top);
}

/// Contract: a drag moves the list by the track distance the pointer covered,
/// scaled to content pixels and held inside the range.
#[rstest]
#[case::down(0.0, 100.0, 200.0)]
#[case::up(250.0, -100.0, 50.0)]
#[case::past_the_end(0.0, 900.0, 500.0)]
#[case::past_the_start(250.0, -900.0, 0.0)]
fn a_drag_scrolls_by_the_track_distance_the_pointer_covered(
    #[case] start_scroll: f32,
    #[case] dy: f32,
    #[case] scroll_top: f32,
) {
    let geometry =
        ScrollbarGeometry::of(1000.0, view(500.0, start_scroll)).expect("the list overflows");
    let drag = ThumbDrag::new(100.0, start_scroll, geometry);

    assert_eq!(drag.scroll_at(100.0 + dy), scroll_top);
}
