//! The Filesystem item eligibility gate (change `filesystem-item-rename-delete`,
//! task 2.2, design D2): one place decides whether a rename or a Trash move may
//! target a Filesystem library item, so every list surface — Folders, Grouped,
//! Queue, Home, and a Library multi-selection — offers Rename and Delete under
//! the same rule.
//!
//! The gate reads only the configuration and the folder runtime; it touches no
//! disk. The mutation itself runs through the `FilesystemMusicReads` seam on a
//! worker thread (design D3).

use std::path::{Component, Path};

use mbv_config::Service;
use mbv_queue::FilesystemQueueItem;
use mbv_ui_model::filesystem::{FilesystemEntryKind, FilesystemItemTarget};

use crate::app::App;

impl App {
    /// The rename or Trash target `abs_path` names inside the added Filesystem
    /// folder `library`, or `None` when no mutation may target it (design D2):
    ///
    /// 1. the Filesystem Service is enabled;
    /// 2. `library` matches a currently readable added folder;
    /// 3. `abs_path` is strictly inside `library` — not the root itself, and
    ///    with no `..` component;
    /// 4. no added folder, readable or not, is `abs_path` itself or inside it,
    ///    so a nested added folder and every folder that contains one offer no
    ///    rename or delete.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    #[must_use]
    pub fn filesystem_item_target(
        &self,
        library: &str,
        abs_path: &str,
        kind: FilesystemEntryKind,
    ) -> Option<FilesystemItemTarget> {
        if !self.service_enabled(Service::Filesystem) {
            return None;
        }
        self.filesystem_music_folder_index_of(library)?;
        let root = Path::new(library);
        let abs = Path::new(abs_path);
        if abs == root
            || !abs.starts_with(root)
            || abs
                .components()
                .any(|component| matches!(component, Component::ParentDir))
        {
            return None;
        }
        if self
            .filesystem_runtime
            .folders
            .iter()
            .any(|folder| folder.path.starts_with(abs))
        {
            return None;
        }
        Some(FilesystemItemTarget {
            library: library.to_owned(),
            path: abs_path.to_owned(),
            kind,
        })
    }

    /// The rename or Trash target a queued Filesystem track names, or `None`
    /// when the track is not eligible: a track another machine holds, a
    /// relative path that is absolute or carries a `..` component, or a target
    /// [`App::filesystem_item_target`] refuses.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    #[must_use]
    pub fn filesystem_item_target_for_queue_item(
        &self,
        item: &FilesystemQueueItem,
    ) -> Option<FilesystemItemTarget> {
        if item.origin != self.filesystem_origin() {
            return None;
        }
        let relative = Path::new(&item.path);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| matches!(component, Component::ParentDir))
        {
            return None;
        }
        let joined = Path::new(&item.library).join(relative);
        self.filesystem_item_target(&item.library, joined.to_str()?, FilesystemEntryKind::File)
    }
}
