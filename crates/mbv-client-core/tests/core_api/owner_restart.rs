//! The attach-refusal follow-up contract (design D6).

use mbv_client_core::dispatch::session::owner_restart::{FollowUp, follow_up};
use mbv_remote_player::RemotePlayerError;
use rstest::rstest;

/// The follow-up an attach refusal maps to: only the shutting-down and the
/// exclusive-owner refusals have a recovery, and every other error is
/// reported.
#[rstest]
#[case::shutting_down(
    RemotePlayerError::owner_shutting_down_for_test(),
    FollowUp::WaitForOwnerExit
)]
#[case::exclusive(
    RemotePlayerError::exclusive_owner_for_test(4242),
    FollowUp::RefuseSecondTerminal
)]
#[case::other(
    RemotePlayerError::from(std::io::Error::other("connection refused")),
    FollowUp::Other
)]
fn each_attach_refusal_maps_to_its_follow_up(
    #[case] error: RemotePlayerError,
    #[case] expected: FollowUp,
) {
    assert_eq!(follow_up(&error), expected);
}
