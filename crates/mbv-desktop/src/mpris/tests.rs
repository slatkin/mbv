//! Tests for the MPRIS publishers' pure parts.
//!
//! Nothing here touches D-Bus: a test process must never claim a real bus name
//! (issue #757), so the serving code is compiled out of test builds and these
//! tests cover the publishing rule and nothing else.

use mbv_ctrl::player::PlayerStatus;
use rstest::rstest;

use super::remote_publishes;

fn status(active: bool, paused: bool) -> PlayerStatus {
    PlayerStatus {
        active,
        paused,
        ..PlayerStatus::default()
    }
}

#[rstest]
#[case::no_link(None, (false, false), false)]
#[case::remote_stopped(Some((false, false)), (false, false), false)]
#[case::remote_paused_with_local_paused(Some((true, true)), (true, true), true)]
#[case::remote_playing_with_local_playing(Some((true, false)), (true, false), false)]
fn publishing_rule(
    #[case] remote: Option<(bool, bool)>,
    #[case] local: (bool, bool),
    #[case] publishes: bool,
) {
    let remote_status = remote.map(|(active, paused)| status(active, paused));
    let local_status = status(local.0, local.1);
    assert_eq!(
        remote_publishes(remote_status.as_ref(), &local_status),
        publishes
    );
}
