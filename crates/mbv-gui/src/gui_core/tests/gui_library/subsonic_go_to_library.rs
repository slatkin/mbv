//! "Go to Library" on a queued Subsonic track (change `add-subsonic-service`,
//! task 9.7, design D13): the landing presents the item's album with the track
//! selected in its tracklist, an aggregate destination opens with the item's
//! folder as its only checked member, and a folder the server no longer lists
//! leaves the painted destination and the selection as they were.
//!
//! The Service boundary is the in-memory mock transport, so no request leaves
//! the process, and the frame under test is the section the window paints.

use super::*;
use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::GuiRowKey;
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient};
use mbv_ui_model::context_menu::ContextAction;

const FOLDER_A: &str = "folder-a";
const FOLDER_B: &str = "folder-b";
const ALBUM: &str = "al-1";
const TRACK: &str = "t-2";

/// A `getMusicDirectory` answer for the album folder: two tracks and no child
/// folder, so the album listing is one request.
const ALBUM_DIRECTORY: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-1",
            "child": [
                {"id": "t-1", "parent": "al-1", "title": "One", "track": 1, "suffix": "flac"},
                {"id": "t-2", "parent": "al-1", "title": "Two", "track": 2, "suffix": "flac"}
            ]
        }
    }
}"#;

/// A client over `http`, as the committed setup carries one.
fn subsonic_client(http: &MockHttp) -> SubsonicClient {
    SubsonicClient::new(
        "http://127.0.0.1:1",
        "reader",
        &SubsonicAuth::Password("secret".into()),
    )
    .expect("the client builds")
    .with_test_agent(http.agent())
}

/// A stub `App` whose Subsonic Service is Ready and lists `folders`. Every
/// folder takes the album-only shape, so one folder is its own group.
fn app_with_subsonic_folders(http: &MockHttp, folders: &[&str]) -> App {
    let mut app = make_app_stub();
    app.install_subsonic_music_for_test(
        folders
            .iter()
            .map(|id| MusicFolder {
                id: (*id).to_string(),
                name: Some(format!("Music {id}")),
            })
            .collect(),
        subsonic_client(http),
    );
    for id in folders {
        app.set_library_music_album_only(id);
    }
    app
}

/// One album as a member's listing lands it.
fn album(id: &str, name: &str) -> MusicAlbum {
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

/// Seed `dest`'s `group_id` album list as a landed fetch leaves it.
fn seed_group_albums(gui: &mut GuiClientState, dest: MusicDestination, group_id: &str) {
    gui.music_albums.entry(dest).or_default().insert(
        group_id.to_string(),
        GuiGroupAlbums::Loaded(vec![album(ALBUM, "First Album")]),
    );
}

/// The action one queued Subsonic track's menu entry carries, for `folder_id`.
fn go_to_library(folder_id: &str) -> ContextAction {
    ContextAction::SubsonicGoToLibrary {
        library_id: folder_id.to_string(),
        group_id: String::new(),
        album_id: ALBUM.to_string(),
        track_id: TRACK.to_string(),
    }
}

/// The section the window paints for the active destination.
fn painted_section(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the presented destination paints a section")
}

/// The Hero body's track row keys and the row it fills.
fn hero_body(section: &GuiLibrarySection) -> (Vec<GuiRowKey>, Option<GuiRowKey>) {
    let hero = section
        .hero
        .as_ref()
        .expect("the Hero paints the picked album");
    let GuiHeroBodyFrame::Workspace(list) = &hero.body else {
        panic!("a picked album paints its tracklist");
    };
    (
        list.rows.iter().map(|row| row.key.clone()).collect(),
        list.selected.clone(),
    )
}

/// Contract (spec `item-library-navigation`, *A Subsonic queue item navigates
/// to its album*, scenario *Go to Library on a Subsonic track*): the folder's
/// Music destination is active with the track's album picked and the track
/// selected in the tracklist once its tracks are available.
#[test]
fn a_landing_presents_the_album_with_the_track_selected() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUM_DIRECTORY);
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| seed_group_albums(gui, dest, FOLDER_A));

    app.execute_context_action(Some(go_to_library(FOLDER_A)), None);
    painted_section(&mut app);
    assert!(
        app.drain_lib_event_blocking_for_test(std::time::Duration::from_secs(2)),
        "the landing started the album's listing"
    );
    while app.drain_lib_event() {}
    let section = painted_section(&mut app);

    let (rows, selected) = hero_body(&section);
    assert_eq!(
        selected,
        Some(GuiRowKey::new(TRACK)),
        "the track the queue row named is the filled row"
    );
    assert!(
        rows.contains(&GuiRowKey::new(TRACK)),
        "the filled row is one the painted tracklist holds, got {rows:?}"
    );
    assert_eq!(
        section.hero.as_ref().map(|hero| hero.title.as_str()),
        Some("First Album"),
        "the destination shows the item's album"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_union_picks
            .get(&dest)
            .cloned()),
        Some(ALBUM.to_string()),
        "the album is the destination's pick"
    );
}

/// Contract (spec `item-library-navigation`, *A member of an aggregate*): an
/// aggregate destination opens with the item's folder as its only checked
/// member, and the album is that member's pick.
#[test]
fn a_member_landing_checks_only_its_own_folder() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUM_DIRECTORY);
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A, FOLDER_B]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        seed_group_albums(gui, dest.with_library_index(1), FOLDER_B);
    });

    app.execute_context_action(Some(go_to_library(FOLDER_B)), None);
    let section = painted_section(&mut app);

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .library_groups
            .get(&dest)
            .map(|selection| selection.set.clone())),
        Some(GuiCollectionSet::Checked(vec![FOLDER_B.to_string()])),
        "the aggregate destination checks the item's own folder alone"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .library_picks
            .get(&(dest, FOLDER_B.to_string()))
            .cloned()),
        Some(ALBUM.to_string()),
        "the album is the checked member's pick"
    );
    assert_eq!(
        section.hero.as_ref().map(|hero| hero.title.as_str()),
        Some("First Album"),
        "the aggregate destination shows the member's album"
    );
}

/// Contract (spec `item-library-navigation`, *The folder is gone*): the
/// library-error path runs and the painted destination and its selection stay
/// as they were.
#[test]
fn a_missing_folder_leaves_the_view_unchanged() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| seed_group_albums(gui, dest, FOLDER_A));
    let before = painted_section(&mut app);

    app.execute_context_action(Some(go_to_library("folder-gone")), None);
    let after = painted_section(&mut app);

    assert_eq!(after.list, before.list, "the same list stays painted");
    assert_eq!(
        after.hero, before.hero,
        "the Hero and its tracklist stay as they were"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui.music_track_picks.len()),
        0,
        "no landing arms a track selection"
    );
}
