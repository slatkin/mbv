//! Headless tests of the shared play look (gui-played-row-marks design D1,
//! D5): the derivation a Library row's and a queue row's carried state map
//! to. No test opens a window, sleeps, or reaches the core.

use rstest::rstest;

use super::RowPlay;
use crate::bridge::frame::list::GuiHomeRowStateFrame;
use crate::bridge::frame::queue::GuiSemanticState;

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
