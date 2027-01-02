//! The GUI Client's Queue row menu (queue-content-shuffle spec, "The Queue
//! list menu offers Shuffle"): the per-row right-click menu the window content
//! paints offers the same Queue list Shuffle entry the TUI offers. The fixture
//! is the core seam a TUI-side Queue list menu test seeds too, so the two
//! Clients' menus are read from one shape.
//!
//! The Filesystem rename and delete entries (change
//! `filesystem-item-rename-delete`, task 4.3, design D4 item 4) sit with these
//! tests: a local Filesystem track's row menu appends "Rename file" and a
//! destructive "Delete file" after "Remove from queue", and executing them
//! opens the rename dialog and the Trash confirmation; a remote, disabled-
//! Service, or removed-folder track omits both.

use super::*;
use mbv_queue::FilesystemQueueItem;
use mbv_ui_model::context_menu::ContextMenuEntry;

/// The ordered entries of the GUI row menu the GUI Client opens on `slot`:
/// what the frame carries to the window content.
fn gui_row_menu(app: &mut App, slot: mbv_queue::QueueSlotId) -> Vec<ContextMenuEntry> {
    crate::gui_core::test_support::gui_row_menu_entries_for_test(app, slot)
}

/// queue-content-shuffle spec, "The Queue list menu offers Shuffle": the GUI
/// Client's per-row right-click menu offers the same Queue list Shuffle entry
/// the TUI offers, after the Play now / Find in Library entries and before the
/// removals (a music row takes no mark entry).
#[test]
fn the_gui_row_menu_offers_shuffle_before_the_removals() {
    let mut app = queue_menu_app(true, leaf_item("queued track", "Audio", "Audio", false));

    let labels: Vec<_> = gui_row_menu(&mut app, mbv_queue::QueueSlotId::from_raw(1))
        .iter()
        .map(|entry| entry.label)
        .collect();

    assert_eq!(
        labels,
        vec![
            "Play now",
            "Find in Library",
            "Shuffle",
            "Remove from queue",
            "Clear queue"
        ]
    );
}

/// queue-content-shuffle spec, "The Queue list menu offers Shuffle" (Owner
/// without the capability): the GUI row menu hides the entry when the owner
/// does not advertise the `queue-shuffle` ctrl capability.
#[test]
fn the_gui_row_menu_hides_shuffle_without_the_capability() {
    let mut app = queue_menu_app(false, leaf_item("queued movie", "Movie", "Video", false));

    let labels: Vec<_> = gui_row_menu(&mut app, mbv_queue::QueueSlotId::from_raw(1))
        .iter()
        .map(|entry| entry.label)
        .collect();

    assert!(!labels.contains(&"Shuffle"));
}

/// A stub app over the shuffle-capable or plain owner, with Queue focused and
/// `item` as the one displayed slot (queue-content-shuffle design D6).
fn queue_menu_app(shuffle_capable: bool, item: EmbyItem) -> App {
    let mut app = make_app_stub();
    seed_queue_shuffle_owner_for_test(&mut app, shuffle_capable);
    seed_queue_row_menu_rows_for_test(&mut app, vec![mbv_queue::QueueItem::Emby(Box::new(item))]);
    app
}

/// An `EmbyItem` of `name`, `item_type`, and `media_type`, played or not.
fn leaf_item(name: &str, item_type: &str, media_type: &str, played: bool) -> EmbyItem {
    let mut item = make_item(name, item_type);
    item.media_type = media_type.into();
    item.played = played;
    item
}

// — Filesystem rename and delete entries (task 4.3, design D4 item 4) —

/// The one readable folder these tests resolve against.
const FS_ROOT: &str = "/library/music";

/// A Filesystem queue item of `origin`, `library`, and relative `path`.
fn fs_queue_item(origin: &str, library: &str, path: &str) -> FilesystemQueueItem {
    FilesystemQueueItem {
        origin: origin.to_owned(),
        library: library.to_owned(),
        path: path.to_owned(),
        title: "One".to_owned(),
        artist: "Artist".to_owned(),
        album: "Album".to_owned(),
        duration_secs: Some(120),
        extension: "flac".to_owned(),
        share: None,
    }
}

/// A stub app with the Filesystem Service enabled over `FS_ROOT`, Queue
/// focused, and one Filesystem track as the displayed slot.
fn fs_queue_menu_app(origin: &str, path: &str) -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(FS_ROOT, true)]);
    seed_queue_shuffle_owner_for_test(&mut app, true);
    seed_queue_row_menu_rows_for_test(
        &mut app,
        vec![mbv_queue::QueueItem::Filesystem(Box::new(fs_queue_item(
            origin, FS_ROOT, path,
        )))],
    );
    app
}

