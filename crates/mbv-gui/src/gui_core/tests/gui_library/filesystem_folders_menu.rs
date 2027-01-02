//! Tests of the Filesystem Folders view context menus and Hero More-actions
//! (change `filesystem-item-rename-delete`, task 4.1, design D4 items 2 and
//! 7): a sub-folder row offers Play All, Shuffle, Enqueue, Rename, and Delete
//! with the destructive tone on Delete; a track row offers Play, Enqueue,
//! Rename, and Delete; a top-level library root omits Rename and Delete; the
//! Hero's More-actions menu drops the entries its own buttons send; and
//! Rename and Delete each open their dialog from a tree row and from the
//! Hero.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiPressMode};
use crate::gui_core::gui_client_state::GuiOverlay;
use crate::gui_core::gui_library::filesystem_folders::{
    FilesystemFolderPick, folder_row_key, track_row_key,
};
use mbv_music_model::MusicTrack;

const ROOT: &str = "/library/music";
const SUBFOLDER: &str = "/library/music/Jazz";
const TRACK: &str = "/library/music/Jazz/blue-in-green.flac";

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

/// A stub `App` whose Filesystem Service holds `ROOT` readable, with the
/// sub-folder `Jazz` and one track inside it, the Filesystem tab active, and
/// the Library panel focused.
fn app_with_filesystem_tree() -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(ROOT, true)]);
    app.seed_filesystem_folder_listing_for_test(ROOT, &[(SUBFOLDER, "Jazz")], vec![]);
    app.seed_filesystem_folder_listing_for_test(
        SUBFOLDER,
        &[],
        vec![track(TRACK, "Blue in Green")],
    );
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));
    app.set_panel_focus_for_test(PanelFocus::Library);
    app
}

/// The Filesystem Music destination of the one seeded folder.
fn dest() -> MusicDestination {
    MusicDestination::filesystem(0)
}

/// Resolve a list act over the stub app and return the command.
fn resolve_list(app: &mut App, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    with_stub_gui(app, |core| core.resolve_library_list(act))
}

/// Resolve a Hero act over the stub app and return the command.
fn resolve_hero(app: &mut App, act: &GuiHeroAct) -> Option<GuiLibraryCommand> {
    with_stub_gui(app, |core| core.resolve_library_hero(act))
}

/// Open the row menu on `key` and return its entries as `(label, destructive)`
/// pairs, or `None` when no menu opens.
fn open_row_menu(app: &mut App, key: &GuiRowKey) -> Option<Vec<(String, bool)>> {
    let command = resolve_list(app, &GuiListAct::Menu(key.clone()))?;
    apply_gui_library_command(app, command);
    let menu = gui_library_row_menu(app)?;
    Some(
        menu.entries
            .iter()
            .map(|entry| (entry.label.clone(), entry.destructive))
            .collect(),
    )
}

/// Select the folder `dir` (and optional `track_id`) in the Folders view.
fn select_folder(app: &mut App, dir: &str, track_id: Option<&str>) {
    stub_gui_state(|gui| {
        gui.filesystem_folder_selected.insert(
            dest(),
            FilesystemFolderPick {
                library_idx: 0,
                dir: dir.to_owned(),
                track_id: track_id.map(str::to_owned),
            },
        );
    });
    let _ = app;
}

/// The Hero frame's More-actions entries as `(label, index)` pairs.
fn hero_menu_entries(app: &mut App) -> Vec<(String, usize)> {
    let section = with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the Filesystem destination paints its section");
    section
        .hero
        .map(|hero| {
            hero.menu
                .iter()
                .map(|entry| (entry.label.clone(), entry.index))
                .collect()
        })
        .unwrap_or_default()
}

