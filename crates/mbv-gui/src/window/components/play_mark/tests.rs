//! Headless tests of the shared play look (gui-played-row-marks design D1,
//! D5): the derivation a Library row's and a queue row's carried state map
//! to. No test opens a window, sleeps, or reaches the core.
//!
//! The progress circle (user direction 2026-12-07) is the one painted part
//! here: an in-progress row's mark slot paints it, so the test mounts the one
//! cluster into the document's own viewport and reads its hooks, and the arc's
//! arithmetic is asserted without a document.

use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::RowPlay;
use super::{PROGRESS_RING, PlayCluster, percent_fraction};
use crate::bridge::frame::list::GuiHomeRowStateFrame;
use crate::bridge::frame::queue::GuiSemanticState;
use crate::window::test_fixture::{attribute_values, poll_until_idle};

/// Contract (design D1): a Library row's carried state derives to `Unplayed`
/// or `Played`, with a resume state unplayed.
#[rstest]
#[case(GuiHomeRowStateFrame::Ordinary, RowPlay::Unplayed)]
#[case(GuiHomeRowStateFrame::Played, RowPlay::Played)]
#[case(GuiHomeRowStateFrame::Active { progress: Some(40) }, RowPlay::Unplayed)]
fn a_rows_state_derives_its_play(#[case] state: GuiHomeRowStateFrame, #[case] play: RowPlay) {
    assert_eq!(RowPlay::of_row(&state), play);
}

/// Contract (design D1): a queue row's carried state derives the same way,
/// except the now-playing row, which carries no mark.
#[rstest]
#[case(GuiSemanticState::Ordinary, Some(RowPlay::Unplayed))]
#[case(GuiSemanticState::Played, Some(RowPlay::Played))]
#[case(GuiSemanticState::Active { progress: Some(40) }, Some(RowPlay::Unplayed))]
#[case(GuiSemanticState::NowPlaying { tracks_progress: true }, None)]
fn a_queue_rows_state_derives_its_play(
    #[case] state: GuiSemanticState,
    #[case] play: Option<RowPlay>,
) {
    assert_eq!(RowPlay::of_queue(&state), play);
}

/// The percent the painted fixture's row carries.
const PERCENT: u8 = 40;

/// An in-progress row's trailing end: no play mark, and the row's resume
/// fraction for the mark slot's circle.
fn in_progress_trail() -> Element {
    rsx! {
        PlayCluster { class: "row-hover-trail", play: None, progress: Some(PERCENT),
            span { "3:00" }
        }
    }
}

/// The cluster painted into a document of its own.
fn painted_trail() -> DioxusDocument {
    let config = DocumentConfig {
        viewport: Some(Viewport::new(400, 200, 1.0, ColorScheme::Dark)),
        ..DocumentConfig::default()
    };
    let mut doc = DioxusDocument::new(VirtualDom::new(in_progress_trail), config);
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// Contract (user direction 2026-12-07): an in-progress row's mark slot paints
/// the progress circle the other lists paint, at the row's own fraction, so the
/// Hero's Workspace rows carry it in the slot the played check and the unplayed
/// dot keep, and a row that paints the circle paints no play mark beside it.
#[test]
fn an_in_progress_row_paints_the_progress_circle_in_its_mark_slot() {
    let doc = painted_trail();

    assert_eq!(
        attribute_values(&doc, "data-play-mark"),
        ["none".to_owned()],
        "the in-progress row painted a play mark beside its circle"
    );
    assert_eq!(
        attribute_values(&doc, "data-progress"),
        [PERCENT.to_string()],
        "the slot's circle did not carry the row's fraction"
    );

    let arcs = attribute_values(&doc, "stroke-dasharray");
    assert_eq!(arcs.len(), 1, "the slot painted no arc: {arcs:?}");
    let arc = arcs[0]
        .split(' ')
        .next()
        .and_then(|length| length.parse::<f32>().ok())
        .expect("the arc's stroke-dasharray starts with its length");
    assert!(
        (arc - PROGRESS_RING.arc(percent_fraction(PERCENT))).abs() < 0.01,
        "the circle's arc is not the row's fraction of its circumference: {arcs:?}"
    );
}

/// Contract (user direction 2026-12-07): the circle's arc is the row's fraction
/// of the ring's circumference, clamped to the whole circle.
#[rstest]
#[case(0, 0.0)]
#[case(PERCENT, PROGRESS_RING.circumference() * 0.4)]
#[case(100, PROGRESS_RING.circumference())]
#[case(150, PROGRESS_RING.circumference())]
fn the_circles_arc_is_the_rows_fraction_of_its_circumference(
    #[case] percent: u8,
    #[case] arc: f32,
) {
    assert!((PROGRESS_RING.arc(percent_fraction(percent)) - arc).abs() < 0.01);
}
