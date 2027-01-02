//! Tests of the Filesystem Grouped view context menus and Hero More-actions
//! (change `filesystem-item-rename-delete`, task 4.2, design D4 item 3): a
//! group sub-folder collection row offers Rename and Delete while an
//! aggregated library root collection row omits them; album and track rows
//! append Rename and Delete after Enqueue, resolving the owning member folder
//! through `music_row_destination`; artist rows keep no Rename/Delete; the
//! Album Hero's More-actions gain Rename and Delete with the destructive tone
//! on Delete; and Delete on an album row opens the confirmation.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;
use crate::gui_core::gui_library::filesystem_folders::FilesystemViewMode;
use mbv_music_model::MusicTrack;

const ROOT_A: &str = "/library/music-a";
const ROOT_B: &str = "/library/music-b";
const GROUP: &str = "/library/music-a/Jazz";
const ALBUM_B: &str = "/library/music-b/Second Album";
const TRACK_B: &str = "/library/music-b/Second Album/1-02 Two.flac";

/// One album as a folder's listing lands it.
fn folder_album(id: &str, name: &str) -> MusicAlbum {
    MusicAlbum {
        id: id.to_string(),
        name: name.to_string(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: None,
    }
}

/// One audio track as a folder read lands it.
fn track(id: &str, album_id: &str) -> MusicTrack {
    MusicTrack {
        id: id.to_owned(),
        title: id.to_owned(),
        album_id: album_id.to_owned(),
        disc: 1,
        number: 1,
        duration_secs: 120,
        artist: String::new(),
    }
}

/// A stub `App` with one readable Filesystem folder, non-aggregated, in
/// Grouped view with the Library panel focused.
fn app_with_single_folder() -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(ROOT_A, true)]);
    app.config_for_test(|config| {
        config.filesystem.music.levels = vec!["group".to_owned(), "album".to_owned()];
        config.filesystem.music.aggregate_libraries = false;
    });
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));
    app.set_panel_focus_for_test(PanelFocus::Library);
    stub_gui_state(|gui| {
        gui.set_filesystem_view_mode(MusicDestination::filesystem(0), FilesystemViewMode::Grouped);
    });
    app
}

/// A stub `App` with two readable Filesystem folders aggregated into one
/// destination, in Grouped view with the Library panel focused.
fn app_with_two_folders() -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(ROOT_A, true), (ROOT_B, true)]);
    app.config_for_test(|config| config.filesystem.music.aggregate_libraries = true);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));
    app.set_panel_focus_for_test(PanelFocus::Library);
    stub_gui_state(|gui| {
        gui.set_filesystem_view_mode(MusicDestination::filesystem(0), FilesystemViewMode::Grouped);
    });
    app
}

/// Seed the second folder's album store as a landed listing leaves it, so the
/// row's album resolves to that folder.
fn seed_second_folder_album() {
    stub_gui_state(|gui| {
        gui.music_albums
            .entry(MusicDestination::filesystem(1))
            .or_default()
            .insert(
                ROOT_B.to_string(),
                GuiGroupAlbums::Loaded(vec![folder_album(ALBUM_B, "Second Album")]),
            );
    });
}

/// Resolve a list act over the stub app and return the command.
fn resolve_list(app: &mut App, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    with_stub_gui(app, |core| core.resolve_library_list(act))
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

/// The Filesystem Music destination of the aggregate's lead folder.
fn dest() -> MusicDestination {
    MusicDestination::filesystem(0)
}

/// Land the one library event the worker sent, as the Client's drain does.
fn land_one_library_event(app: &mut App) {
    let event = app
        .recv_lib_event_within_for_test(std::time::Duration::from_secs(2))
        .expect("the worker reports its result");
    app.handle_lib_event(event, None);
}

// Contract (task 4.2, design D4 item 3): a right press on a non-aggregated
// group sub-folder collection row opens a menu offering Play All, Shuffle,
// Enqueue, Rename, and Delete, with the destructive tone on Delete alone —
// the group folder lies strictly inside the library root, so the eligibility
// gate answers a target.
#[test]
fn a_group_folder_collection_row_menu_offers_rename_and_delete() {
    let mut app = app_with_single_folder();

    let entries = open_row_menu(&mut app, &GuiRowKey::new(format!("collection:{GROUP}")))
        .expect("the group folder collection row opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Play All", "Shuffle", "Enqueue", "Rename", "Delete"]
    );
    let destructive: Vec<bool> = entries.iter().map(|(_, d)| *d).collect();
    assert_eq!(
        destructive,
        vec![false, false, false, false, true],
        "only Delete paints the destructive tone"
    );
}

// Contract (task 4.2, design D4 item 3): a right press on an aggregated
// library root collection row omits Rename and Delete — the collection key
// equals the member's library root, so the eligibility gate refuses it.
#[test]
fn an_aggregated_root_collection_row_menu_omits_rename_and_delete() {
    let mut app = app_with_two_folders();

    let entries = open_row_menu(&mut app, &GuiRowKey::new(format!("collection:{ROOT_A}")))
        .expect("the aggregated root collection row opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Play All", "Shuffle", "Enqueue"],
        "the library root offers playback alone"
    );
}

