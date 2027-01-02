//! The Filesystem rename level-warming flow (PR 1178 review, item 2): which
//! renamed directories warm their new path as a group level, and which do
//! not. Split from `filesystem_rename_delete` to keep that file within its
//! line ceiling.
//!
//! Every mutation runs through the `nothing()` seam or a test-installed stub,
//! so no test touches a real disk or the OS Trash.

use super::filesystem_find_in_library::{ROOT, app_with_one_folder as app_with_root};
use super::filesystem_rename_delete::{assert_level_requeued, library, seed_group_shape};
use super::*;
use crate::app::music::music_level_key;
use crate::app::state::app_struct::LevelFillState;
use std::path::PathBuf;

/// Contract (PR 1178 review, item 2): renaming an album folder in the group
/// shape re-queues the affected group level but does not warm the album
/// folder's new path as a group level; only a renamed group folder itself
/// warms its new path.
#[test]
fn renaming_an_album_folder_does_not_warm_it_as_a_group_level() {
    let mut app = app_with_root();
    let (affected, unrelated) = seed_group_shape(&mut app);
    let old_path = format!("{ROOT}/Rock/Album");
    let new_path = format!("{ROOT}/Rock/Renamed");
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemRenamed {
            generation,
            target: mbv_ui_model::filesystem::FilesystemItemTarget {
                library: ROOT.to_owned(),
                path: old_path.clone(),
                kind: mbv_ui_model::filesystem::FilesystemEntryKind::Directory,
            },
            result: Ok(PathBuf::from(&new_path)),
        }),
        None,
    );

    // The affected group level is re-queued, the unrelated level stays Filled.
    assert_level_requeued(&app, &affected, &unrelated);
    // The album folder's new path is not warmed as a group level: it was not
    // a cached group folder before the rename.
    let album_level = music_level_key(&library(), &new_path);
    assert!(
        !matches!(
            app.album_artist_levels.get(&album_level),
            Some(LevelFillState::Loading { .. })
        ),
        "the album folder's new path is not warmed as a group level"
    );
}

/// Contract (PR 1178 review, item 2): renaming a cached group folder itself
/// does warm its new path as a group level, so the level fill resolves under
/// the new path before the groups refetch lands.
#[test]
fn renaming_a_group_folder_warms_its_new_path_as_a_group_level() {
    let mut app = app_with_root();
    let (affected, unrelated) = seed_group_shape(&mut app);
    let old_path = format!("{ROOT}/Rock");
    let new_path = format!("{ROOT}/Roll");
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemRenamed {
            generation,
            target: mbv_ui_model::filesystem::FilesystemItemTarget {
                library: ROOT.to_owned(),
                path: old_path.clone(),
                kind: mbv_ui_model::filesystem::FilesystemEntryKind::Directory,
            },
            result: Ok(PathBuf::from(&new_path)),
        }),
        None,
    );

    // The old group level is re-queued, the unrelated level stays Filled.
    assert_level_requeued(&app, &affected, &unrelated);
    // The new group folder path is also warmed as a level.
    let new_level = music_level_key(&library(), &new_path);
    assert!(
        matches!(
            app.album_artist_levels.get(&new_level),
            Some(LevelFillState::Loading { .. })
        ),
        "the renamed group folder's new path is warmed as a group level"
    );
}
