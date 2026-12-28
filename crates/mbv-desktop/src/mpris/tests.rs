//! Tests for the MPRIS publishers' pure parts.
//!
//! Nothing here touches D-Bus: a test process must never claim a real bus name
//! (issue #757), so the serving code is compiled out of test builds and these
//! tests cover the rule, the art-URI decision, and nothing else.

use std::path::PathBuf;

use mbv_ctrl::player::PlayerStatus;
use rstest::rstest;

use super::{remote_publishes, resolve_art_url};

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

// Regression guard: a Movie's queue card writes its art under the landscape
// key (`{id}:QB`), so MPRIS must fall back to that key after the portrait key
// misses instead of omitting `mpris:artUrl`.
#[test]
fn movie_art_cached_only_under_landscape_key_resolves() {
    let art_url = resolve_art_url("movie", "", |key| {
        (key == "movie:QB").then(|| PathBuf::from("/cache/movie-qb"))
    });
    assert_eq!(art_url.as_deref(), Some("file:///cache/movie-qb"));
}