// Contract (task 4.2, design D4 item 3): a right press on a Filesystem album
// row in Grouped view appends Rename and Delete after Enqueue, resolved
// against the owning member folder's library root.
#[test]
fn an_album_row_menu_appends_rename_and_delete() {
    let mut app = app_with_two_folders();
    seed_second_folder_album();

    let entries = open_row_menu(
        &mut app,
        &GuiRowKey::new(format!("collection:{ROOT_B}/album:{ALBUM_B}")),
    )
    .expect("the album row opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Play All", "Shuffle", "Enqueue", "Rename", "Delete"]
    );
    let destructive: Vec<bool> = entries.iter().map(|(_, d)| *d).collect();
    assert_eq!(
        destructive,
        vec![false, false, false, false, true],
        "only Delete paints the destructive tone"
    );
}

// Contract (task 4.2, design D4 item 3): a right press on an artist row in
// Grouped view keeps the playback entries alone — a synthesized artist row
// constructs no FilesystemItemTarget, so no Rename or Delete appears.
#[test]
fn an_artist_row_menu_omits_rename_and_delete() {
    let mut app = app_with_two_folders();
    seed_second_folder_album();

    // The album has an empty artist and a name no folder parse reads, so the
    // grouping assigns the fallback artist "Unknown Artist".
    let entries = open_row_menu(
        &mut app,
        &GuiRowKey::new(format!(
            "collection:{ROOT_B}/artist:fallback:Unknown Artist"
        )),
    )
    .expect("the artist row opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Play", "Shuffle", "Enqueue"],
        "an artist row offers playback alone, no Rename or Delete"
    );
}

// Contract (task 4.2, design D4 item 3): an album row of an aggregate's
// second folder resolves against the second folder's own library root, so it
// gets Rename and Delete — the aggregate's `dest` names only its first
// folder, and `music_row_destination` routes to the owning member.
#[test]
fn a_second_folder_album_row_resolves_against_its_own_root() {
    let mut app = app_with_two_folders();
    seed_second_folder_album();

    // The album lives under ROOT_B, not ROOT_A. If the resolution used the
    // aggregate lead's root (ROOT_A), the eligibility gate would refuse the
    // path (it is not inside ROOT_A) and no Rename/Delete would appear.
    let entries = open_row_menu(
        &mut app,
        &GuiRowKey::new(format!("collection:{ROOT_B}/album:{ALBUM_B}")),
    )
    .expect("the second folder's album row opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Play All", "Shuffle", "Enqueue", "Rename", "Delete"],
        "the second folder's album resolves against its own root"
    );
}

// Contract (task 4.2, design D4 item 3): a right press on a Filesystem track
// row in Grouped view appends Rename and Delete after Enqueue, resolved as a
// file against the owning member folder's library root.
#[test]
fn a_track_row_menu_appends_rename_and_delete() {
    let mut app = app_with_two_folders();
    app.install_filesystem_album_tracks_for_test(vec![track(TRACK_B, ALBUM_B)]);
    seed_second_folder_album();

    // Open the album so its tracks land in the cache the projection reads.
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::OpenAlbum {
            dest: dest(),
            album_id: ALBUM_B.to_owned(),
        },
    );
    land_one_library_event(&mut app);

    let entries = open_row_menu(
        &mut app,
        &GuiRowKey::new(format!("collection:{ROOT_B}/track:{TRACK_B}")),
    )
    .expect("the track row opens a menu");

    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(labels, vec!["Play", "Enqueue", "Rename", "Delete"]);
    let destructive: Vec<bool> = entries.iter().map(|(_, d)| *d).collect();
    assert_eq!(
        destructive,
        vec![false, false, false, true],
        "only Delete paints the destructive tone"
    );
}

// Contract (task 4.2, design D4 item 7): choosing Delete from a Filesystem
// album row's menu raises the shared confirmation modal over the album
// target.
#[test]
fn delete_from_an_album_row_opens_the_confirm_dialog() {
    let mut app = app_with_two_folders();
    seed_second_folder_album();

    let command = resolve_list(
        &mut app,
        &GuiListAct::Menu(GuiRowKey::new(format!(
            "collection:{ROOT_B}/album:{ALBUM_B}"
        ))),
    )
    .expect("the album row resolves to a row menu");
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

    // The Delete entry is at index 4 in ["Play All", "Shuffle", "Enqueue",
    // "Rename", "Delete"].
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::MenuEntry {
            row: pressed,
            index: 4,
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

// Contract (task 4.2, design D4 item 3): the Album Hero's More-actions menu
// builds from the album's row menu minus the Hero's own button labels, so it
// gains Rename and Delete, with the destructive tone on Delete.
#[test]
fn the_album_hero_more_actions_show_rename_and_destructive_delete() {
    let mut app = app_with_two_folders();
    seed_second_folder_album();

    // Pick the album so the Hero shows it.
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowAlbum {
            dest: dest(),
            album_id: ALBUM_B.to_owned(),
        },
    );

    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the Filesystem destination paints its section");
    let hero = section.hero.expect("the album Hero paints");

    let labels: Vec<&str> = hero.menu.iter().map(|entry| entry.label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Rename", "Delete"],
        "the Hero buttons already send Play All, Shuffle, and Enqueue"
    );
    let destructive: Vec<bool> = hero.menu.iter().map(|entry| entry.destructive).collect();
    assert_eq!(
        destructive,
        vec![false, true],
        "only Delete paints the destructive tone"
    );
}
