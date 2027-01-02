//! The Filesystem rename/delete event flow (change `filesystem-item-rename-delete`,
//! task 2.3, dispatch 4c): the confirm dispatch, the generation fence, the D6
//! cache invalidation and refresh, the change counter, the mutation notice, and
//! the Bound queue preservation.
//!
//! Every mutation runs through the `nothing()` seam or a test-installed stub,
//! so no test touches a real disk or the OS Trash.

use super::filesystem_find_in_library::{ROOT, app_with_one_folder as app_with_root, file_target};
use super::output_handoff::key;
use super::*;
use crate::app::music::music_level_key;
use crate::app::state::app_struct::LevelFillState;
use crate::app::state::service_setup::FilesystemMusicReads;
use mbv_config::Service;
use mbv_filesystem::{FilesystemError, TrashBatchOutcome};
use mbv_music_model::{MusicGroup, MusicKey, MusicLibraryRef, MusicService, MusicTrack};
use mbv_ui_msg::Key;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How long a landing waits for the worker's own event: the bound only fails
/// a worker that never sends.
const LANDING_BOUND: Duration = Duration::from_secs(5);

/// The library identity of [`ROOT`].
pub(super) fn library() -> MusicLibraryRef {
    MusicLibraryRef {
        service: MusicService::Filesystem,
        library_id: ROOT.to_owned(),
    }
}

/// The pending overlay's confirm action, when a confirm modal is up.
fn pending_confirm_action(app: &App) -> Option<ConfirmAction> {
    match &app.pending_overlay {
        Some(mbv_ui_model::overlay::OverlayRequest::Confirm(modal)) => {
            Some(modal.on_confirm.clone())
        }
        _ => None,
    }
}

/// Land the one Filesystem event the worker sent on the shared library channel.
fn land_lib_event(app: &mut App) -> LibEvent {
    app.recv_lib_event_within_for_test(LANDING_BOUND)
        .expect("the worker lands on the shared library channel")
}

/// One track row naming `id`, as the folder mapping answers it.
fn track_row(id: &str) -> MusicTrack {
    MusicTrack {
        id: id.to_owned(),
        title: id.to_owned(),
        album_id: String::new(),
        disc: 1,
        number: 1,
        duration_secs: 0,
        artist: "De La Soul".to_owned(),
    }
}

/// One group row for the folder at `id`.
fn group_row(id: &str) -> MusicGroup {
    MusicGroup {
        id: id.to_owned(),
        name: id.rsplit('/').next().unwrap_or_default().to_owned(),
        child_count: None,
    }
}

/// Seed the group shape: two group folders cached, both level fills Filled.
/// Answers the `(affected, unrelated)` level keys for a change under the
/// first group.
pub(super) fn seed_group_shape(app: &mut App) -> (MusicKey, MusicKey) {
    let lib = library();
    let rock = format!("{ROOT}/Rock");
    let jazz = format!("{ROOT}/Jazz");
    app.filesystem_music
        .store_groups(ROOT.to_owned(), vec![group_row(&rock), group_row(&jazz)]);
    let affected = music_level_key(&lib, &rock);
    let unrelated = music_level_key(&lib, &jazz);
    app.album_artist_levels.insert(
        affected.clone(),
        LevelFillState::Filled { orphan_risk: false },
    );
    app.album_artist_levels.insert(
        unrelated.clone(),
        LevelFillState::Filled { orphan_risk: false },
    );
    (affected, unrelated)
}

/// Seed the album-only shape: the library root level Filled, plus an
/// unrelated level Filled. Answers the `(affected, unrelated)` level keys.
fn seed_album_only_shape(app: &mut App) -> (MusicKey, MusicKey) {
    let lib = library();
    app.set_library_music_album_only(&lib);
    let affected = music_level_key(&lib, ROOT);
    let unrelated = music_level_key(&lib, &format!("{ROOT}/Other"));
    app.album_artist_levels.insert(
        affected.clone(),
        LevelFillState::Filled { orphan_risk: false },
    );
    app.album_artist_levels.insert(
        unrelated.clone(),
        LevelFillState::Filled { orphan_risk: false },
    );
    (affected, unrelated)
}

