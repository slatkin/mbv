//! "Find in Library" on a queued Subsonic track (change `add-subsonic-service`,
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
use mbv_music_model::{MusicLibraryRef, MusicService};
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
        app.set_library_music_album_only(&MusicLibraryRef {
            service: MusicService::Subsonic,
            library_id: (*id).to_string(),
        });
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
fn find_in_library(folder_id: &str) -> ContextAction {
    find_in_library_in(folder_id, ALBUM, TRACK)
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
    let GuiHeroBodyFrame::Tracklist { list, .. } = &hero.body else {
        panic!("a picked album paints its tracklist");
    };
    (
        list.rows.iter().map(|row| row.key.clone()).collect(),
        list.selected.clone(),
    )
}

/// Contract (spec `item-library-navigation`, *A Subsonic queue item navigates
/// to its album*, scenario *Find in Library on a Subsonic track*): the folder's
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

    app.execute_context_action(Some(find_in_library(FOLDER_A)), None);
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
            .music_kept_albums
            .get(&dest)
            .and_then(|pick| pick.saved())
            .cloned()),
        Some(ALBUM.to_string()),
        "the album is the destination's kept album"
    );
}

/// Contract (spec `item-library-navigation`, *A member of an aggregate*; change
/// `tree-accordion-library-roots` design D9): an aggregate destination keeps the
/// item's album, so its Hero shows the album of the member folder the queue row
/// named while every member's list paints.
#[test]
fn a_member_landing_keeps_its_own_folders_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUM_DIRECTORY);
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A, FOLDER_B]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        seed_group_albums(gui, dest.with_library_index(1), FOLDER_B);
    });

    app.execute_context_action(Some(find_in_library(FOLDER_B)), None);
    let section = painted_section(&mut app);

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_kept_albums
            .get(&dest)
            .and_then(|pick| pick.saved())
            .cloned()),
        Some(ALBUM.to_string()),
        "the album is the aggregate destination's kept album"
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

    app.execute_context_action(Some(find_in_library("folder-gone")), None);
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

/// The disc subfolder of a multi-disc album: the folder a track of it names,
/// and the album folder that lists it as its parent.
const DISC: &str = "disc-1";

/// A `getMusicDirectory` answer for a disc subfolder: no child of its own, and
/// the album folder it sits in as its parent, as a multi-disc album's server
/// reports it.
const DISC_DIRECTORY: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {"id": "disc-1", "parent": "al-1", "child": []}
    }
}"#;

/// A stub `App` whose Subsonic Service is Ready and lists `folders` in the
/// `["group", "album"]` shape: each folder's own `getIndexes` listing is its
/// group level, so a folder whose listing has not landed lists no group.
fn app_with_grouped_subsonic_folders(http: &MockHttp, folders: &[&str]) -> App {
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
    app
}

/// The action one Subsonic track's menu entry carries, for `folder_id`, the
/// album folder `album_id` its hit names, and the track `track_id`.
fn find_in_library_in(folder_id: &str, album_id: &str, track_id: &str) -> ContextAction {
    ContextAction::FindInLibrary(mbv_ui_model::context_menu::FindInLibraryRequest::Subsonic {
        library_id: folder_id.to_string(),
        group_id: None,
        artist_name: None,
        album_id: Some(album_id.to_string()),
        track_id: Some(track_id.to_string()),
    })
}

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1): a
/// folder whose own group listing has not landed paints no collection, so the
/// find waits for it instead of reporting the album missing from an empty
/// catalog.
#[test]
fn a_cold_folder_listing_waits_instead_of_missing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_grouped_subsonic_folders(&http, &[FOLDER_A]);

    app.execute_context_action(Some(find_in_library(FOLDER_A)), None);
    let section = painted_section(&mut app);

    assert!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui.pending_find.is_some()),
        "the find waits for the folder's own group listing"
    );
    assert!(
        section.list.reveal.is_none(),
        "no reveal names a row of a catalog that has not landed"
    );
    assert_eq!(
        app.newest_toast_text(),
        "",
        "a catalog still on its way reports no failure"
    );
}

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1): a
/// folder whose own group listing failed never lands and no frame retries it,
/// so the find settles with the library's failure instead of waiting for it.
#[test]
fn a_failed_folder_listing_settles_the_find_as_the_library_failure() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.fail(std::io::ErrorKind::ConnectionRefused);
    let mut app = app_with_grouped_subsonic_folders(&http, &[FOLDER_A]);

    app.execute_context_action(Some(find_in_library(FOLDER_A)), None);
    painted_section(&mut app);
    assert!(
        app.drain_lib_event_blocking_for_test(std::time::Duration::from_secs(2)),
        "the folder's own listing reported its failure"
    );
    while app.drain_lib_event() {}
    let section = painted_section(&mut app);

    assert!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui.pending_find.is_none()),
        "the find settles instead of waiting for a listing that never lands"
    );
    assert!(
        section.list.reveal.is_none(),
        "no reveal names a row the failed catalog cannot paint"
    );
    assert_eq!(
        app.newest_toast_text(),
        "Error: Could not load this music library",
        "the settle reports the library's failure"
    );
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Error);
}

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1): a
/// multi-disc album's track hit names the disc subfolder that holds it, so the
/// find walks that folder up to the album folder the tree lists — one parent
/// read — and then lands on the track as any single-disc hit does.
#[test]
fn a_multi_disc_track_lands_on_the_album_that_holds_its_disc() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("id=disc-1", 200, DISC_DIRECTORY);
    http.respond_when("id=al-1", 200, ALBUM_DIRECTORY);
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| seed_group_albums(gui, dest, FOLDER_A));

    app.execute_context_action(Some(find_in_library_in(FOLDER_A, DISC, TRACK)), None);
    let first = painted_section(&mut app);
    assert!(
        first.list.reveal.is_none(),
        "the disc subfolder the hit names is no row the tree paints"
    );
    assert!(
        http.wait_for_requests_containing(&["id=disc-1"], std::time::Duration::from_secs(2)),
        "the find read the disc folder's parent"
    );
    crate::gui_core::test_support::wait_for_client_event(&mut app);

    // The parent re-targets the find at the album folder, which then loads its
    // own tracklist the way any album landing does.
    let _ = painted_section(&mut app);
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
        "the destination shows the album that holds the disc"
    );
}

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1): one
/// parent read per request — a server that names a folder as its own parent
/// fails the find instead of spinning it, and asks nothing further.
#[test]
fn a_disc_folder_that_names_itself_as_its_parent_fails_the_find() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("id=disc-1", 200, SELF_PARENT_DIRECTORY);
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| seed_group_albums(gui, dest, FOLDER_A));

    app.execute_context_action(Some(find_in_library_in(FOLDER_A, DISC, TRACK)), None);
    painted_section(&mut app);
    assert!(
        http.wait_for_requests_containing(&["id=disc-1"], std::time::Duration::from_secs(2)),
        "the find read the disc folder's parent"
    );
    crate::gui_core::test_support::wait_for_client_event(&mut app);
    let section = painted_section(&mut app);

    assert!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui.pending_find.is_none()),
        "the find settles instead of walking the same folder twice"
    );
    assert!(section.list.reveal.is_none());
    assert_eq!(
        app.newest_toast_text(),
        "Error: Album is no longer in this library"
    );
    assert_eq!(
        http.request_count(),
        1,
        "one parent read per request, and nothing after it"
    );
}

