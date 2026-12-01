//! The output re-check's arming rule (`gui-pin-window` D6): an unknown output
//! size arms one timer per pin, and a spent or armed re-check arms no other.

use rstest::rstest;

use super::{RecheckState, recheck_arms};

/// An unknown Full-view output arms the re-check only from idle, so one pin
/// arms at most one timer.
#[rstest]
#[case::idle_with_unknown_output_arms(RecheckState::Idle, true, true)]
#[case::idle_with_known_output_does_not_arm(RecheckState::Idle, false, false)]
#[case::spent_recheck_does_not_arm_again(RecheckState::Spent, true, false)]
fn an_unknown_output_arms_the_recheck_once_per_pin(
    #[case] state: RecheckState,
    #[case] unknown: bool,
    #[case] arms: bool,
) {
    assert_eq!(recheck_arms(state, unknown), arms);
}
