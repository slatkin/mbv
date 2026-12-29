//! A per-test directory under Cargo's target scratch path.

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// An empty directory named `name`, under the crate's target scratch path.
pub fn dir(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    clear(&path);
    fs::create_dir_all(&path).expect("create the test directory");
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
