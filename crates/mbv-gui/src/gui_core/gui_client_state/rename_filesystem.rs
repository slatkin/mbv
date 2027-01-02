//! The window-modal Filesystem rename dialog (change
//! `filesystem-item-rename-delete`, task 3.1, design D5): the open that
//! holds the target under a fresh request id, and the commit and cancel
//! answers the window's dialog sends through `CoreInput`, with the name
//! validation that keeps a refused dialog open so the user can correct it.

use mbv_client_core::dispatch::notify::ToastSeverity;
use mbv_ui_model::filesystem::FilesystemItemTarget;

use super::overlay::GuiOverlay;
use super::state::GuiClientState;
use crate::gui_core::GuiCore;

/// Whether a proposed rename name is invalid: blank, holding a path
/// separator or a NUL, or naming the `.` or `..` directory entries — the
/// same rule the disk seam and `App::spawn_rename_filesystem_item` apply,
/// checked here so a refused name keeps the dialog open instead of closing
/// it behind an error toast.
fn rename_name_invalid(name: &str) -> bool {
    name.trim().is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || name == "."
        || name == ".."
}

/// Open the window-modal rename dialog over `target` on the GUI Client state
/// (design D5). The open replaces any open non-modal overlay — the row menu a
/// Rename entry was chosen from above all — and a modal keeps its slot: the
/// daemon-lost dialog blocks every other input until a choice runs, and the
/// shared confirmation holds an action that a silent replace would drop
/// unanswered, so neither yields to the rename. Each open mints a fresh
/// `request_id`, which the dialog's commit and cancel answers name, so an
/// answer a closed dialog sent late drops against a later dialog instead of
/// renaming its target.
pub(crate) fn open_rename_filesystem_overlay(
    gui: &mut GuiClientState,
    target: FilesystemItemTarget,
) {
    if matches!(
        gui.overlay,
        Some(GuiOverlay::DaemonLost(_) | GuiOverlay::Confirm(_))
    ) {
        return;
    }
    gui.rename_nonce = gui.rename_nonce.saturating_add(1);
    let request_id = gui.rename_nonce;
    gui.overlay = Some(GuiOverlay::RenameFilesystem { request_id, target });
}

impl GuiCore {
    /// Open the window-modal rename dialog over `target` (design D5). The
    /// open replaces any open non-modal overlay — the row menu a Rename
    /// entry was chosen from above all — and a modal keeps its slot: the
    /// daemon-lost dialog blocks every other input until a choice runs, and
    /// the shared confirmation holds an action that a silent replace would
    /// drop unanswered, so neither yields to the rename. Each open mints a
    /// fresh `request_id`, which the dialog's commit and cancel answers
    /// name, so an answer a closed dialog sent late drops against a later
    /// dialog instead of renaming its target.
    pub fn open_gui_rename_filesystem(&mut self, target: FilesystemItemTarget) {
        open_rename_filesystem_overlay(&mut self.gui, target);
    }

    /// The rename dialog's commit answer (`CoreInput::CommitFilesystemRename`,
    /// design D5). A `request_id` that names no open rename dialog — a stale
    /// answer from a closed one — drops. An unchanged name closes the dialog
    /// without touching disk. An invalid name flashes the error toast and
    /// keeps the dialog open and focused, so the user can correct it. Any
    /// other name closes the dialog and runs the App's rename worker, which
    /// re-validates the name and the target's eligibility itself.
    pub(crate) fn commit_gui_filesystem_rename(&mut self, request_id: u64, name: String) {
        let target = match &self.gui.overlay {
            Some(GuiOverlay::RenameFilesystem {
                request_id: open_id,
                target,
            }) if *open_id == request_id => target.clone(),
            _ => return,
        };
        if name == target.editable_name() {
            self.gui.overlay = None;
            return;
        }
        if rename_name_invalid(&name) {
            self.app
                .flash("Invalid name".to_string(), ToastSeverity::Error);
            return;
        }
        self.gui.overlay = None;
        self.app.spawn_rename_filesystem_item(target, name);
    }

    /// The rename dialog's cancel answer (`CoreInput::CancelFilesystemRename`,
    /// design D5): a `request_id` matching the open dialog closes it, and a
    /// stale one drops.
    pub(crate) fn cancel_gui_filesystem_rename(&mut self, request_id: u64) {
        if matches!(
            &self.gui.overlay,
            Some(GuiOverlay::RenameFilesystem {
                request_id: open_id,
                ..
            }) if *open_id == request_id
        ) {
            self.gui.overlay = None;
        }
    }
}
