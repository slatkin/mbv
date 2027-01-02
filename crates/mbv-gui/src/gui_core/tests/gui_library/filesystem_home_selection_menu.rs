//! Tests of the Filesystem Home row menu and the Library multi-selection menu
//! (change `filesystem-item-rename-delete`, task 4.3, design D4 items 5 and 6):
//! a local Filesystem Home row offers Play, Enqueue, Rename, and Delete and
//! runs all four; a Filesystem multi-selection (Folders-view rows alone or
//! mixed with Grouped-view Music rows) offers Play, Shuffle, Enqueue, and —
//! when every row resolves to an eligible target — Delete, never Rename; and a
//! set holding an ineligible row omits Delete.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use crate::gui_core::gui_client_state::GuiOverlay;
use crate::gui_core::gui_library::filesystem_folders::{
    FilesystemFolderPick, folder_row_key, track_row_key,
};
use mbv_music_model::MusicTrack;
use mbv_queue::FilesystemQueueItem;

const ROOT: &str = "/library/music";
const SUBFOLDER: &str = "/library/music/Jazz";
const TRACK: &str = "/library/music/Jazz/blue-in-green.flac";
const TRACK_B: &str = "/library/music/Jazz/miles-ahead.flac";

/// One audio track as a folder listing lands it.
fn track(id: &str, title: &str) -> MusicTrack {
    MusicTrack {
        id: id.to_owned(),
        title: title.to_owned(),
        album_id: String::new(),
        disc: 1,
        number: 1,
        duration_secs: 200,
        artist: String::new(),
    }
}

/// A Filesystem queue item of `origin` over `ROOT` at relative `path`.
fn fs_queue_item(origin: &str, path: &str) -> FilesystemQueueItem {
    FilesystemQueueItem {
        origin: origin.to_owned(),
        library: ROOT.to_owned(),
        path: path.to_owned(),
        title: "Blue in Green".to_owned(),
        artist: "Miles Davis".to_owned(),
        album: "Kind of Blue".to_owned(),
        duration_secs: Some(200),
        extension: "flac".to_owned(),
        share: None,
    }
}

/// A stub `App` whose Filesystem Service holds `ROOT` readable, with the
/// sub-folder `Jazz` and two tracks inside it, the Filesystem tab active, and
/// the Library panel focused.
fn app_with_filesystem_tree() -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(ROOT, true)]);
    app.seed_filesystem_folder_listing_for_test(ROOT, &[(SUBFOLDER, "Jazz")], vec![]);
    app.seed_filesystem_folder_listing_for_test(
        SUBFOLDER,
        &[],
        vec![track(TRACK, "Blue in Green"), track(TRACK_B, "Miles Ahead")],
    );
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));
    app.set_panel_focus_for_test(PanelFocus::Library);
    app
}

/// The Filesystem Music destination of the one seeded folder.
fn dest() -> MusicDestination {
    MusicDestination::filesystem(0)
}

// — Home screen (task 4.3, design D4 item 5) —

/// A stub `App` with a local Filesystem track in Home's Recently added, the
/// Home tab active, and the Library panel focused.
fn app_with_filesystem_home_row() -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(ROOT, true)]);
    let origin = app.filesystem_origin().to_owned();
    let item = fs_queue_item(&origin, "Jazz/blue-in-green.flac");
    app.seed_home_recently_added_for_test(
        mbv_client_core::state::playback::DestinationLatestSource::Emby("seed".to_string()),
        vec![mbv_queue::QueueItem::Filesystem(Box::new(item))],
    );
    app.seed_active_tab_for_test(TabSelection::Home);
    app.set_panel_focus_for_test(PanelFocus::Library);
    app
}

/// The Home row id of the seeded Filesystem track.
fn home_row_id(app: &App) -> GuiHomeRowId {
    let origin = app.filesystem_origin().to_owned();
    let item = fs_queue_item(&origin, "Jazz/blue-in-green.flac");
    GuiHomeRowId::Recent(mbv_queue::QueueItem::Filesystem(Box::new(item)).content_id())
}

/// Contract (task 4.3, design D4 item 5): a local Filesystem Home row's menu
/// offers Play, Enqueue, Rename, and Delete, with the destructive tone on
/// Delete alone.
#[test]
fn a_local_filesystem_home_row_offers_play_enqueue_rename_and_delete() {
    let mut app = app_with_filesystem_home_row();
    let row = home_row_id(&app);

    let entries = with_stub_gui(&mut app, |core| {
        let command = GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Home(row));
        core.apply_gui_library_command(command);
        core.gui_library_row_menu()
    })
    .expect("the Home row opens a menu");

    let labels: Vec<&str> = entries
        .entries
        .iter()
        .map(|entry| entry.label.as_str())
        .collect();
    assert_eq!(labels, vec!["Play", "Enqueue", "Rename", "Delete"]);
    let destructive: Vec<bool> = entries
        .entries
        .iter()
        .map(|entry| entry.destructive)
        .collect();
    assert_eq!(
        destructive,
        vec![false, false, false, true],
        "only Delete paints the destructive tone"
    );
}

/// Contract (task 4.3, design D4 item 5): choosing Rename from a Filesystem
/// Home row's menu opens the window-modal rename dialog.
#[test]
fn rename_from_a_home_row_opens_the_rename_dialog() {
    let mut app = app_with_filesystem_home_row();
    let row = home_row_id(&app);

    with_stub_gui(&mut app, |core| {
        let command = GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Home(row.clone()));
        core.apply_gui_library_command(command);
        // Rename is at index 2 in ["Play", "Enqueue", "Rename", "Delete"].
        core.apply_gui_library_command(GuiLibraryCommand::MenuEntry {
            row: GuiLibraryMenuRow::Home(row),
            index: 2,
        });
        assert!(
            matches!(core.gui.overlay, Some(GuiOverlay::RenameFilesystem { .. })),
            "Rename opens the rename dialog, got {:?}",
            core.gui.overlay
        );
    });
}

