//! The Filesystem folder read (change `add-filesystem-service`, task 7.1): one
//! `metadata` call for each added folder, off the core thread, so the state the
//! spec derives from the folders lands without a frame waiting on a mount
//! (spec `filesystem-service` *Folder reads are bounded and their failures are
//! reported*).
//!
//! The worker always sends one completion before it exits; the drain
//! generation-gates it.

use crate::app::state::service_runtime::FolderStatus;
use crate::app::state::service_setup::CompletionGuard;
use mbv_core::service_runtime::SetupGeneration;
use std::path::PathBuf;

/// One Filesystem folder read's answer: the generation it was issued under and
/// each folder with whether it can be read, in the order the configuration
/// saved them.
pub(in crate::app) struct FilesystemFolderCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) folders: Vec<FolderStatus>,
}

/// Read `folders` with one `metadata` call each. A folder that is gone, may not
/// be read, or is not a directory answers unreadable and never stops the other
/// folders' reads, so one absent mount cannot hide a library that is present.
pub(in crate::app) fn start_filesystem_folder_read(
    folders: Vec<PathBuf>,
    generation: SetupGeneration,
    guard: CompletionGuard<FilesystemFolderCompletion>,
) {
    std::thread::spawn(move || {
        let folders = folders
            .into_iter()
            .map(|path| {
                let readable = path.is_dir();
                if !readable {
                    tracing::warn!(
                        name: "startup.filesystem.folder.unreadable",
                        target: "startup",
                        folder = %path.display(),
                        "an added Filesystem folder cannot be read; its libraries stay empty"
                    );
                }
                FolderStatus { path, readable }
            })
            .collect();
        guard.answer(FilesystemFolderCompletion {
            generation,
            folders,
        });
    });
}
