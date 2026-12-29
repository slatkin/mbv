//! A per-test directory under Cargo's target scratch path, the files a share
//! case names, and the request that names them.

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use mbv_daemon::ShareTrack;

/// The audio track a case may share, relative to its library.
pub const TRACK_PATH: &str = "Artist/Album/01 - Track.flac";

/// The file beside the library folder that the climbing and symlink cases aim
/// at.
pub const OUTSIDE_FILE: &str = "outside.flac";

/// The symlink inside the library that resolves to [`OUTSIDE_FILE`].
pub const ESCAPING_LINK: &str = "escape.flac";

/// The album's artwork inside the library, which is not an audio file.
pub const ARTWORK_FILE: &str = "Artist/Album/cover.jpg";

/// An empty directory named `name`, under the crate's target scratch path.
pub fn dir(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    clear(&path);
    fs::create_dir_all(&path).expect("create the test directory");
    path
}

/// The library folder of a case: the track, the artwork, the symlink out of it,
/// and the file beside it that the climbing cases aim at. Answers the library.
pub fn files(root: &Path) -> PathBuf {
    let library = root.join("library");
    fs::create_dir_all(&library).expect("create the library folder");
    write(&library, TRACK_PATH);
    write(&library, ARTWORK_FILE);
    let outside = write(root, OUTSIDE_FILE);
    symlink(outside, library.join(ESCAPING_LINK)).expect("link out of the library");
    library
}

/// The share request for `path`, read in `library`.
pub fn track(library: &Path, path: &str) -> ShareTrack {
    ShareTrack {
        library: library.to_string_lossy().into_owned(),
        path: String::from(path),
    }
}

/// Write an empty file at `relative` under `folder`, answering its path.
fn write(folder: &Path, relative: &str) -> PathBuf {
    let path = folder.join(relative);
    fs::create_dir_all(path.parent().expect("the file sits in a folder"))
        .expect("create the file's folder");
    fs::write(&path, b"").expect("write the file");
    path
}

/// Remove `path`, which a first run has not created yet.
fn clear(path: &Path) {
    if let Err(error) = fs::remove_dir_all(path) {
        assert_eq!(
            error.kind(),
            ErrorKind::NotFound,
            "clear the test directory"
        );
    }
}
