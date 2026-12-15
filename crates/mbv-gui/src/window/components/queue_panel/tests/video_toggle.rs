//! The Queue header's video-in-window toggle (design D5 of
//! `toggle-video-in-window`): the click-only control paints between the filter
//! and the Speaker control while the frame carries the fact, takes the accent
//! tone while video plays in the window, and is absent while the toggle has no
//! route to act on.

use blitz_dom::{Document as _, LocalName};
use rstest::rstest;

use super::harness::*;
use crate::bridge::frame::queue::GuiQueueSummary;

/// The filter control's accessible name: the marker the order assertion reads
/// its painted box by, because the filter's own attribute only paints while
/// the text entry is active.
const FILTER_LABEL: &str = "Filter queue";

/// The fixture's summary carrying `video_in_window` beside its own facts.
fn with_video_in_window(video_in_window: Option<bool>) -> GuiQueueSummary {
    GuiQueueSummary {
        video_in_window,
        ..summary()
    }
}

/// The trailing edge's painted slots, in paint order, by the marker each one
/// carries: the toggle's own, the Speaker control's anchor, and the filter
/// control's accessible name.
fn trail_slots(fixture: &Fixture) -> Vec<&'static str> {
    let dom = fixture.doc.inner();
    fixture
        .all("[data-bar-trail] > *")
        .into_iter()
        .filter_map(|id| {
            let node = dom.get_node(id)?;
            let marker = if node.attr(LocalName::from("data-video-in-window")).is_some() {
                "video"
            } else if node.attr(LocalName::from("data-speaker-anchor")).is_some() {
                "speaker"
            } else if node
                .attr(LocalName::from("aria-label"))
                .is_some_and(|label| label == FILTER_LABEL)
            {
                "filter"
            } else {
                "other"
            };
            Some(marker)
        })
        .collect()
}

/// Contract (design D5): the toggle paints at the header's trailing edge,
/// between the filter and the Speaker control, while the frame carries the
/// fact — and it is the header's only such control.
#[test]
fn the_header_paints_the_toggle_between_the_filter_and_the_speaker() {
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        with_video_in_window(Some(true)),
        None,
    );

    assert_eq!(trail_slots(&fixture), vec!["filter", "video", "speaker"]);
    assert_eq!(
        fixture.all("[data-video-in-window]").len(),
        1,
        "the header paints one toggle"
    );
}

/// Contract (design D5): the glyph takes the accent tone while video plays in
/// the window and the look's own ink while it plays in the player.
#[rstest]
#[case::on(Some(true), Some("accent"))]
#[case::off(Some(false), None)]
fn the_toggle_takes_the_accent_tone_only_while_video_plays_in_the_window(
    #[case] video_in_window: Option<bool>,
    #[case] tone: Option<&str>,
) {
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        with_video_in_window(video_in_window),
        None,
    );

    assert_eq!(
        fixture
            .attr_of(
                "[data-video-in-window]",
                LocalName::from("data-control-tone")
            )
            .as_deref(),
        tone
    );
}

/// Contract (design D5): a frame that carries no fact is a Client with no route
/// to act on, so the header paints no toggle at all.
#[test]
fn the_header_paints_no_toggle_while_the_frame_carries_none() {
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        with_video_in_window(None),
        None,
    );

    assert!(
        !fixture.presents("[data-video-in-window]"),
        "a Client with no route paints no toggle"
    );
    assert_eq!(trail_slots(&fixture), vec!["filter", "speaker"]);
}