/// Assert the affected level's fill was re-queued and the unrelated level
/// stayed Filled.
pub(super) fn assert_level_requeued(app: &App, affected: &MusicKey, unrelated: &MusicKey) {
    assert!(
        matches!(
            app.album_artist_levels.get(affected),
            Some(LevelFillState::Loading { .. })
        ),
        "the affected level's fill is re-queued"
    );
    assert!(
        matches!(
            app.album_artist_levels.get(unrelated),
            Some(LevelFillState::Filled { .. })
        ),
        "the unrelated level stays Filled"
    );
}

// ── Coverage 1: Confirmation dispatch ──────────────────────────────────────

/// Contract (task 2.3, design D3): `request_delete_filesystem_items` opens the
/// confirm modal with `ConfirmAction::DeleteFilesystemItems` carrying the
/// eligible targets.
#[test]
fn request_delete_opens_the_confirm_modal() {
    let mut app = app_with_root();
    let target = file_target(&format!("{ROOT}/one.flac"));

    app.request_delete_filesystem_items(vec![target.clone()]);

    assert_eq!(
        pending_confirm_action(&app),
        Some(ConfirmAction::DeleteFilesystemItems(vec![target]))
    );
}

/// Contract (task 2.3, design D3): confirming the delete modal with Enter
/// spawns the Trash worker, whose outcome lands on the shared library channel
/// as a `FilesystemDeleted` event.
#[test]
fn confirming_delete_spawns_the_trash_worker() {
    let mut app = app_with_root();
    let target = file_target(&format!("{ROOT}/one.flac"));
    app.request_delete_filesystem_items(vec![target.clone()]);

    app.apply_confirm_action(
        ConfirmAction::DeleteFilesystemItems(vec![target]),
        key(Key::Enter),
    );

    let event = land_lib_event(&mut app);
    assert!(
        matches!(event, LibEvent::Music(MusicEvent::FilesystemDeleted { .. })),
        "the Trash worker sent a FilesystemDeleted event"
    );
}

// ── Coverage 2: Disabled-Service refusal ───────────────────────────────────

/// Contract (task 2.3, design D2): a disabled Filesystem Service refuses the
/// delete request: no confirm modal opens.
#[test]
fn a_disabled_service_refuses_the_delete_request() {
    let mut app = app_with_root();
    app.config_for_test(|config| config.set_service_enabled(Service::Filesystem, false));

    app.request_delete_filesystem_items(vec![file_target(&format!("{ROOT}/one.flac"))]);

    assert_eq!(pending_confirm_action(&app), None);
}

// ── Coverage 3: Generation fencing ─────────────────────────────────────────

/// Contract (task 2.3, design D3): a rename event the folder list change
/// outlived lands nothing: no toast, no mutation notice, no cache change.
#[test]
fn a_stale_generation_rename_is_dropped() {
    let mut app = app_with_root();
    let album = format!("{ROOT}/Album");
    app.filesystem_music
        .store_album(album.clone(), vec![track_row("one")]);
    // A generation the runtime has moved past.
    let stale = app.filesystem_runtime.gate.generation().next();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemRenamed {
            generation: stale,
            target: file_target(&format!("{ROOT}/one.flac")),
            result: Ok(PathBuf::from(format!("{ROOT}/two.flac"))),
        }),
        None,
    );

    assert_eq!(
        app.newest_toast_text(),
        "",
        "a stale event flashes no toast"
    );
    assert!(
        app.take_filesystem_mutation_notices().is_empty(),
        "a stale event records no notice"
    );
    assert_eq!(
        app.filesystem_music
            .album_tracks(&album)
            .map(<[MusicTrack]>::len),
        Some(1),
        "a stale event leaves the cache untouched"
    );
}

