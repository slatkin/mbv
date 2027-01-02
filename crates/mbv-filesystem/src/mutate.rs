//! Disk mutation (rename, Trash) for Filesystem items.
//!
//! Every function takes the original row paths and operates on them directly.
//! Canonical paths are used only inside `verify_strictly_inside` for the
//! containment check, never passed to `fs::rename`, `trash::delete`, or the
//! nested-path dedup, and never returned to callers. This preserves the
//! configured library-root prefix (even when an added folder is reached through
//! a symlink) and ensures a symlink pointing inside a library renames or
//! trashes the link itself rather than its target.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::error::FilesystemError;

/// One item a rename or Trash batch targets.
#[derive(Debug)]
pub struct LibraryEntry {
    /// The added folder whose list shows the item.
    pub library: PathBuf,
    /// The item's original row path.
    pub path: PathBuf,
}

/// What a Trash batch did, per original row path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashBatchOutcome {
    /// Original row paths successfully moved to Trash.
    pub trashed: Vec<PathBuf>,
    /// Original row paths that failed, paired with each error.
    pub failed: Vec<(PathBuf, FilesystemError)>,
}

/// Canonicalize every added folder that exists on disk. An added folder that
/// does not exist cannot be canonicalized and is skipped, because nothing is
/// there to move.
fn canonicalize_added_folders(added_folders: &[PathBuf]) -> Vec<PathBuf> {
    added_folders
        .iter()
        .filter_map(|added| fs::canonicalize(added).ok())
        .collect()
}

/// Core containment check using pre-canonicalized `canonical_added` folders
/// and `canonical_library`, so a batch does not re-canonicalize them per entry.
/// `added_folders` is the raw, uncanonicalized list, checked in the dangling-
/// symlink branch where canonicalization has already failed.
fn verify_entry_with_canonical(
    added_folders: &[PathBuf],
    canonical_added: &[PathBuf],
    canonical_library: &Path,
    target: &Path,
) -> Result<(), FilesystemError> {
    // Row paths are absolute; a relative path resolves against the process
    // CWD, which says nothing about library containment.
    if !target.is_absolute() {
        return Err(FilesystemError::OutsideLibrary);
    }

    // No `..` component in the row path.
    if target
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(FilesystemError::OutsideLibrary);
    }

    // The canonical parent must be the library or inside it.
    let Some(parent) = target.parent() else {
        return Err(FilesystemError::OutsideLibrary);
    };
    let Ok(canonical_parent) = fs::canonicalize(parent) else {
        return Err(FilesystemError::OutsideLibrary);
    };
    if canonical_parent != canonical_library && !canonical_parent.starts_with(canonical_library) {
        return Err(FilesystemError::OutsideLibrary);
    }

    match fs::canonicalize(target) {
        Ok(canonical_target) => {
            // The canonical target must be strictly inside its own library.
            if canonical_target == canonical_library
                || !canonical_target.starts_with(canonical_library)
            {
                return Err(FilesystemError::OutsideLibrary);
            }
            // No added folder may be the target or inside it.
            if canonical_added
                .iter()
                .any(|added| added.starts_with(&canonical_target))
            {
                return Err(FilesystemError::OutsideLibrary);
            }
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // A dangling symlink moves the link itself, so the parent check
            // above is sufficient. A path that is simply missing is refused.
            let is_dangling_symlink =
                fs::symlink_metadata(target).is_ok_and(|meta| meta.file_type().is_symlink());
            if is_dangling_symlink {
                // A dangling symlink added as a library folder cannot be
                // canonicalized, so `canonical_added` misses it; the raw list
                // still catches a target that is or contains an added folder.
                if added_folders.iter().any(|added| added.starts_with(target)) {
                    return Err(FilesystemError::OutsideLibrary);
                }
                Ok(())
            } else {
                Err(FilesystemError::OutsideLibrary)
            }
        }
        Err(_) => Err(FilesystemError::OutsideLibrary),
    }
}

/// Refuse any target that is not strictly inside its own library, or that is
/// (or contains) any added folder.
///
/// `added_folders` is every added Filesystem folder, readable or not. All
/// refusals are `Err(FilesystemError::OutsideLibrary)`. Canonical paths are
/// used only for this check.
pub fn verify_strictly_inside(
    added_folders: &[PathBuf],
    entry: &LibraryEntry,
) -> Result<(), FilesystemError> {
    if !entry.library.is_absolute() {
        return Err(FilesystemError::OutsideLibrary);
    }
    let Ok(canonical_library) = fs::canonicalize(&entry.library) else {
        return Err(FilesystemError::OutsideLibrary);
    };
    let canonical_added = canonicalize_added_folders(added_folders);
    verify_entry_with_canonical(
        added_folders,
        &canonical_added,
        &canonical_library,
        &entry.path,
    )
}

/// Whether a proposed rename name is invalid: blank, holding a path
/// separator or a NUL, or naming the `.` or `..` directory entries.
#[must_use]
pub fn rename_name_invalid(name: &str) -> bool {
    name.trim().is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || name == "."
        || name == ".."
}

