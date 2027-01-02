//! The Filesystem Folders view's folder-listing management (change
//! `add-filesystem-service`, tasks 8.9–8.11): the "Find in Library" settle
//! that loads every ancestor directory down to a track's parent folder, the
//! refresh that rereads every loaded listing, and the in-flight read fact.

use std::path::{Path, PathBuf};

use super::{FilesystemFolderPick, track_row_key};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_library::aggregate::music_members;
use crate::gui_core::gui_library::find::FindStep;
use crate::gui_core::gui_library::tabs::MusicDestination;

/// Settle "Find in Library" for a Filesystem track while `dest` is in plain
/// folder view (change `add-filesystem-service`, task 8.11): load every
/// ancestor directory from the library root down to the track's parent folder,
/// select the folder and track, and reveal the track row in the tree.
pub(in crate::gui_core::gui_library) fn settle_find(
    core: &mut GuiCore,
    dest: MusicDestination,
    member: MusicDestination,
    track_id: Option<&str>,
) -> FindStep {
    let Some(library) = member.library_ref(&core.app) else {
        return FindStep::Failed("Could not find a matching library for this item".into());
    };
    let Some(track_id) = track_id else {
        return FindStep::Failed("Track is no longer in this library".into());
    };
    let root = Path::new(&library.library_id);
    let track_path = Path::new(track_id);
    let Some(parent_dir) = track_path.parent() else {
        return FindStep::Failed("Track is no longer in this library".into());
    };
    let Ok(rel_parent) = parent_dir.strip_prefix(root) else {
        return FindStep::Failed("Track is no longer in this library".into());
    };

    // Build the chain of directories from `root` down to `parent_dir`.
    let mut chain = vec![library.library_id.clone()];
    let mut current = PathBuf::from(root);
    for component in rel_parent.components() {
        current.push(component);
        if let Some(text) = current.to_str() {
            chain.push(text.to_owned());
        }
    }

    for dir in &chain {
        core.app.ensure_filesystem_folder_entries(&library, dir);
        if core.app.filesystem_folder_failed(dir) {
            return FindStep::Failed("Could not load this folder".into());
        }
        if core.app.filesystem_folder_listing(dir).is_none() {
            return FindStep::Waiting;
        }
    }

    let parent_str = parent_dir.to_str().unwrap_or(&library.library_id);
    let has_track = core
        .app
        .filesystem_folder_listing(parent_str)
        .is_some_and(|listing| listing.tracks.iter().any(|track| track.id == track_id));
    if !has_track {
        return FindStep::Failed("Track is no longer in this library".into());
    }

    core.gui.filesystem_folder_selected.insert(
        dest,
        FilesystemFolderPick {
            library_idx: member.lib_idx,
            dir: parent_str.to_owned(),
            track_id: Some(track_id.to_owned()),
        },
    );
    FindStep::Ready {
        key: track_row_key(member.lib_idx, parent_str, track_id),
        expand: false,
    }
}

/// Refresh plain folder view for `dest`: reread each member's root folder and
/// every already-loaded sub-folder under it, keeping held listings painted
/// until the rereads land.
pub(in crate::gui_core::gui_library) fn refresh(
    app: &mut mbv_client_core::App,
    dest: MusicDestination,
) {
    for member in music_members(app, dest) {
        let Some(library) = member.library_ref(app) else {
            continue;
        };
        let mut dirs = app.filesystem_loaded_folder_dirs_under(&library.library_id);
        if !dirs.iter().any(|dir| dir == &library.library_id) {
            dirs.push(library.library_id.clone());
        }
        for dir in dirs {
            app.refetch_filesystem_folder_entries(&library, &dir);
        }
    }
}

/// Whether any folder read for `dest` is currently in flight in plain folder
/// view.
#[must_use]
pub(in crate::gui_core::gui_library) fn is_refreshing(
    app: &mbv_client_core::App,
    dest: MusicDestination,
) -> bool {
    music_members(app, dest).into_iter().any(|member| {
        let Some(library) = member.library_ref(app) else {
            return false;
        };
        app.filesystem_folder_loading(&library.library_id)
            || app
                .filesystem_loaded_folder_dirs_under(&library.library_id)
                .iter()
                .any(|dir| app.filesystem_folder_loading(dir))
    })
}

/// The row's duration as `h:mm:ss` or `m:ss`, empty for a zero length.
pub(super) fn format_duration(secs: u64) -> String {
    if secs == 0 {
        return String::new();
    }
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}
