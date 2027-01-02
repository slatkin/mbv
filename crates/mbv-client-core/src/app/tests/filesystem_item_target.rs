//! The Filesystem item eligibility gate and the rename/Trash seam (change
//! `filesystem-item-rename-delete`, task 2.2, design D2/D3): a local file and
//! a sub-folder of a readable added folder are eligible; a library root, a
//! nested added folder and each folder that contains one, another machine's
//! track, a disabled Service, and a removed or unreadable folder are not. The
//! `nothing()` seam answers every mutation without touching a disk or the OS
//! Trash.

use super::*;
use mbv_config::Service;
use mbv_queue::FilesystemQueueItem;
use mbv_ui_model::filesystem::{FilesystemEntryKind, FilesystemItemTarget};
use std::path::PathBuf;

/// The one added folder these tests resolve against.
const ROOT: &str = "/library/music";

/// A stub `App` whose Filesystem Service is enabled with the added folders
/// `folders`, each readable as its own flag says.
fn app_with_folder_statuses(folders: &[(&str, bool)]) -> App {
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(folders);
    app
}

/// The queue item a track row carries, built as the queue builds it.
fn queue_item(origin: &str, library: &str, path: &str) -> FilesystemQueueItem {
    FilesystemQueueItem {
        origin: origin.to_owned(),
        library: library.to_owned(),
        path: path.to_owned(),
        title: "One".to_owned(),
        artist: "De La Soul".to_owned(),
        album: "First Album".to_owned(),
        duration_secs: Some(120),
        extension: "flac".to_owned(),
        share: None,
    }
}

/// The target a file at `path` inside [`ROOT`] resolves to.
fn file_target(path: &str) -> FilesystemItemTarget {
    FilesystemItemTarget {
        library: ROOT.to_owned(),
        path: path.to_owned(),
        kind: FilesystemEntryKind::File,
    }
}

/// Contract (design D2): a file inside a readable added folder is eligible,
/// and the target names the folder, the absolute path, and the file kind.
#[test]
fn a_local_file_is_eligible() {
    let app = app_with_folder_statuses(&[(ROOT, true)]);
    let path = format!("{ROOT}/De La Soul/First Album/1-01 One.flac");

    assert_eq!(
        app.filesystem_item_target(ROOT, &path, FilesystemEntryKind::File),
        Some(file_target(&path))
    );
}

/// Contract (design D2): a sub-folder strictly inside a readable added folder
/// is eligible as a Directory target, and so is a file directly under the
/// root.
#[test]
fn a_sub_folder_is_eligible() {
    let app = app_with_folder_statuses(&[(ROOT, true)]);
    let dir = format!("{ROOT}/De La Soul");

    assert_eq!(
        app.filesystem_item_target(ROOT, &dir, FilesystemEntryKind::Directory),
        Some(FilesystemItemTarget {
            library: ROOT.to_owned(),
            path: dir.clone(),
            kind: FilesystemEntryKind::Directory,
        })
    );
    let direct = format!("{ROOT}/one.flac");
    assert_eq!(
        app.filesystem_item_target(ROOT, &direct, FilesystemEntryKind::File),
        Some(file_target(&direct))
    );
}

/// Contract (design D2): the added folder's own root is not strictly inside
/// itself, so it offers no rename or delete.
#[test]
fn a_library_root_is_rejected() {
    let app = app_with_folder_statuses(&[(ROOT, true)]);

    assert_eq!(
        app.filesystem_item_target(ROOT, ROOT, FilesystemEntryKind::Directory),
        None
    );
}

/// Contract (design D2): a path outside the library is rejected, and so is one
/// that starts inside it but carries a `..` component, which a component-wise
/// prefix check alone would accept.
#[test]
fn a_path_outside_the_library_is_rejected() {
    let app = app_with_folder_statuses(&[(ROOT, true)]);

    assert_eq!(
        app.filesystem_item_target(ROOT, "/etc/passwd", FilesystemEntryKind::File),
        None
    );
    assert_eq!(
        app.filesystem_item_target(
            ROOT,
            &format!("{ROOT}/../music/one.flac"),
            FilesystemEntryKind::File
        ),
        None
    );
}

/// Contract (design D2): an added folder nested inside another added folder
/// offers no rename or delete, whether it is addressed through the outer
/// folder or through its own.
#[test]
fn a_nested_added_folder_is_rejected() {
    let nested = format!("{ROOT}/nested");
    let app = app_with_folder_statuses(&[(ROOT, true), (nested.as_str(), true)]);

    assert_eq!(
        app.filesystem_item_target(ROOT, &nested, FilesystemEntryKind::Directory),
        None,
        "the nested folder equals an added folder"
    );
    assert_eq!(
        app.filesystem_item_target(&nested, &nested, FilesystemEntryKind::Directory),
        None,
        "the nested folder is its own library root"
    );
}

/// Contract (design D2): a folder that contains a nested added folder offers
/// no rename or delete, even when it is not itself added, while a file beside
/// the nested folder stays eligible.
#[test]
fn a_parent_of_a_nested_added_folder_is_rejected() {
    let nested = format!("{ROOT}/a/b");
    let app = app_with_folder_statuses(&[(ROOT, true), (nested.as_str(), true)]);

    assert_eq!(
        app.filesystem_item_target(ROOT, &format!("{ROOT}/a"), FilesystemEntryKind::Directory),
        None,
        "the added folder {nested} is inside {ROOT}/a"
    );
    let direct = format!("{ROOT}/one.flac");
    assert_eq!(
        app.filesystem_item_target(ROOT, &direct, FilesystemEntryKind::File),
        Some(file_target(&direct)),
        "a file that contains no added folder stays eligible"
    );
}