// Contract (task 4.1, design D4 item 2): a right press on a sub-folder tree
// row opens a menu offering Play All, Shuffle, Enqueue, Rename, and Delete,
// with the destructive tone on Delete alone.
#[test]
fn a_subfolder_row_menu_offers_playback_rename_and_destructive_delete() {
    let mut app = app_with_filesystem_tree();

    let entries = open_row_menu(&mut app, &folder_row_key(0, SUBFOLDER))
        .expect("the sub-folder row opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Play All", "Shuffle", "Enqueue", "Rename", "Delete"]
    );
    let destructive: Vec<bool> = entries
        .iter()
        .map(|(_, destructive)| *destructive)
        .collect();
    assert_eq!(
        destructive,
        vec![false, false, false, false, true],
        "only Delete paints the destructive tone"
    );
}

// Contract (task 4.1, design D4 item 2): a right press on a track tree row
// opens a menu offering Play, Enqueue, Rename, and Delete, with the
// destructive tone on Delete alone.
#[test]
fn a_track_row_menu_offers_play_enqueue_rename_and_destructive_delete() {
    let mut app = app_with_filesystem_tree();

    let entries = open_row_menu(&mut app, &track_row_key(0, SUBFOLDER, TRACK))
        .expect("the track row opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(labels, vec!["Play", "Enqueue", "Rename", "Delete"]);
    let destructive: Vec<bool> = entries
        .iter()
        .map(|(_, destructive)| *destructive)
        .collect();
    assert_eq!(
        destructive,
        vec![false, false, false, true],
        "only Delete paints the destructive tone"
    );
}

// Contract (task 4.1, design D4 item 2): a right press on the top-level
// library root row omits Rename and Delete — the root is not strictly inside
// itself, so the eligibility gate refuses it.
#[test]
fn a_library_root_row_menu_omits_rename_and_delete() {
    let mut app = app_with_filesystem_tree();

    let entries = open_row_menu(&mut app, &folder_row_key(0, ROOT))
        .expect("the library root row opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Play All", "Shuffle", "Enqueue"],
        "the library root offers playback alone"
    );
}

// Contract (task 4.1, design D4 item 2): a right press on a Hero tracklist
// row opens the track's context menu.
#[test]
fn a_hero_tracklist_row_menu_opens_the_track_menu() {
    let mut app = app_with_filesystem_tree();
    select_folder(&mut app, SUBFOLDER, None);

    let command = resolve_hero(
        &mut app,
        &GuiHeroAct::Body(
            GuiListAct::Menu(track_row_key(0, SUBFOLDER, TRACK)),
            GuiPressMode::Context,
        ),
    );

    assert_eq!(
        command,
        Some(GuiLibraryCommand::row_menu(
            GuiLibraryMenuRow::FilesystemFolder {
                dest: dest(),
                member_idx: 0,
                dir: SUBFOLDER.to_owned(),
                track_id: Some(TRACK.to_owned()),
            }
        ))
    );
}

// Contract (task 4.1, design D4 item 2): the Hero's More-actions menu over a
// selected sub-folder drops the entries the Hero's own buttons send, leaving
// Rename and Delete alone.
#[test]
fn the_hero_more_actions_over_a_subfolder_show_rename_and_delete() {
    let mut app = app_with_filesystem_tree();
    select_folder(&mut app, SUBFOLDER, None);

    let entries = hero_menu_entries(&mut app);

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Rename", "Delete"],
        "the Hero buttons already send Play All, Shuffle, and Enqueue"
    );
}

// Contract (task 4.1, design D4 item 2): the Hero's More-actions menu over a
// selected library root is empty — the root's menu offers only the playback
// entries the Hero's own buttons send.
#[test]
fn the_hero_more_actions_over_a_library_root_are_empty() {
    let mut app = app_with_filesystem_tree();
    select_folder(&mut app, ROOT, None);

    let entries = hero_menu_entries(&mut app);

    assert!(
        entries.is_empty(),
        "a library root offers no More-actions entries"
    );
}

