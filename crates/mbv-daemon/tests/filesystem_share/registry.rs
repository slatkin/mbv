//! Which role holds a share registry, and what a Local start fills it with.

use std::path::Path;

use mbv_config::Config;
use mbv_daemon::{DaemonRole, DaemonStartupContext};
use rstest::rstest;

use crate::filesystem_share::scratch::{self, TRACK_PATH};

/// Contract: spec `filesystem-playback` *Only the local Owner shares and only
/// over its Unix socket* — only the Local role builds a registry, so packaged
/// `mbvd` holds none and has no code path that can share (design D7).
#[rstest]
#[case(DaemonRole::Local, true)]
#[case(DaemonRole::Packaged, false)]
fn only_the_local_role_holds_a_share_registry(#[case] role: DaemonRole, #[case] holds: bool) {
    let startup = DaemonStartupContext::new(Config::default(), role);
    assert_eq!(startup.filesystem_share.is_some(), holds);
}

/// Contract: spec `filesystem-playback` *The first share after an Owner start* —
/// the Local Owner fills its registry from the config at start, so a track of a
/// configured folder shares with no `ApplyServiceSetup` since that start.
#[test]
fn a_local_start_shares_a_track_of_a_configured_folder() {
    let root = scratch::dir("a_local_start_shares_a_track_of_a_configured_folder");
    let library = scratch::files(&root, 0);
    let startup = DaemonStartupContext::new(config_with_folder(&library), DaemonRole::Local);
    let mut registry = startup
        .filesystem_share
        .expect("the Local role holds a share registry");
    let shares = registry
        .share(&[scratch::track(&library, TRACK_PATH)], scratch::LOOPBACK)
        .expect("the configured folder's track shares");
    assert_eq!(shares.len(), 1);
}

/// The config a Local Owner starts from when it holds one Filesystem folder, an
/// absent `[services]` flag reading as enabled.
fn config_with_folder(library: &Path) -> Config {
    let mut config = Config::default();
    config.filesystem.folders = vec![library.to_path_buf()];
    config
}