/// Contract (design D2): the added-folder check counts every added folder,
/// readable or not, so an unreadable nested folder still blocks the folders
/// around it.
#[test]
fn an_unreadable_added_folder_still_blocks_its_parents() {
    let nested = format!("{ROOT}/a/b");
    let app = app_with_folder_statuses(&[(ROOT, true), (nested.as_str(), false)]);

    assert_eq!(
        app.filesystem_item_target(ROOT, &format!("{ROOT}/a"), FilesystemEntryKind::Directory),
        None,
        "an added folder blocks its parents whether or not it can be read"
    );
    assert_eq!(
        app.filesystem_item_target(ROOT, &nested, FilesystemEntryKind::Directory),
        None,
        "the unreadable nested folder is refused through the outer library"
    );
}

/// Contract (design D2): a track another machine holds names no local target.
#[test]
fn another_machines_track_is_rejected() {
    let app = app_with_folder_statuses(&[(ROOT, true)]);

    assert_eq!(
        app.filesystem_item_target_for_queue_item(&queue_item(
            "another-machine",
            ROOT,
            "De La Soul/First Album/1-01 One.flac"
        )),
        None
    );
}

/// Contract (design D2): a disabled Filesystem Service offers no target, even
/// with a readable added folder, for a listed path and a queued track alike.
#[test]
fn a_disabled_service_is_rejected() {
    let mut app = app_with_folder_statuses(&[(ROOT, true)]);
    app.config_for_test(|config| config.set_service_enabled(Service::Filesystem, false));
    let origin = app.filesystem_origin().to_owned();

    assert_eq!(
        app.filesystem_item_target(ROOT, &format!("{ROOT}/one.flac"), FilesystemEntryKind::File),
        None
    );
    assert_eq!(
        app.filesystem_item_target_for_queue_item(&queue_item(&origin, ROOT, "one.flac")),
        None
    );
}

/// Contract (design D2): a folder that is no longer added, and one that cannot
/// be read, name no target.
#[test]
fn a_removed_or_unreadable_folder_is_rejected() {
    let app = app_with_folder_statuses(&[(ROOT, true)]);

    assert_eq!(
        app.filesystem_item_target(
            "/library/gone",
            "/library/gone/one.flac",
            FilesystemEntryKind::File
        ),
        None,
        "a folder that is not added names no target"
    );

    let app = app_with_folder_statuses(&[(ROOT, false)]);
    let origin = app.filesystem_origin().to_owned();
    assert_eq!(
        app.filesystem_item_target(ROOT, &format!("{ROOT}/one.flac"), FilesystemEntryKind::File),
        None,
        "a folder that cannot be read names no target"
    );
    assert_eq!(
        app.filesystem_item_target_for_queue_item(&queue_item(&origin, ROOT, "one.flac")),
        None
    );
}

/// Contract (design D2): a queued track of this machine resolves to its file
/// target, joining the library folder with its relative path.
#[test]
fn a_local_queue_track_is_eligible() {
    let app = app_with_folder_statuses(&[(ROOT, true)]);
    let origin = app.filesystem_origin().to_owned();

    assert_eq!(
        app.filesystem_item_target_for_queue_item(&queue_item(
            &origin,
            ROOT,
            "De La Soul/First Album/1-01 One.flac"
        )),
        Some(file_target(&format!(
            "{ROOT}/De La Soul/First Album/1-01 One.flac"
        )))
    );
}

/// Contract (design D2): a queue item whose relative path is absolute names no
/// target — an absolute path would replace the library folder on join and land
/// inside it — and neither does one that carries a `..` component.
#[test]
fn a_queue_track_with_an_absolute_or_parent_path_is_rejected() {
    let app = app_with_folder_statuses(&[(ROOT, true)]);
    let origin = app.filesystem_origin().to_owned();

    assert_eq!(
        app.filesystem_item_target_for_queue_item(&queue_item(
            &origin,
            ROOT,
            &format!("{ROOT}/one.flac")
        )),
        None,
        "an absolute item path is refused before the join replaces the library"
    );
    assert_eq!(
        app.filesystem_item_target_for_queue_item(&queue_item(&origin, ROOT, "../one.flac")),
        None,
        "a .. component is refused before the join"
    );
}

/// Contract (task 2.2, design D3): the `nothing()` seam answers every mutation
/// with a no-op, so a stub session never touches a real disk or the OS Trash.
#[test]
fn the_nothing_seam_answers_without_touching_disk() {
    let reads = crate::app::state::service_setup::FilesystemMusicReads::nothing();
    let entry = mbv_filesystem::LibraryEntry {
        library: PathBuf::from(ROOT),
        path: PathBuf::from(format!("{ROOT}/one.flac")),
    };

    let renamed = (reads.rename)(&[], &entry, "new name")
        .expect("the nothing() rename stub should answer Ok, touching no disk");
    assert_eq!(
        renamed, entry.path,
        "the stub rename is the unchanged-name no-op"
    );

    let outcome = (reads.trash)(&[], std::slice::from_ref(&entry))
        .expect("the nothing() trash stub should answer Ok, touching no OS Trash");
    assert_eq!(
        outcome,
        mbv_filesystem::TrashBatchOutcome {
            trashed: Vec::new(),
            failed: Vec::new()
        },
        "the stub trash answers an empty outcome"
    );
}
