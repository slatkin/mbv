//! The Filesystem row menu entries and action running (change
//! `filesystem-item-rename-delete`, tasks 4.1-4.3, design D4 items 2-7): the
//! Folders-view row's entries, the Home row's entries, the shared GUI step
//! that runs the rename and delete actions, and the destructive-tone flag.

use mbv_queue::FilesystemQueueItem;
use mbv_ui_model::context_menu::{ContextAction, ContextMenuEntry};
use mbv_ui_model::filesystem::FilesystemEntryKind;

use super::super::item_actions::GuiLibraryMenuTarget;
use super::music_entry;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// The shared GUI step for the Filesystem rename and delete actions (change
/// `filesystem-item-rename-delete`, task 4.1, design D4 item 7): the core's
/// shared executor names no overlay, so both actions are documented no-ops
/// there — the GUI opens the rename dialog and calls the delete request
/// itself. Returns whether the action was one of the two, so the caller's own
/// match never sees them.
pub(crate) fn run_filesystem_context_action(
    app: &mut App,
    gui: &mut GuiClientState,
    action: &ContextAction,
) -> bool {
    match action {
        ContextAction::FilesystemRename(target) => {
            crate::gui_core::gui_client_state::open_rename_filesystem_overlay(gui, target.clone());
            true
        }
        ContextAction::FilesystemDelete(targets) => {
            app.request_delete_filesystem_items(targets.clone());
            true
        }
        _ => false,
    }
}

/// The `MusicLibraryRef` a Filesystem folder row names (change
/// `filesystem-item-rename-delete`): the row's own member library, so the
/// fetch never reads the tab the window shows last.
pub(super) fn filesystem_folder_library_ref(
    dest: &crate::gui_core::gui_library::tabs::MusicDestination,
    library_root: &str,
) -> mbv_music_model::MusicLibraryRef {
    mbv_music_model::MusicLibraryRef {
        service: dest.service,
        library_id: library_root.to_owned(),
    }
}

/// Run a Filesystem Folders-view row's playback entry (change
/// `filesystem-item-rename-delete`, task 4.1, design D4 item 7): Play and
/// Shuffle run the folder play path (Shuffle with shuffle on), and Enqueue
/// runs the folder enqueue path, inside the row's own member library. Any
/// other action changes nothing.
pub(super) fn run_filesystem_folder_playback(
    app: &mut App,
    action: &ContextAction,
    target: &GuiLibraryMenuTarget,
) {
    let GuiLibraryMenuTarget::FilesystemFolder {
        dest,
        library_root,
        dir,
        track_id,
    } = target
    else {
        return;
    };
    let library = filesystem_folder_library_ref(dest, library_root);
    match action {
        ContextAction::Play => {
            app.play_filesystem_folder(&library, dir, track_id.as_deref(), false);
        }
        ContextAction::ShuffleMusicRow => {
            app.play_filesystem_folder(&library, dir, track_id.as_deref(), true);
        }
        ContextAction::Enqueue => {
            app.enqueue_filesystem_folder(&library, dir, track_id.as_deref(), false, None);
        }
        _ => {}
    }
}

/// The Filesystem Folders-view row's entries (change
/// `filesystem-item-rename-delete`, task 4.1, design D4 item 2): a folder row
/// offers Play All, Shuffle, and Enqueue; a track row offers Play and Enqueue.
/// Both append Rename and Delete when `App::filesystem_item_target` answers a
/// target — a top-level aggregated library root row fails the gate (the root
/// is not strictly inside itself), so it omits them while sub-folders and
/// tracks include them.
pub(super) fn filesystem_folder_entries(
    app: &App,
    library_root: &str,
    dir: &str,
    track_id: Option<&str>,
) -> Vec<ContextMenuEntry> {
    let mut entries = Vec::new();
    let target = if let Some(track_id) = track_id {
        entries.push(music_entry("Play", ContextAction::Play));
        entries.push(music_entry("Enqueue", ContextAction::Enqueue));
        app.filesystem_item_target(library_root, track_id, FilesystemEntryKind::File)
    } else {
        entries.push(music_entry("Play All", ContextAction::Play));
        entries.push(music_entry("Shuffle", ContextAction::ShuffleMusicRow));
        entries.push(music_entry("Enqueue", ContextAction::Enqueue));
        app.filesystem_item_target(library_root, dir, FilesystemEntryKind::Directory)
    };
    if let Some(target) = target {
        entries.extend(
            mbv_ui_model::context_menu::filesystem_rename_delete_entries(
                &target, "Rename", "Delete",
            ),
        );
    }
    entries
}

/// The Filesystem Home row's entries (change `filesystem-item-rename-delete`,
/// task 4.3, design D4 item 5): Play and Enqueue, plus Rename and Delete when
/// `App::filesystem_item_target_for_queue_item` answers a target — a
/// remote/shared track, a disabled Service, or a removed folder omits them.
pub(super) fn filesystem_home_entries(
    app: &App,
    track: &FilesystemQueueItem,
) -> Vec<ContextMenuEntry> {
    let mut entries = vec![
        music_entry("Play", ContextAction::Play),
        music_entry("Enqueue", ContextAction::Enqueue),
    ];
    if let Some(target) = app.filesystem_item_target_for_queue_item(track) {
        entries.extend(
            mbv_ui_model::context_menu::filesystem_rename_delete_entries(
                &target, "Rename", "Delete",
            ),
        );
    }
    entries
}

/// Whether the entry paints in the canvas's destructive tone (change
/// `filesystem-item-rename-delete`, task 4.1): a Filesystem Delete moves items
/// to Trash, so it paints the destructive tone under a divider, matching the
/// Queue row menu's removals. The flag derives from the action, never from the
/// label or the position.
pub(super) fn is_destructive_entry(entry: &ContextMenuEntry) -> bool {
    matches!(
        entry.action.as_ref(),
        Some(ContextAction::FilesystemDelete(_))
    )
}
