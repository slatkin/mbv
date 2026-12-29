//! The `[filesystem]` settings (change `add-filesystem-service`, design D2):
//! the folders load in the order the user added them, an entry that is not an
//! absolute path is skipped, and an absent table is no folder with the
//! `[filesystem.music]` defaults.

use std::path::PathBuf;

use mbv_config::{FilesystemMusicSettings, parse_config};
use rstest::rstest;

/// Contract: spec `service-library-config` *Filesystem settings live under the
/// filesystem table* — `folders` is the list in the order the user added them,
/// a relative path is skipped, and an absent table is no folder at revision 0
/// with the music defaults.
#[rstest]
#[case::absolute_paths(
    "[filesystem]\nfolders = [\"/home/u/Music\", \"/mnt/nas/flac\"]\n",
    vec![PathBuf::from("/home/u/Music"), PathBuf::from("/mnt/nas/flac")]
)]
#[case::a_relative_path_is_skipped(
    "[filesystem]\nfolders = [\"/home/u/Music\", \"Music\"]\n",
    vec![PathBuf::from("/home/u/Music")]
)]
#[case::no_table("", vec![])]
fn filesystem_folders_read_in_order(#[case] toml: &str, #[case] expected: Vec<PathBuf>) {
    let settings = parse_config(toml).unwrap().filesystem;
    assert_eq!(settings.folders, expected);
    assert_eq!(settings.revision, 0);
    assert_eq!(settings.music, FilesystemMusicSettings::default());
}