/// A `getMusicDirectory` answer for a folder that names itself as its own
/// parent: the server's answer a walk must not follow.
const SELF_PARENT_DIRECTORY: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {"id": "disc-1", "parent": "disc-1", "child": []}
    }
}"#;

/// A `getMusicDirectory` answer for a single-disc album folder: the group
/// folder the tree lists it under as its parent, which no album row holds.
const GROUP_PARENT_DIRECTORY: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {"id": "al-1", "parent": "folder-a", "child": []}
    }
}"#;

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1, PR
/// 1165 review): a failed read of the disc folder's parent answers nothing, so
/// the find that asked fails on its next tick instead of waiting on a read that
/// already landed, and a later find on the same disc asks the server again —
/// the failure is no cached "the server named no parent".
#[test]
fn a_failed_disc_parent_read_fails_the_find_and_is_asked_again() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    // The transient error a restarting or overloaded server reports.
    http.respond_when("id=disc-1", 500, "");
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| seed_group_albums(gui, dest, FOLDER_A));

    app.execute_context_action(Some(find_in_library_in(FOLDER_A, DISC, TRACK)), None);
    painted_section(&mut app);
    assert!(
        http.wait_for_requests_containing(&["id=disc-1"], std::time::Duration::from_secs(2)),
        "the find read the disc folder's parent"
    );
    crate::gui_core::test_support::wait_for_client_event(&mut app);
    let section = painted_section(&mut app);

    assert!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui.pending_find.is_none()),
        "the failed read ends the find instead of leaving it waiting"
    );
    assert!(
        section.list.reveal.is_none(),
        "no reveal names a row a failed walk cannot find"
    );
    assert_eq!(
        app.newest_toast_text(),
        "Error: Album is no longer in this library"
    );
    let asked = http.request_count();

    app.execute_context_action(Some(find_in_library_in(FOLDER_A, DISC, TRACK)), None);
    painted_section(&mut app);

    assert!(
        http.wait_for_requests(asked + 1, std::time::Duration::from_secs(2)),
        "a later find on the same disc asks the parent read again"
    );
    assert_eq!(
        http.requests()
            .iter()
            .filter(|request| request.contains("id=disc-1"))
            .count(),
        2,
        "the request the later find sent is the disc folder's parent read"
    );
}

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1): a
/// destination whose own catalog has landed and whose album list is still on
/// its way keeps the find waiting on that list, and starts no walk up to the
/// track's parent folder — a cold catalog answers it with the group folder the
/// tree lists no album under.
#[test]
fn a_track_find_waits_while_the_album_list_is_still_loading() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("id=al-1", 200, GROUP_PARENT_DIRECTORY);
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.music_albums
            .entry(dest)
            .or_default()
            .insert(FOLDER_A.to_string(), GuiGroupAlbums::Loading);
    });

    app.execute_context_action(Some(find_in_library(FOLDER_A)), None);
    let section = painted_section(&mut app);

    let (album_id, walked, started) = crate::gui_core::test_support::stub_gui_state(|gui| {
        let pending = gui
            .pending_find
            .as_ref()
            .expect("a find over a loading album list keeps waiting");
        let album_id = match &pending.target {
            mbv_client_core::state::events::LibraryFindTarget::Music { album_id, .. } => {
                album_id.clone()
            }
            _ => None,
        };
        (
            album_id,
            pending.disc_parent_walked,
            pending
                .started_loads
                .contains(&format!("disc-parent:{ALBUM}")),
        )
    });

    assert_eq!(
        album_id,
        Some(ALBUM.to_string()),
        "the find still names the album its hit named"
    );
    assert!(
        !walked && !started,
        "no walk to the parent folder starts while the album list is still loading"
    );
    assert!(
        section.list.reveal.is_none(),
        "no reveal names a row the loading catalog cannot paint"
    );
    assert_eq!(
        app.newest_toast_text(),
        "",
        "an album list still on its way reports no failure"
    );
}
