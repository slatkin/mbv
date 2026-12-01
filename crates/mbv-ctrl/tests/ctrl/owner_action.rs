use rstest::rstest;

use super::*;

/// Contract: every Owner action resolves round-trip through the flag
/// `cli_flag` names, and an unknown flag resolves to nothing.
#[rstest]
#[case::swap_panel("--swap-panel", Some(OwnerAction::SwapPanel))]
#[case::open("--open", Some(OwnerAction::Open))]
#[case::toggle("--toggle", Some(OwnerAction::TogglePanel))]
#[case::unknown("--unpin", None)]
fn a_cli_flag_resolves_to_its_action(#[case] flag: &str, #[case] expected: Option<OwnerAction>) {
    assert_eq!(OwnerAction::from_cli_flag(flag), expected);
}