/// Contract (task 4.3, design D4 item 4): a local Filesystem track's row menu
/// appends "Rename file" and "Delete file" after "Remove from queue" and
/// before "Clear queue".
#[test]
fn a_local_filesystem_track_offers_rename_and_delete_file() {
    let app = make_app_stub();
    let origin = app.filesystem_origin().to_owned();
    let mut app = fs_queue_menu_app(&origin, "Jazz/blue-in-green.flac");

    let labels: Vec<_> = gui_row_menu(&mut app, mbv_queue::QueueSlotId::from_raw(1))
        .iter()
        .map(|entry| entry.label)
        .collect();

    assert_eq!(
        labels,
        vec![
            "Play now",
            "Find in Library",
            "Shuffle",
            "Remove from queue",
            "Rename file",
            "Delete file",
            "Clear queue"
        ]
    );
}

/// Contract (task 4.3, design D4 item 4): executing "Rename file" opens the
/// window-modal rename dialog over the track's target.
#[test]
fn rename_file_opens_the_rename_dialog() {
    let app = make_app_stub();
    let origin = app.filesystem_origin().to_owned();
    let mut app = fs_queue_menu_app(&origin, "Jazz/blue-in-green.flac");

    with_stub_gui(&mut app, |core| {
        let row = core
            .app
            .displayed_queue()
            .slot_id_at(0)
            .expect("row 0 has a slot");
        core.open_gui_row_menu(&[row]);
        // "Rename file" is at index 4 in the menu above.
        core.select_gui_row_menu_entry(4);
        assert!(
            matches!(
                core.gui.overlay,
                Some(crate::gui_core::gui_client_state::GuiOverlay::RenameFilesystem { .. })
            ),
            "Rename file opens the rename dialog, got {:?}",
            core.gui.overlay
        );
    });
}

/// Contract (task 4.3, design D4 item 4): executing "Delete file" raises the
/// shared Trash confirmation modal.
#[test]
fn delete_file_opens_the_confirm_dialog() {
    let app = make_app_stub();
    let origin = app.filesystem_origin().to_owned();
    let mut app = fs_queue_menu_app(&origin, "Jazz/blue-in-green.flac");

    with_stub_gui(&mut app, |core| {
        let row = core
            .app
            .displayed_queue()
            .slot_id_at(0)
            .expect("row 0 has a slot");
        core.open_gui_row_menu(&[row]);
        // "Delete file" is at index 5 in the menu above.
        core.select_gui_row_menu_entry(5);
    });

    let pending = app.take_pending_overlay_for_test();
    assert!(
        matches!(
            pending,
            Some(mbv_ui_model::overlay::OverlayRequest::Confirm(_))
        ),
        "Delete file raises the confirmation, got {pending:?}"
    );
}

/// Contract (task 4.3, design D4 item 4): a remote Filesystem track (another
/// machine's origin) omits both entries — the eligibility gate refuses it.
#[test]
fn a_remote_filesystem_track_omits_rename_and_delete() {
    let mut app = fs_queue_menu_app("another-machine", "Jazz/blue-in-green.flac");

    let labels: Vec<_> = gui_row_menu(&mut app, mbv_queue::QueueSlotId::from_raw(1))
        .iter()
        .map(|entry| entry.label)
        .collect();

    assert!(
        !labels.contains(&"Rename file") && !labels.contains(&"Delete file"),
        "a remote track offers neither entry, got {labels:?}"
    );
}

/// Contract (task 4.3, design D4 item 4): a disabled Filesystem Service omits
/// both entries, even for a local track over a readable folder.
#[test]
fn a_disabled_service_omits_rename_and_delete() {
    let app = make_app_stub();
    let origin = app.filesystem_origin().to_owned();
    let mut app = fs_queue_menu_app(&origin, "Jazz/blue-in-green.flac");
    app.config_for_test(|config| {
        config.set_service_enabled(mbv_config::Service::Filesystem, false);
    });

    let labels: Vec<_> = gui_row_menu(&mut app, mbv_queue::QueueSlotId::from_raw(1))
        .iter()
        .map(|entry| entry.label)
        .collect();

    assert!(
        !labels.contains(&"Rename file") && !labels.contains(&"Delete file"),
        "a disabled Service offers neither entry, got {labels:?}"
    );
}

/// Contract (task 4.3, design D4 item 4): a removed folder (no longer readable)
/// omits both entries, even for a local track.
#[test]
fn a_removed_folder_omits_rename_and_delete() {
    let mut app = make_app_stub();
    let origin = app.filesystem_origin().to_owned();
    // Seed the folder as not readable (removed).
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    app.seed_filesystem_folders_for_test(&[(FS_ROOT, false)]);
    seed_queue_shuffle_owner_for_test(&mut app, true);
    seed_queue_row_menu_rows_for_test(
        &mut app,
        vec![mbv_queue::QueueItem::Filesystem(Box::new(fs_queue_item(
            &origin,
            FS_ROOT,
            "Jazz/blue-in-green.flac",
        )))],
    );

    let labels: Vec<_> = gui_row_menu(&mut app, mbv_queue::QueueSlotId::from_raw(1))
        .iter()
        .map(|entry| entry.label)
        .collect();

    assert!(
        !labels.contains(&"Rename file") && !labels.contains(&"Delete file"),
        "a removed folder offers neither entry, got {labels:?}"
    );
}
