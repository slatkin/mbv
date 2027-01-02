//! Neutral vocabulary for Filesystem library items (change
//! `filesystem-item-rename-delete`, task 2.1): the rename and delete flows
//! name an item by its on-disk path and entry kind, so the shell and the
//! Clients share one target type whatever Service surfaced the row.

use std::path::Path;

/// Whether a Filesystem library item is an audio file or a sub-folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilesystemEntryKind {
    File,
    Directory,
}

/// One Filesystem library item a rename or delete action targets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesystemItemTarget {
    /// Absolute path of the added Filesystem library folder containing this item.
    pub library: String,
    /// Absolute path of the file or sub-folder on disk.
    pub path: String,
    /// Whether this target is an audio file or a sub-folder.
    pub kind: FilesystemEntryKind,
}

impl FilesystemItemTarget {
    /// The name a rename edit starts from: a file's stem (its name without
    /// the extension), a sub-folder's whole name. Falls back to the full
    /// path when the path has no final component.
    #[must_use]
    pub fn editable_name(&self) -> String {
        let path = Path::new(&self.path);
        let name = match self.kind {
            FilesystemEntryKind::File => path.file_stem(),
            FilesystemEntryKind::Directory => path.file_name(),
        };
        name.map_or_else(
            || self.path.clone(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    /// The file's extension as UTF-8, or `None` for a sub-folder or a file
    /// whose name carries no extension.
    #[must_use]
    pub fn extension(&self) -> Option<String> {
        match self.kind {
            FilesystemEntryKind::File => Path::new(&self.path)
                .extension()
                .map(|extension| extension.to_string_lossy().into_owned()),
            FilesystemEntryKind::Directory => None,
        }
    }

    /// The item's full file name as UTF-8 (a file keeps its extension),
    /// falling back to the full path when the path has no final component.
    #[must_use]
    pub fn display_name(&self) -> String {
        Path::new(&self.path).file_name().map_or_else(
            || self.path.clone(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}
