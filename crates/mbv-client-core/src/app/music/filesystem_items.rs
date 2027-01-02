//! The Filesystem item eligibility gate (change `filesystem-item-rename-delete`,
//! task 2.2, design D2): one place decides whether a rename or a Trash move may
//! target a Filesystem library item, so every list surface — Folders, Grouped,
//! Queue, Home, and a Library multi-selection — offers Rename and Delete under
//! the same rule.
//!
//! The gate reads only the configuration and the folder runtime; it touches no
//! disk. The mutation itself runs through the `FilesystemMusicReads` seam on a
//! worker thread (design D3).

use std::path::{Component, Path, PathBuf};

use mbv_config::Service;
use mbv_queue::FilesystemQueueItem;
use mbv_ui_model::filesystem::{FilesystemEntryKind, FilesystemItemTarget};

use crate::app::dispatch::notify::ToastSeverity;
use crate::app::state::events::{LibEvent, MusicEvent};
use crate::app::{App, ConfirmAction, ConfirmModal};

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

    /// Every added Filesystem folder, readable or not, as the disk mutation
    /// seam takes them (change `filesystem-item-rename-delete`, task 2.3,
    /// design D3): the containment check inside `mbv_filesystem` refuses a
    /// target that is, or contains, any added folder, so the list is the whole
    /// configured set and not only the readable one.
    pub(in crate::app) fn filesystem_added_folders(&self) -> Vec<PathBuf> {
        self.filesystem_runtime
            .folders
            .iter()
            .map(|folder| folder.path.clone())
            .collect()
    }

    /// Ask the Client to open the rename dialog over `target` (change
    /// `filesystem-item-rename-delete`, design D5). Re-validates eligibility
    /// through [`App::filesystem_item_target`]; when `target` is no longer
    /// eligible, nothing happens.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    pub fn request_rename_filesystem_item(&mut self, target: FilesystemItemTarget) {
        if self
            .filesystem_item_target(&target.library, &target.path, target.kind)
            .is_none()
        {
            return;
        }
        self.open_rename_filesystem_dialog(target);
    }

    /// Ask the user to confirm moving `targets` to Trash (change
    /// `filesystem-item-rename-delete`, task 2.3, design D3). Every target is
    /// re-validated through [`App::filesystem_item_target`]; when none is
    /// eligible, nothing happens. The confirmation message counts each
    /// outermost path once, so a folder and a track inside it read as one item.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    pub fn request_delete_filesystem_items(&mut self, targets: Vec<FilesystemItemTarget>) {
        let eligible: Vec<FilesystemItemTarget> = targets
            .into_iter()
            .filter(|target| {
                self.filesystem_item_target(&target.library, &target.path, target.kind)
                    .is_some()
            })
            .collect();
        if eligible.is_empty() {
            return;
        }
        // Count each outermost path once for the display message: a folder and
        // a track inside it move as one Trash operation, as the batch dedup in
        // `mbv_filesystem::trash_entries_with` does.
        let count =
            mbv_filesystem::outermost_path_indices(&eligible, |target| Path::new(&target.path))
                .len();
        let message = format!(
            "Move {} item{} to Trash?",
            count,
            if count == 1 { "" } else { "s" }
        );
        self.ask_confirm(ConfirmModal::two_button(
            message,
            "Move to Trash",
            "Cancel",
            ConfirmAction::DeleteFilesystemItems(eligible),
        ));
    }

    /// Spawn the worker that renames one Filesystem item (change
    /// `filesystem-item-rename-delete`, task 2.3, design D3). The name is
    /// validated up front so an invalid draft gives immediate feedback, an
    /// unchanged name is a no-op, and the target is re-validated through
    /// [`App::filesystem_item_target`] before anything runs. The disk operation
    /// runs on a worker thread through the `rename` seam; after it, the worker
    /// increases the change counter and sends `MusicEvent::FilesystemRenamed`.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    pub fn spawn_rename_filesystem_item(&mut self, target: FilesystemItemTarget, new_name: String) {
        // Lightweight name validation up front, matching the disk seam's own
        // check, so an invalid draft never reaches a worker thread.
        if mbv_filesystem::rename_name_invalid(&new_name) {
            self.flash("Invalid name".to_string(), ToastSeverity::Error);
            return;
        }
        if new_name == target.editable_name() {
            return;
        }
        if self
            .filesystem_item_target(&target.library, &target.path, target.kind)
            .is_none()
        {
            self.flash(
                "This item can no longer be renamed".to_string(),
                ToastSeverity::Error,
            );
            return;
        }
        let added_folders = self.filesystem_added_folders();
        let generation = self.filesystem_runtime.gate.generation();
        let reads = self.filesystem_music.reads();
        let entry = mbv_filesystem::LibraryEntry {
            library: PathBuf::from(&target.library),
            path: PathBuf::from(&target.path),
        };
        let tx = self.inbox.library_sender();
        std::thread::spawn(move || {
            let result = (reads.rename)(&added_folders, &entry, &new_name);
            // Increase the affected library counters only when the rename
            // succeeded and before the event is sent, so a list read that
            // overlapped the rename reads again instead of sending stale rows
            // (design D3), while a failed rename disturbs nothing.
            if let Ok(new_path) = &result {
                reads.note_change_for_paths(
                    &added_folders,
                    &[entry.path.as_path(), new_path.as_path()],
                );
            }
            let _ = tx.send(LibEvent::Music(MusicEvent::FilesystemRenamed {
                generation,
                target,
                result,
            }));
        });
    }
}