/// Contract (task 2.3, design D3): a Trash event the folder list change
/// outlived lands nothing: no toast, no mutation notice, no cache change.
#[test]
fn a_stale_generation_delete_is_dropped() {
    let mut app = app_with_root();
    let album = format!("{ROOT}/Album");
    app.filesystem_music
        .store_album(album.clone(), vec![track_row("one")]);
    let stale = app.filesystem_runtime.gate.generation().next();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation: stale,
            targets: vec![file_target(&format!("{ROOT}/one.flac"))],
            result: Ok(TrashBatchOutcome {
                trashed: vec![PathBuf::from(format!("{ROOT}/one.flac"))],
                failed: Vec::new(),
            }),
        }),
        None,
    );

    assert_eq!(
        app.newest_toast_text(),
        "",
        "a stale event flashes no toast"
    );
    assert!(
        app.take_filesystem_mutation_notices().is_empty(),
        "a stale event records no notice"
    );
    assert_eq!(
        app.filesystem_music
            .album_tracks(&album)
            .map(<[MusicTrack]>::len),
        Some(1),
        "a stale event leaves the cache untouched"
    );
}

// ── Coverage 4: Partial bulk-delete refresh + error toast ──────────────────

/// Contract (task 2.3, design D6): a Trash batch that moved some paths and
/// failed others runs the D6 refresh for the trashed paths and flashes an
/// error toast reporting the failures.
#[test]
fn a_partial_trash_outcome_refreshes_and_reports_failures() {
    let mut app = app_with_root();
    let (affected, unrelated) = seed_group_shape(&mut app);
    let trashed = format!("{ROOT}/Rock/Album/one.flac");
    let failed = format!("{ROOT}/Rock/Album/two.flac");
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation,
            targets: vec![file_target(&trashed), file_target(&failed)],
            result: Ok(TrashBatchOutcome {
                trashed: vec![PathBuf::from(&trashed)],
                failed: vec![(PathBuf::from(&failed), FilesystemError::PermissionDenied)],
            }),
        }),
        None,
    );

    assert_level_requeued(&app, &affected, &unrelated);
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Error);
    assert_eq!(
        app.newest_toast_text(),
        "Could not move 1 item to Trash",
        "the toast reports the failed count"
    );
}

// ── Coverage 5: Pre-move Err ───────────────────────────────────────────────

/// Contract (task 2.3, design D3): a Trash batch that failed before anything
/// moved flashes an error toast and changes no cache state: no refresh, no
/// notice, no worker event.
#[test]
fn a_pre_move_trash_error_flashes_and_changes_nothing() {
    let mut app = app_with_root();
    let (affected, unrelated) = seed_group_shape(&mut app);
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation,
            targets: vec![file_target(&format!("{ROOT}/one.flac"))],
            result: Err(FilesystemError::OutsideLibrary),
        }),
        None,
    );

    assert_eq!(app.newest_toast_severity(), ToastSeverity::Error);
    assert!(
        app.newest_toast_text()
            .contains("path is outside the library"),
        "the toast reports the error: {}",
        app.newest_toast_text()
    );
    assert!(
        matches!(
            app.album_artist_levels.get(&affected),
            Some(LevelFillState::Filled { .. })
        ),
        "the affected level stays Filled: no refresh ran"
    );
    assert!(
        matches!(
            app.album_artist_levels.get(&unrelated),
            Some(LevelFillState::Filled { .. })
        ),
        "the unrelated level stays Filled"
    );
    assert!(
        app.take_filesystem_mutation_notices().is_empty(),
        "no mutation notice is recorded"
    );
}

// ── Coverage 6: Affected level fill runs again ─────────────────────────────

/// Contract (task 2.3, design D6): a successful rename in the group shape
/// re-queues the affected level's fill; every other level stays Filled.
#[test]
fn a_successful_rename_requeues_the_affected_level_group_shape() {
    let mut app = app_with_root();
    let (affected, unrelated) = seed_group_shape(&mut app);
    let old_path = format!("{ROOT}/Rock/Album/one.flac");
    let new_path = format!("{ROOT}/Rock/Album/two.flac");
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemRenamed {
            generation,
            target: file_target(&old_path),
            result: Ok(PathBuf::from(&new_path)),
        }),
        None,
    );

    assert_level_requeued(&app, &affected, &unrelated);
}

