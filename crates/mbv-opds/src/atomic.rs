//! The one write-then-rename every file this crate publishes goes through: a
//! reader sees the previous file or the whole new one, never half of one.

use std::path::{Path, PathBuf};

use crate::OpdsError;

/// What a file is named while it is written beside the real one: the suffix
/// keeps a half-written file out of the book cache's listing, and names the
/// sibling the rename within the directory publishes with.
pub(crate) const TEMPORARY_SUFFIX: &str = ".tmp";

/// Writes `data` to `path` through a sibling temp file and renames it over the
/// real one, so a reader sees the previous file or the whole new one, never half
/// of one.
pub(crate) fn write_atomically(path: &Path, data: &[u8]) -> Result<(), OpdsError> {
    let temporary = temporary_path(path);
    let written = std::fs::write(&temporary, data).and_then(|()| std::fs::rename(&temporary, path));
    match written {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = std::fs::remove_file(&temporary);
            Err(OpdsError::Io(error))
        }
    }
}

/// The path a file is written to before it replaces the real one: a sibling
/// file, so the rename within the directory is atomic.
pub(crate) fn temporary_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(TEMPORARY_SUFFIX);
    path.with_file_name(name)
}