/// Rename one item inside its library, preserving a file's extension.
///
/// Returns the destination path (the original row path with the new file
/// name), or the original path when the name is unchanged.
pub fn rename_entry(
    added_folders: &[PathBuf],
    entry: &LibraryEntry,
    new_name: &str,
) -> Result<PathBuf, FilesystemError> {
    let target = &entry.path;

    if rename_name_invalid(new_name) {
        return Err(FilesystemError::InvalidName);
    }

    verify_strictly_inside(added_folders, entry)?;

    // `fs::metadata` follows symlinks, matching how a folder listing
    // classifies entries. A dangling symlink fails metadata and is a file.
    let is_dir = fs::metadata(target).is_ok_and(|meta| meta.is_dir());

    let final_name = if is_dir {
        OsString::from(new_name)
    } else {
        match target.extension() {
            Some(ext) => {
                let mut name = OsString::from(new_name);
                name.push(".");
                name.push(ext);
                name
            }
            None => OsString::from(new_name),
        }
    };

    let dest = target.with_file_name(&final_name);
    if dest == *target {
        return Ok(target.clone());
    }

    match rename_noreplace(target, &dest) {
        Ok(()) => Ok(dest),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            Err(FilesystemError::AlreadyExists)
        }
        Err(error) => Err(FilesystemError::from(error)),
    }
}

/// Rename `from` to `to` without replacing an existing destination.
///
/// On Linux this tries `renameat2` with `RENAME_NOREPLACE`, which atomically
/// refuses when the destination exists on local filesystems (ext4, btrfs, xfs,
/// tmpfs). Filesystems without `RENAME_NOREPLACE` support (such as `NFSv4`)
/// return `EINVAL`, `ENOSYS`, or `EOPNOTSUPP`; in that case fall back to a
/// metadata pre-check followed by `fs::rename`.
#[cfg(target_os = "linux")]
fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let from_c = match CString::new(from.as_os_str().as_bytes()) {
        Ok(c) => c,
        Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidInput, e)),
    };
    let to_c = match CString::new(to.as_os_str().as_bytes()) {
        Ok(c) => c,
        Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidInput, e)),
    };
    // SAFETY: both pointers reference live `CString`s for the duration of the
    // call; `renameat2` reads them as NUL-terminated paths and retains
    // nothing. The dirfds are `AT_FDCWD`, so the paths resolve against the
    // process CWD exactly as `fs::rename` does.
    let result = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from_c.as_ptr(),
            libc::AT_FDCWD,
            to_c.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if matches!(
        error.raw_os_error(),
        Some(libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP)
    ) {
        return rename_noreplace_fallback(from, to);
    }
    Err(error)
}

/// Fall back to a metadata pre-check on platforms without `renameat2`.
#[cfg(not(target_os = "linux"))]
fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    rename_noreplace_fallback(from, to)
}

fn rename_noreplace_fallback(from: &Path, to: &Path) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "the destination exists",
        ));
    }
    fs::rename(from, to)
}

/// Move every entry to Trash, returning a per-path outcome.
///
/// The whole batch is validated up front: any out-of-bounds path returns `Err`
/// atomically before anything moves. Each outermost path is then attempted
/// without stopping early, so one failure does not block the rest.
pub fn trash_entries(
    added_folders: &[PathBuf],
    entries: &[LibraryEntry],
) -> Result<TrashBatchOutcome, FilesystemError> {
    trash_entries_with(added_folders, entries, |path| {
        trash::delete(path).map_err(|error| FilesystemError::TrashFailed(error.to_string()))
    })
}

/// The indices of the outermost paths among `items`: sort shortest-first and
/// skip any path inside an already-kept ancestor, so a folder and a track
/// inside it count as one item.
#[must_use]
pub fn outermost_path_indices<T>(items: &[T], path_of: impl Fn(&T) -> &Path) -> Vec<usize> {
    let mut by_depth: Vec<usize> = (0..items.len()).collect();
    by_depth.sort_by_key(|&index| path_of(&items[index]).components().count());

    let mut outermost: Vec<usize> = Vec::new();
    for index in by_depth {
        let path = path_of(&items[index]);
        if outermost
            .iter()
            .any(|&kept| path.starts_with(path_of(&items[kept])))
        {
            continue;
        }
        outermost.push(index);
    }
    outermost
}

/// The testable seam behind `trash_entries`: the delete is injected.
pub fn trash_entries_with(
    added_folders: &[PathBuf],
    entries: &[LibraryEntry],
    mut delete_fn: impl FnMut(&Path) -> Result<(), FilesystemError>,
) -> Result<TrashBatchOutcome, FilesystemError> {
    // Canonicalize added folders and each distinct library root once for the
    // whole batch, then validate every target up front so the batch is atomic.
    let canonical_added = canonicalize_added_folders(added_folders);
    let mut canonical_libraries: HashMap<&Path, PathBuf> = HashMap::new();
    for entry in entries {
        if !entry.library.is_absolute() {
            return Err(FilesystemError::OutsideLibrary);
        }
        let canonical_library = match canonical_libraries.entry(entry.library.as_path()) {
            Entry::Occupied(existing) => existing.into_mut().as_path(),
            Entry::Vacant(slot) => {
                let Ok(resolved) = fs::canonicalize(&entry.library) else {
                    return Err(FilesystemError::OutsideLibrary);
                };
                slot.insert(resolved).as_path()
            }
        };
        verify_entry_with_canonical(
            added_folders,
            &canonical_added,
            canonical_library,
            &entry.path,
        )?;
    }

    let mut outcome = TrashBatchOutcome {
        trashed: Vec::new(),
        failed: Vec::new(),
    };
    for &index in &outermost_path_indices(entries, |entry| &entry.path) {
        let entry = &entries[index];
        match delete_fn(&entry.path) {
            Ok(()) => outcome.trashed.push(entry.path.clone()),
            Err(error) => outcome.failed.push((entry.path.clone(), error)),
        }
    }
    Ok(outcome)
}