/// Contract (task 2.3, design D6): a successful rename in the album-only
/// shape re-queues the library root level's fill; every other level stays
/// Filled.
#[test]
fn a_successful_rename_requeues_the_affected_level_album_only() {
    let mut app = app_with_root();
    let (affected, unrelated) = seed_album_only_shape(&mut app);
    let old_path = format!("{ROOT}/Album/one.flac");
    let new_path = format!("{ROOT}/Album/two.flac");
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemRenamed {
            generation,
            target: file_target(&old_path),
            result: Ok(PathBuf::from(&new_path)),
        }),
        None,
    );

    assert_level_requeued(&app, &affected, &unrelated);
}

/// Contract (task 2.3, design D6): a successful Trash move in the group shape
/// re-queues the affected level's fill; every other level stays Filled.
#[test]
fn a_successful_delete_requeues_the_affected_level_group_shape() {
    let mut app = app_with_root();
    let (affected, unrelated) = seed_group_shape(&mut app);
    let changed = format!("{ROOT}/Rock/Album/one.flac");
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation,
            targets: vec![file_target(&changed)],
            result: Ok(TrashBatchOutcome {
                trashed: vec![PathBuf::from(&changed)],
                failed: Vec::new(),
            }),
        }),
        None,
    );

    assert_level_requeued(&app, &affected, &unrelated);
}

/// Contract (task 2.3, design D6): a successful Trash move in the album-only
/// shape re-queues the library root level's fill; every other level stays
/// Filled.
#[test]
fn a_successful_delete_requeues_the_affected_level_album_only() {
    let mut app = app_with_root();
    let (affected, unrelated) = seed_album_only_shape(&mut app);
    let changed = format!("{ROOT}/Album/one.flac");
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation,
            targets: vec![file_target(&changed)],
            result: Ok(TrashBatchOutcome {
                trashed: vec![PathBuf::from(&changed)],
                failed: Vec::new(),
            }),
        }),
        None,
    );

    assert_level_requeued(&app, &affected, &unrelated);
}

// ── Coverage 7: Read that started before the change lands only fresh rows ──

/// Contract (task 2.3, design D3): a read that started before a mutation
/// landed reads again instead of sending stale rows. `read_fresh` notes the
/// change counter, runs the read, and re-runs it when `note_change` fired
/// during the read; only the fresh result is sent.
#[test]
fn a_read_that_overlapped_a_change_reads_again() {
    let reads = FilesystemMusicReads::nothing();
    let root = PathBuf::from(ROOT);
    let other_root = PathBuf::from("/library/other");
    let added = vec![root.clone(), other_root.clone()];
    let changed = PathBuf::from(format!("{ROOT}/Jazz/one.flac"));
    let calls = AtomicUsize::new(0);
    let sent = Mutex::new(Vec::new());

    reads.read_fresh(
        &root,
        || {
            let call = calls.fetch_add(1, Ordering::SeqCst);
            if call == 0 {
                // A mutation in another library does not force a reread, while
                // a mutation in this library does.
                reads.note_change_for_paths(&added, &[changed.as_path()]);
            }
            call
        },
        |result| sent.lock().unwrap().push(result),
    );

    assert_eq!(calls.load(Ordering::SeqCst), 2, "the read ran again");
    assert_eq!(
        *sent.lock().unwrap(),
        vec![1],
        "only the fresh result was sent"
    );

    // An unrelated library's read does not reread when only `root` changed.
    let other_calls = AtomicUsize::new(0);
    reads.read_fresh(
        &other_root,
        || {
            let call = other_calls.fetch_add(1, Ordering::SeqCst);
            if call == 0 {
                reads.note_change_for_paths(&added, &[changed.as_path()]);
            }
            call
        },
        |_| {},
    );
    assert_eq!(
        other_calls.load(Ordering::SeqCst),
        1,
        "an unrelated library read is not disturbed"
    );
}

// ── Coverage 8: Track-list retention ───────────────────────────────────────

