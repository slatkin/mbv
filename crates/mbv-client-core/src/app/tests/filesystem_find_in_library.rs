//! "Find in Library" on a queued Filesystem track (change
//! `add-filesystem-service`, task 8.7, design D4): the item's own folder and its
//! path there resolve the folder, the group, and the album with no disk read,
//! and the landing is held for the Client. A track another machine holds, and
//! one whose folder is no longer added, raises the library error and leaves the
//! active tab and any held landing unchanged.

use super::*;
use mbv_music_model::MusicService;
use mbv_queue::{FilesystemQueueItem, QueueItem};
use mbv_ui_model::context_menu::FindInLibraryRequest;

/// The one added folder these tests resolve against.
pub(super) const ROOT: &str = "/library/music";

/// The queue action one Filesystem track's menu entry carries, built exactly as
/// the queue row menu builds it.
fn find_in_library(origin: &str, library: &str, path: &str) -> ContextAction {
    let item = FilesystemQueueItem {
        origin: origin.to_owned(),
        library: library.to_owned(),
        path: path.to_owned(),
        title: "One".to_owned(),
        artist: "De La Soul".to_owned(),
        album: "First Album".to_owned(),
        duration_secs: Some(120),
        extension: "flac".to_owned(),
        share: None,
    };
    ContextAction::FindInLibrary(
        FindInLibraryRequest::from_queue_item(&QueueItem::Filesystem(Box::new(item)))
            .expect("a Filesystem track names its own library"),
    )
}

/// A stub `App` whose Filesystem Service is Ready with the one readable folder
/// [`ROOT`].
pub(super) fn app_with_one_folder() -> App {
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(ROOT, true)]);
    app
}

/// The target a file at `path` inside [`ROOT`] resolves to.
pub(super) fn file_target(path: &str) -> mbv_ui_model::filesystem::FilesystemItemTarget {
    mbv_ui_model::filesystem::FilesystemItemTarget {
        library: ROOT.to_owned(),
        path: path.to_owned(),
        kind: mbv_ui_model::filesystem::FilesystemEntryKind::File,
    }
}

/// Contract (spec `item-library-navigation`, *A Filesystem queue item navigates
/// to its album*, scenario *Find in Library on a Filesystem track*): the item's
/// folder, its group, and its album resolve from its own path, with no library
/// error.
#[test]
fn a_listed_folder_holds_the_landing_its_path_names() {
    let mut app = app_with_one_folder();
    let origin = app.filesystem_origin().to_owned();

    app.execute_context_action(
        Some(find_in_library(
            &origin,
            ROOT,
            "De La Soul/First Album/1-01 One.flac",
        )),
        None,
    );

    assert_eq!(
        app.take_pending_library_find(),
        Some(crate::app::state::events::LibraryFindTarget::Music {
            service: MusicService::Filesystem,
            lib_idx: 0,
            group_id: Some(format!("{ROOT}/De La Soul")),
            artist_id: None,
            artist_name: None,
            album_id: Some(format!("{ROOT}/De La Soul/First Album")),
            track_id: Some(format!("{ROOT}/De La Soul/First Album/1-01 One.flac")),
        }),
        "the resolved target names the folder, group, album, and track"
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "a listed folder raises no library error"
    );
}

/// Design D4: the album-only shape reads no group level, so the folder that
/// holds the track is the album itself.
#[test]
fn an_album_only_folder_names_no_group() {
    let mut app = app_with_one_folder();
    app.config_for_test(|config| config.filesystem.music.levels = vec!["album".to_owned()]);
    let origin = app.filesystem_origin().to_owned();

    app.execute_context_action(
        Some(find_in_library(&origin, ROOT, "First Album/1-01 One.flac")),
        None,
    );

    assert_eq!(
        app.take_pending_library_find(),
        Some(crate::app::state::events::LibraryFindTarget::Music {
            service: MusicService::Filesystem,
            lib_idx: 0,
            group_id: None,
            artist_id: None,
            artist_name: None,
            album_id: Some(format!("{ROOT}/First Album")),
            track_id: Some(format!("{ROOT}/First Album/1-01 One.flac")),
        })
    );
}

/// Contract (spec `item-library-navigation`, *A Filesystem queue item navigates
/// to its album*, scenario *The folder is not added*): the library error is
/// raised and the active tab and the held landing stay unchanged.
#[test]
fn a_removed_folder_raises_the_library_error_and_changes_nothing() {
    let mut app = app_with_one_folder();
    let origin = app.filesystem_origin().to_owned();

    app.execute_context_action(
        Some(find_in_library(
            &origin,
            "/library/gone",
            "First Album/1-01 One.flac",
        )),
        None,
    );

    assert!(
        matches!(app.try_recv_lib_event(), Some(LibEvent::Error(_))),
        "a folder that is no longer added is the library-error path"
    );
    assert_eq!(
        app.active_tab(),
        TabSelection::Home,
        "the active tab is unchanged"
    );
    assert_eq!(
        app.take_pending_library_find(),
        None,
        "no target is held for a folder that is gone"
    );
}

/// Contract (spec `item-library-navigation`, *A Filesystem queue item navigates
/// to its album*, scenario *A track from another machine*): a track whose file
/// another machine holds raises the library error and changes nothing, because
/// no folder of this machine holds it.
#[test]
fn another_machines_track_raises_the_library_error() {
    let mut app = app_with_one_folder();

    app.execute_context_action(
        Some(find_in_library(
            "another-machine",
            ROOT,
            "De La Soul/First Album/1-01 One.flac",
        )),
        None,
    );

    assert!(matches!(app.try_recv_lib_event(), Some(LibEvent::Error(_))));
    assert_eq!(app.active_tab(), TabSelection::Home);
    assert_eq!(app.take_pending_library_find(), None);
}
