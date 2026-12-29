//! `list_folder` reads one level, hides dot names, and marks directories.

use std::ffi::OsString;
use std::fs;

use mbv_filesystem::{Entry, list_folder};

use crate::filesystem::scratch;

#[test]
fn lists_the_visible_entries_of_one_directory() {
    let root = scratch::dir("lists_the_visible_entries_of_one_directory");
    fs::write(root.join("track.flac"), b"").expect("write the track");
    fs::write(root.join(".hidden"), b"").expect("write the hidden file");
    fs::create_dir(root.join("sub")).expect("create the folder");

    let mut entries = list_folder(&root).expect("list the folder");
    entries.sort_by(|left, right| left.name.cmp(&right.name));

    assert_eq!(
        entries,
        vec![
            Entry {
                name: OsString::from("sub"),
                path: root.join("sub"),
                is_dir: true,
            },
            Entry {
                name: OsString::from("track.flac"),
                path: root.join("track.flac"),
                is_dir: false,
            },
        ]
    );
}