/// Contract (task 2.3, design D6): a Trash move inside one album leaves an
/// unrelated loaded album's tracks untouched: they stay cached and no reread
/// is started for them.
#[test]
fn an_unrelated_album_keeps_its_tracks_after_a_delete() {
    let mut app = app_with_root();
    let related = format!("{ROOT}/Rock/AlbumA");
    let unrelated = format!("{ROOT}/Jazz/AlbumB");
    app.filesystem_music
        .store_album(related.clone(), vec![track_row("one")]);
    app.filesystem_music
        .store_album(unrelated.clone(), vec![track_row("two")]);
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation,
            targets: vec![file_target(&format!("{related}/one.flac"))],
            result: Ok(TrashBatchOutcome {
                trashed: vec![PathBuf::from(format!("{related}/one.flac"))],
                failed: Vec::new(),
            }),
        }),
        None,
    );

    assert_eq!(
        app.filesystem_music
            .album_tracks(&unrelated)
            .map(<[MusicTrack]>::len),
        Some(1),
        "the unrelated album keeps its tracks"
    );
    assert!(
        !app.filesystem_music.is_loading(&unrelated),
        "no reread is started for the unrelated album"
    );
}

/// Contract (task 2.3, design D6): the album of a deleted track keeps its
/// rows until its reread lands: the held rows stay cached and the reread is
/// started.
#[test]
fn a_deleted_tracks_album_keeps_its_rows_until_the_reread() {
    let mut app = app_with_root();
    let album = format!("{ROOT}/Rock/AlbumA");
    app.filesystem_music
        .store_album(album.clone(), vec![track_row("one")]);
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation,
            targets: vec![file_target(&format!("{album}/one.flac"))],
            result: Ok(TrashBatchOutcome {
                trashed: vec![PathBuf::from(format!("{album}/one.flac"))],
                failed: Vec::new(),
            }),
        }),
        None,
    );

    assert_eq!(
        app.filesystem_music
            .album_tracks(&album)
            .map(<[MusicTrack]>::len),
        Some(1),
        "the album keeps its rows until the reread lands"
    );
    assert!(
        app.filesystem_music.is_loading(&album),
        "the reread is started for the affected album"
    );
}

// ── Coverage 9: Eligibility re-check on confirm ────────────────────────────

/// Contract (task 2.3, design D3): a target that was eligible when the
/// confirm opened but is no longer eligible when Enter is pressed flashes an
/// error toast and spawns no worker.
#[test]
fn a_target_that_became_ineligible_before_confirm_is_refused() {
    let mut app = app_with_root();
    let target = file_target(&format!("{ROOT}/one.flac"));
    app.request_delete_filesystem_items(vec![target.clone()]);
    assert!(
        pending_confirm_action(&app).is_some(),
        "the modal opened while the target was eligible"
    );

    // The Service is disabled while the modal is up.
    app.config_for_test(|config| config.set_service_enabled(Service::Filesystem, false));

    app.apply_confirm_action(
        ConfirmAction::DeleteFilesystemItems(vec![target]),
        key(Key::Enter),
    );

    assert_eq!(app.newest_toast_severity(), ToastSeverity::Error);
    assert_eq!(
        app.newest_toast_text(),
        "An item can no longer be moved to Trash"
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "no Trash worker was spawned"
    );
}

// ── Coverage 10: Failure toast reporting ───────────────────────────────────

/// Contract (task 2.3, design D3): a failed rename flashes an error toast
/// reporting the failure details.
#[test]
fn a_rename_failure_toast_reports_the_error() {
    let mut app = app_with_root();
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemRenamed {
            generation,
            target: file_target(&format!("{ROOT}/one.flac")),
            result: Err(FilesystemError::NotFound),
        }),
        None,
    );

    assert_eq!(app.newest_toast_severity(), ToastSeverity::Error);
    assert_eq!(
        app.newest_toast_text(),
        "Rename failed: path not found",
        "the toast names the operation and the error"
    );
}