/// Contract (task 4.3, design D4 item 5): choosing Delete from a Filesystem
/// Home row's menu raises the shared Trash confirmation modal.
#[test]
fn delete_from_a_home_row_opens_the_confirm_dialog() {
    let mut app = app_with_filesystem_home_row();
    let row = home_row_id(&app);

    with_stub_gui(&mut app, |core| {
        let command = GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Home(row.clone()));
        core.apply_gui_library_command(command);
        // Delete is at index 3 in ["Play", "Enqueue", "Rename", "Delete"].
        core.apply_gui_library_command(GuiLibraryCommand::MenuEntry {
            row: GuiLibraryMenuRow::Home(row),
            index: 3,
        });
    });

    let pending = app.take_pending_overlay_for_test();
    assert!(
        matches!(
            pending,
            Some(mbv_ui_model::overlay::OverlayRequest::Confirm(_))
        ),
        "Delete raises the confirmation, got {pending:?}"
    );
}

// — Library multi-selection (task 4.3, design D4 item 6) —

/// Select the folder `dir` in the Folders view.
fn select_folder(app: &mut App, dir: &str) {
    stub_gui_state(|gui| {
        gui.filesystem_folder_selected.insert(
            dest(),
            FilesystemFolderPick {
                library_idx: 0,
                dir: dir.to_owned(),
                track_id: None,
            },
        );
    });
    let _ = app;
}

/// Open a multi-selection menu over `keys` and return its entries as
/// `(label, destructive)` pairs.
fn open_selection_menu(app: &mut App, keys: &[GuiRowKey]) -> Option<Vec<(String, bool)>> {
    with_stub_gui(app, |core| {
        let section = core.gui_library_section()?;
        let list = section.list.id.clone();
        core.gui.list_marks.set(&list, keys, keys);
        let targets = core.gui_library_menu_selection(&list, &keys[0])?;
        core.apply_gui_library_command(GuiLibraryCommand::RowMenu {
            pressed: targets.pressed,
            rows: targets.rows,
        });
        let menu = core.gui_library_row_menu()?;
        Some(
            menu.entries
                .iter()
                .map(|entry| (entry.label.clone(), entry.destructive))
                .collect(),
        )
    })
}

/// Contract (task 4.3, design D4 item 6): a multi-selection of two eligible
/// `FilesystemFolder` rows (Folders view) offers Play, Shuffle, Enqueue, and
/// Delete — never Rename — with the destructive tone on Delete alone.
#[test]
fn a_filesystem_folder_only_selection_offers_play_shuffle_enqueue_and_delete() {
    let mut app = app_with_filesystem_tree();
    select_folder(&mut app, SUBFOLDER);

    // Mark the sub-folder row and one track row inside it.
    let keys = vec![
        folder_row_key(0, SUBFOLDER),
        track_row_key(0, SUBFOLDER, TRACK),
    ];
    let entries = open_selection_menu(&mut app, &keys).expect("the selection opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(labels, vec!["Play", "Shuffle", "Enqueue", "Delete"]);
    let destructive: Vec<bool> = entries.iter().map(|(_, d)| *d).collect();
    assert_eq!(
        destructive,
        vec![false, false, false, true],
        "only Delete paints the destructive tone"
    );
}

/// Contract (task 4.3, design D4 item 6): a multi-selection holding the
/// library root row (ineligible: the root is not strictly inside itself)
/// omits Delete.
#[test]
fn a_selection_with_the_library_root_omits_delete() {
    let mut app = app_with_filesystem_tree();
    select_folder(&mut app, SUBFOLDER);

    let keys = vec![folder_row_key(0, ROOT), folder_row_key(0, SUBFOLDER)];
    let entries = open_selection_menu(&mut app, &keys).expect("the selection opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Play", "Shuffle", "Enqueue"],
        "the library root is ineligible, so Delete is omitted"
    );
}

/// Contract (task 4.3, design D4 item 6): choosing Delete from an eligible
/// Filesystem multi-selection raises the confirmation naming every target.
#[test]
fn delete_from_a_filesystem_selection_opens_the_confirm_dialog() {
    let mut app = app_with_filesystem_tree();
    select_folder(&mut app, SUBFOLDER);

    let keys = vec![
        folder_row_key(0, SUBFOLDER),
        track_row_key(0, SUBFOLDER, TRACK),
    ];

    with_stub_gui(&mut app, |core| {
        let section = core.gui_library_section().expect("the section paints");
        let list = section.list.id.clone();
        core.gui.list_marks.set(&list, &keys, &keys);
        let targets = core
            .gui_library_menu_selection(&list, &keys[0])
            .expect("the selection resolves");
        core.apply_gui_library_command(GuiLibraryCommand::RowMenu {
            pressed: targets.pressed.clone(),
            rows: targets.rows.clone(),
        });
        // Delete is at index 3 in ["Play", "Shuffle", "Enqueue", "Delete"].
        core.apply_gui_library_command(GuiLibraryCommand::MenuEntry {
            row: targets.pressed,
            index: 3,
        });
    });

    let pending = app.take_pending_overlay_for_test();
    assert!(
        matches!(
            pending,
            Some(mbv_ui_model::overlay::OverlayRequest::Confirm(_))
        ),
        "Delete raises the confirmation, got {pending:?}"
    );
}