// Contract (task 4.1, design D4 item 7): choosing Rename from a sub-folder
// tree row's menu opens the window-modal rename dialog over the folder
// target.
#[test]
fn rename_from_a_tree_row_opens_the_rename_dialog() {
    let mut app = app_with_filesystem_tree();

    let command = resolve_list(&mut app, &GuiListAct::Menu(folder_row_key(0, SUBFOLDER)))
        .expect("the sub-folder row resolves to a row menu");
    let GuiLibraryCommand::RowMenu { pressed, .. } = command else {
        panic!("expected a RowMenu command");
    };
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowMenu {
            pressed: pressed.clone(),
            rows: vec![pressed.clone()],
        },
    );

    // The Rename entry is at index 3 in ["Play All", "Shuffle", "Enqueue",
    // "Rename", "Delete"].
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::MenuEntry {
            row: pressed,
            index: 3,
        },
    );

    let overlay = with_stub_gui(&mut app, |core| core.gui.overlay.clone());
    assert!(
        matches!(overlay, Some(GuiOverlay::RenameFilesystem { .. })),
        "Rename opens the rename dialog, got {overlay:?}"
    );
}

// Contract (task 4.1, design D4 item 7): choosing Delete from a track tree
// row's menu raises the shared confirmation modal over the track target (the
// core's `ask_confirm` sets the pending overlay the GUI sync step later
// presents).
#[test]
fn delete_from_a_tree_row_opens_the_confirm_dialog() {
    let mut app = app_with_filesystem_tree();

    let command = resolve_list(
        &mut app,
        &GuiListAct::Menu(track_row_key(0, SUBFOLDER, TRACK)),
    )
    .expect("the track row resolves to a row menu");
    let GuiLibraryCommand::RowMenu { pressed, .. } = command else {
        panic!("expected a RowMenu command");
    };
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowMenu {
            pressed: pressed.clone(),
            rows: vec![pressed.clone()],
        },
    );

    // The Delete entry is at index 3 in ["Play", "Enqueue", "Rename",
    // "Delete"].
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::MenuEntry {
            row: pressed,
            index: 3,
        },
    );

    let pending = app.take_pending_overlay_for_test();
    assert!(
        matches!(
            pending,
            Some(mbv_ui_model::overlay::OverlayRequest::Confirm(_))
        ),
        "Delete raises the confirmation, got {pending:?}"
    );
}

// Contract (task 4.1, design D4 items 2 and 7): choosing Rename from the
// Hero's More-actions menu over a selected sub-folder opens the rename
// dialog.
#[test]
fn rename_from_the_hero_opens_the_rename_dialog() {
    let mut app = app_with_filesystem_tree();
    select_folder(&mut app, SUBFOLDER, None);

    let entries = hero_menu_entries(&mut app);
    let rename_index = entries
        .iter()
        .find(|(label, _)| label == "Rename")
        .map(|(_, index)| *index)
        .expect("the Hero menu carries Rename");

    let command = resolve_hero(&mut app, &GuiHeroAct::MenuEntry(rename_index))
        .expect("the Hero menu entry resolves");
    apply_gui_library_command(&mut app, command);

    let overlay = with_stub_gui(&mut app, |core| core.gui.overlay.clone());
    assert!(
        matches!(overlay, Some(GuiOverlay::RenameFilesystem { .. })),
        "Rename from the Hero opens the rename dialog, got {overlay:?}"
    );
}

// Contract (task 4.1, design D4 items 2 and 7): choosing Delete from the
// Hero's More-actions menu over a selected sub-folder raises the confirmation.
#[test]
fn delete_from_the_hero_opens_the_confirm_dialog() {
    let mut app = app_with_filesystem_tree();
    select_folder(&mut app, SUBFOLDER, None);

    let entries = hero_menu_entries(&mut app);
    let delete_index = entries
        .iter()
        .find(|(label, _)| label == "Delete")
        .map(|(_, index)| *index)
        .expect("the Hero menu carries Delete");

    let command = resolve_hero(&mut app, &GuiHeroAct::MenuEntry(delete_index))
        .expect("the Hero menu entry resolves");
    apply_gui_library_command(&mut app, command);

    let pending = app.take_pending_overlay_for_test();
    assert!(
        matches!(
            pending,
            Some(mbv_ui_model::overlay::OverlayRequest::Confirm(_))
        ),
        "Delete from the Hero raises the confirmation, got {pending:?}"
    );
}
