//! One directory read, and the row type a folder view paints.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use crate::FilesystemError;

/// One row of a folder listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The file name as it is stored on disk.
    pub name: OsString,
    /// The path the entry was read at, under the listed folder.
    pub path: PathBuf,
    /// Whether the entry resolves to a directory.
    pub is_dir: bool,
}

/// The visible entries of one directory, and nothing below it.
///
/// Names that start with a dot are skipped. Symlinks are followed, so a
/// symlinked folder reports `is_dir`, and a symlink that does not resolve
/// reports a plain entry. The read never recurses, so a symlink loop cannot
/// hang it. One entry that cannot be read is logged and left out.
///
/// # Errors
///
/// [`FilesystemError::NotFound`], [`FilesystemError::PermissionDenied`],
/// [`FilesystemError::NotADirectory`], or [`FilesystemError::Io`] carrying the
/// kind the operating system returned, from opening `path` itself.
pub fn list_folder(path: &Path) -> Result<Vec<Entry>, FilesystemError> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                tracing::warn!(
                    name: "filesystem.folder.entry.read_failed",
                    target: "filesystem",
                    dir = %path.display(),
                    error = %error,
                    "reading one directory entry failed; leaving it out"
                );
                continue;
            }
        };
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        // Use the dirent file type directly when available; only symlinks (and
        // filesystems without d_type) fall back to `fs::metadata` to resolve
        // the target.
        let is_dir = match entry.file_type() {
            Ok(file_type) if !file_type.is_symlink() => file_type.is_dir(),
            _ => fs::metadata(&path).is_ok_and(|metadata| metadata.is_dir()),
        };
        entries.push(Entry { name, path, is_dir });
    }
    Ok(entries)
}
