//! The appearance-focus contract: a pure decision over the presentation a
//! Client reports and the effective focus, so it needs no `App`.

use super::{PanelPresentation, panel_appearance_focus_decision};
use crate::app::PanelFocus;
use rstest::rstest;

/// The appearance-focus contract: mini view always rests; wide view selects
/// the palette per panel by the focus bit.
#[rstest]
#[case::mini_focused(PanelPresentation::Mini, PanelFocus::Library, false)]
#[case::wide_focused(PanelPresentation::Wide, PanelFocus::Library, true)]
#[case::wide_sibling(PanelPresentation::Wide, PanelFocus::Queue, false)]
fn panel_appearance_focus_for_library(
    #[case] presentation: PanelPresentation,
    #[case] focus: PanelFocus,
    #[case] expected: bool,
) {
    assert_eq!(
        panel_appearance_focus_decision(presentation, focus, PanelFocus::Library),
        expected
    );
}
