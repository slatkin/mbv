//! The focus request's rule (`add-gui-inline-video` design D19): the four facts
//! decide the step, and no test opens a window or a display.

use rstest::rstest;

use super::{Step, step};

/// The token a launch that found this window brings.
const TOKEN: &str = "activation-token";

/// Contract (design D19): the four facts decide what a focus request does. A
/// pinned window shows a hidden panel and does nothing while the panel shows;
/// only an unpinned window with a token and the compositor's `xdg_activation_v1`
/// activates, and every other unpinned case asks for attention.
#[rstest]
#[case(true, true, Some(TOKEN), true, Step::ShowPanel)]
#[case(true, false, Some(TOKEN), true, Step::Nothing)]
#[case(false, false, Some(TOKEN), true, Step::Activate)]
#[case(false, false, None, true, Step::Attention)]
#[case(false, false, Some(TOKEN), false, Step::Attention)]
fn the_focus_step_follows_the_four_facts(
    #[case] pinned: bool,
    #[case] panel_hidden: bool,
    #[case] token: Option<&str>,
    #[case] global: bool,
    #[case] expected: Step,
) {
    assert_eq!(step(pinned, panel_hidden, token, global), expected);
}
