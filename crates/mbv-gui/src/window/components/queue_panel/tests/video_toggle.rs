//! The Queue footer's leading controls (design D5 of `toggle-video-in-window`,
//! moved to the Queue footer on user request 2026-12-23): the Speaker control
//! leads the Queue footer, followed by the click-only video-in-window toggle
//! while the frame carries the fact; the toggle takes the accent tone while
//! video plays in the window and is absent while the route is unavailable; and
//! the Queue header's trailing edge holds only the filter control.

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

/// The footer's leading controls, in paint order, by the marker each one
/// carries: the Speaker anchor and the video-in-window toggle.
fn footer_control_slots(fixture: &Fixture) -> Vec<&'static str> {
    let dom = fixture.doc.inner();
    fixture
        .all("[data-footer-line] [data-footer-controls] > *")
        .into_iter()
        .filter_map(|id| {
            let node = dom.get_node(id)?;
            let marker = if node.attr(LocalName::from("data-speaker-anchor")).is_some() {
                "speaker"
            } else if node.attr(LocalName::from("data-video-in-window")).is_some() {
                "video"
            } else {
                "other"
            };
            Some(marker)
        })
        .collect()
}

/// The Queue header's trailing edge slots, in paint order.
fn header_trail_slots(fixture: &Fixture) -> Vec<&'static str> {
    let dom = fixture.doc.inner();
    fixture
        .all("[data-queue-header] [data-bar-trail] > *")
        .into_iter()
        .filter_map(|id| {
            let node = dom.get_node(id)?;
            let marker = if node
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

/// Contract (user request 2026-12-23, design D5): the Speaker control leads
/// the Queue footer followed by the video-in-window toggle while the frame
/// carries the fact, and the Queue header's trailing edge holds only the
/// filter control.
#[test]
fn the_footer_paints_the_speaker_then_the_video_toggle() {
    let fixture = built_with_frame(
        panel_tree_app,
        queue(Vec::new()),
        with_video_in_window(Some(true)),
        None,
    );

    assert_eq!(footer_control_slots(&fixture), vec!["speaker", "video"]);
    assert_eq!(header_trail_slots(&fixture), vec!["filter"]);
    assert_eq!(
        fixture.all("[data-video-in-window]").len(),
        1,
        "the footer paints one toggle"
    );
    assert_eq!(
        fixture
            .attr_of("[data-video-in-window]", LocalName::from("data-tooltip"))
            .as_deref(),
        Some("Inline video")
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
        panel_tree_app,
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
/// to act on, so the footer paints no toggle and keeps the Speaker control.
#[test]
fn the_footer_paints_no_toggle_while_the_frame_carries_none() {
    let fixture = built_with_frame(
        panel_tree_app,
        queue(Vec::new()),
        with_video_in_window(None),
        None,
    );

    assert!(
        !fixture.presents("[data-video-in-window]"),
        "a Client with no route paints no toggle"
    );
    assert_eq!(footer_control_slots(&fixture), vec!["speaker"]);
}
