//! Where a Player owner plays one Filesystem track from.

use std::fs;
use std::path::{Component, Path, PathBuf};

use mbv_queue::{FilesystemQueueItem, FilesystemShare};

use crate::{MachineId, is_audio};

/// Where a Player owner plays a Filesystem track from (design D6).
#[derive(Debug, Clone, PartialEq)]
pub enum PlayTarget {
    /// The file on this machine's disk.
    File(PathBuf),
    /// The share served by the machine that holds the file. The share's
    /// `Debug` prints its address and redacts its token, so a logged target
    /// never shows one (design D5).
    Url(FilesystemShare),
}

/// Where the owner named by `this_machine` plays `item` from.
///
/// The machine that holds the file plays it from disk when it can read it. Any
/// other owner, and one that cannot read the file, plays the item's share when
/// it carries one (spec `filesystem-playback`, *An owner plays the file on its
/// machine and the share elsewhere*). With neither, the item is unplayable.
///
/// `this_machine` is this process's own id, the answer of [`crate::this_machine`].
///
/// `folders` are the Filesystem folders this Owner has added and the Service
/// enables, as they stand now. A file on this machine plays only when one of
/// them contains it; an Owner with no folder list plays no local file. A
/// packaged `mbvd` passes an empty list.
///
/// The item can arrive from a peer over ctrl, so its path is untrusted: it
/// resolves inside the item's library folder or nowhere. An absolute path, and
/// one that climbs with `..`, name no file here instead of one outside the
/// folder.
#[must_use]
pub fn play_target(
    item: &FilesystemQueueItem,
    this_machine: &MachineId,
    folders: &[PathBuf],
) -> Option<PlayTarget> {
    if item.origin == this_machine.as_str() {
        let canonical = canonical_folders(folders);
        if let Some(path) = readable_file_in_canonical(item, &canonical) {
            return Some(PlayTarget::File(path));
        }
    }
    item.share.clone().map(PlayTarget::Url)
}

/// Canonical paths of the folders in `folders` that can currently be resolved.
///
/// Callers checking a batch of queue items canonicalize the folder list once
/// here and pass the result to [`play_target_in_canonical`].
#[must_use]
pub fn canonical_folders(folders: &[PathBuf]) -> Vec<PathBuf> {
    folders
        .iter()
        .filter_map(|folder| fs::canonicalize(folder).ok())
        .collect()
}

/// Where the owner named by `this_machine` plays `item` from, given
/// pre-canonicalized `canonical_folders` from [`canonical_folders`].
#[must_use]
pub fn play_target_in_canonical(
    item: &FilesystemQueueItem,
    this_machine: &MachineId,
    canonical_folders: &[PathBuf],
) -> Option<PlayTarget> {
    if item.origin == this_machine.as_str()
        && let Some(path) = readable_file_in_canonical(item, canonical_folders)
    {
        return Some(PlayTarget::File(path));
    }
    item.share.clone().map(PlayTarget::Url)
}

/// The item's file on this machine, when one of `canonical_folders` contains
/// it, it is an audio file, and the process can read it.
fn readable_file_in_canonical(
    item: &FilesystemQueueItem,
    canonical_folders: &[PathBuf],
) -> Option<PathBuf> {
    let path = library_file(item)?;
    if !is_in_canonical_folders(&path, canonical_folders) || !is_audio(&path) {
        return None;
    }
    // A regular file is the only playable kind, and the open itself is what
    // proves the process may read it. On a hung network mount that open blocks
    // until the mount answers; nothing here bounds the wait.
    if !fs::metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
        return None;
    }
    fs::File::open(&path).ok()?;
    Some(path)
}

/// Whether `file` lies inside one of `canonical_folders`, compared by canonical
/// path as `ShareRegistry::resolve` compares them, so a `..` or a symlink out
/// of a folder names the file it reaches. A file that cannot be canonicalized
/// lies in no folder.
fn is_in_canonical_folders(file: &Path, canonical_folders: &[PathBuf]) -> bool {
    let Ok(canonical_file) = fs::canonicalize(file) else {
        return false;
    };
    canonical_folders
        .iter()
        .any(|canonical_folder| canonical_file.starts_with(canonical_folder))
}

/// The absolute path `item.path` names under `item.library`.
///
/// Only relative components are taken, so the answer stays inside the library
/// folder. A path that names no component at all names nothing.
fn library_file(item: &FilesystemQueueItem) -> Option<PathBuf> {
    let mut path = PathBuf::from(&item.library);
    let mut named = false;
    for component in Path::new(&item.path).components() {
        match component {
            Component::Normal(name) => {
                path.push(name);
                named = true;
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    named.then_some(path)
}
