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

/// Remove `path`, which a first run has not created yet. Restores directory
/// permissions on `PermissionDenied` so a leftover unreadable fixture from an
/// interrupted run does not wedge future runs.
fn clear(path: &Path) {
    if let Err(error) = fs::remove_dir_all(path) {
        if error.kind() == ErrorKind::NotFound {
            return;
        }
        #[cfg(unix)]
        if error.kind() == ErrorKind::PermissionDenied {
            restore_dir_permissions(path);
            fs::remove_dir_all(path).expect("clear the test directory");
            return;
        }
        panic!("clear the test directory: {error}");
    }
}

#[cfg(unix)]
fn restore_dir_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;

    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.is_dir()
    {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                restore_dir_permissions(&entry.path());
            }
        }
    }
}