/// Contract (task 2.3, design D3): a Trash batch that failed before anything
/// moved flashes an error toast reporting the failure details.
#[test]
fn a_delete_failure_toast_reports_the_error() {
    let mut app = app_with_root();
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation,
            targets: vec![file_target(&format!("{ROOT}/one.flac"))],
            result: Err(FilesystemError::TrashFailed("backend refused".to_owned())),
        }),
        None,
    );

    assert_eq!(app.newest_toast_severity(), ToastSeverity::Error);
    assert_eq!(
        app.newest_toast_text(),
        "Move to Trash failed: move to trash failed: backend refused",
        "the toast names the operation and the error"
    );
}

// ── Coverage 11: Bound queue preservation ──────────────────────────────────

/// Contract (task 2.3, design D6): a successful rename landing leaves the
/// existing Bound queue slots untouched.
#[test]
fn a_rename_landing_leaves_the_bound_queue_untouched() {
    let mut app = app_with_root();
    app.local_view
        .adopt_items(vec![make_item("Existing", "Audio")], 0);
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemRenamed {
            generation,
            target: file_target(&format!("{ROOT}/one.flac")),
            result: Ok(PathBuf::from(format!("{ROOT}/two.flac"))),
        }),
        None,
    );

    assert_eq!(app.playback_queue().total_queue_len(), 1);
    assert_eq!(
        app.playback_queue().emby_items()[0].name,
        "Existing",
        "the queue slot is untouched"
    );
}

/// Contract (task 2.3, design D6): a successful Trash landing leaves the
/// existing Bound queue slots untouched.
#[test]
fn a_delete_landing_leaves_the_bound_queue_untouched() {
    let mut app = app_with_root();
    app.local_view
        .adopt_items(vec![make_item("Existing", "Audio")], 0);
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation,
            targets: vec![file_target(&format!("{ROOT}/one.flac"))],
            result: Ok(TrashBatchOutcome {
                trashed: vec![PathBuf::from(format!("{ROOT}/one.flac"))],
                failed: Vec::new(),
            }),
        }),
        None,
    );

    assert_eq!(app.playback_queue().total_queue_len(), 1);
    assert_eq!(
        app.playback_queue().emby_items()[0].name,
        "Existing",
        "the queue slot is untouched"
    );
}

// ── Coverage 12: FilesystemMutationNotice recorded ─────────────────────────

/// Contract (task 2.3, design D6): a successful rename records a mutation
/// notice with the readable libraries that contain the changed path and the
/// `(old, new)` path pair.
#[test]
fn a_successful_rename_records_a_mutation_notice() {
    let mut app = app_with_root();
    let old_path = format!("{ROOT}/one.flac");
    let new_path = format!("{ROOT}/two.flac");
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemRenamed {
            generation,
            target: file_target(&old_path),
            result: Ok(PathBuf::from(&new_path)),
        }),
        None,
    );

    let notices = app.take_filesystem_mutation_notices();
    assert_eq!(notices.len(), 1, "one notice is recorded");
    assert_eq!(notices[0].libraries, vec![ROOT.to_owned()]);
    assert!(notices[0].deleted.is_empty(), "a rename deletes no path");
    assert_eq!(
        notices[0].renamed,
        Some((PathBuf::from(&old_path), PathBuf::from(&new_path)))
    );
}

/// Contract (task 2.3, design D6): a successful Trash move records a mutation
/// notice with the readable libraries that contain the changed path and the
/// deleted paths.
#[test]
fn a_successful_delete_records_a_mutation_notice() {
    let mut app = app_with_root();
    let trashed = format!("{ROOT}/one.flac");
    let generation = app.filesystem_runtime.gate.generation();

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::FilesystemDeleted {
            generation,
            targets: vec![file_target(&trashed)],
            result: Ok(TrashBatchOutcome {
                trashed: vec![PathBuf::from(&trashed)],
                failed: Vec::new(),
            }),
        }),
        None,
    );

    let notices = app.take_filesystem_mutation_notices();
    assert_eq!(notices.len(), 1, "one notice is recorded");
    assert_eq!(notices[0].libraries, vec![ROOT.to_owned()]);
    assert_eq!(notices[0].deleted, vec![PathBuf::from(&trashed)]);
    assert!(notices[0].renamed.is_none(), "a Trash move renames no path");
}
