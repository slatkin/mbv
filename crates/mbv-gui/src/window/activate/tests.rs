//! The focus request's rule (`add-gui-inline-video` design D19): the three facts
//! the window holds decide the step, and no test opens a window or a display.

use rstest::rstest;

use super::{Step, step};

/// The token a launch that found this window brings.
const TOKEN: &str = "activation-token";

/// Contract (design D19): the three facts the window holds decide what a focus
/// request does. A pinned window shows a hidden panel and does nothing while the
/// panel shows; an unpinned window with a token activates, and without one it
/// asks for attention. Whether the compositor has `xdg_activation_v1` is not a
/// fact of this choice: the bind answers it, and a failed bind asks for
/// attention as the no-token case does.
#[rstest]
#[case(true, true, Some(TOKEN), Step::ShowPanel)]
#[case(true, false, Some(TOKEN), Step::Nothing)]
#[case(false, false, Some(TOKEN), Step::Activate)]
#[case(false, false, None, Step::Attention)]
fn the_focus_step_follows_the_three_facts(
    #[case] pinned: bool,
    #[case] panel_hidden: bool,
    #[case] token: Option<&str>,
    #[case] expected: Step,
) {
    assert_eq!(step(pinned, panel_hidden, token), expected);
}
