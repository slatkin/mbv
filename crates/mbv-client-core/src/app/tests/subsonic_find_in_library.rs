//! "Find in Library" on a queued Subsonic track (change `add-subsonic-service`,
//! task 9.7, design D13): the item's own `library_id`, `group_id`, and
//! `album_id` resolve the folder with no request, the tab settles on that
//! folder's Music destination, and the landing is held for the Client. A
//! folder the server no longer lists raises the library error and leaves the
//! active tab and any held landing unchanged.

use super::*;
use mbv_music_model::MusicService;
use mbv_net::mock_http::MockHttp;
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient};

const FOLDER_A: &str = "folder-a";

/// A `SubsonicClient` over `http`, as the committed setup carries one.
fn subsonic_client(http: &MockHttp) -> SubsonicClient {
    SubsonicClient::new(
        "http://127.0.0.1:1",
        "reader",
        &SubsonicAuth::Password("secret".into()),
    )
    .expect("the client builds")
    .with_test_agent(http.agent())
}

/// A stub `App` whose Subsonic Service is Ready and lists one Music folder.
fn app_with_one_folder() -> App {
    let http = MockHttp::new();
    let mut app = make_app_stub();
    app.install_subsonic_music_for_test(
        vec![MusicFolder {
            id: FOLDER_A.to_string(),
            name: Some("Music".to_string()),
        }],
        subsonic_client(&http),
    );
    app
}

/// The action one queued Subsonic track's menu entry carries.
fn find_in_library(folder_id: &str) -> ContextAction {
    ContextAction::FindInLibrary(mbv_ui_model::context_menu::FindInLibraryRequest::Subsonic {
        library_id: folder_id.to_string(),
        group_id: None,
        artist_name: None,
        album_id: Some("al-1".to_string()),
        track_id: Some("t-2".to_string()),
    })
}

/// The action a Subsonic artist result in Global Search carries: the folder
/// and the artist's name, with no album or track.
fn find_artist(folder_id: &str, artist_name: &str) -> ContextAction {
    ContextAction::FindInLibrary(mbv_ui_model::context_menu::FindInLibraryRequest::Subsonic {
        library_id: folder_id.to_string(),
        group_id: None,
        artist_name: Some(artist_name.to_string()),
        album_id: None,
        track_id: None,
    })
}

/// The action a Subsonic album result in Global Search carries: the folder,
/// its collection, and the album, with no track.
fn find_album(folder_id: &str, group_id: &str) -> ContextAction {
    ContextAction::FindInLibrary(mbv_ui_model::context_menu::FindInLibraryRequest::Subsonic {
        library_id: folder_id.to_string(),
        group_id: Some(group_id.to_string()),
        artist_name: None,
        album_id: Some("al-1".to_string()),
        track_id: None,
    })
}

/// Contract (spec `item-library-navigation`, *A Subsonic queue item navigates
/// to its album*): a listed folder resolves a pending Music find target for
/// the Client, with no library error.
#[test]
fn a_listed_folder_settles_the_tab_and_holds_the_landing() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = app_with_one_folder();

    app.execute_context_action(Some(find_in_library(FOLDER_A)), None);

    assert_eq!(
        app.take_pending_library_find(),
        Some(crate::app::state::events::LibraryFindTarget::Music {
            service: MusicService::Subsonic,
            lib_idx: 0,
            group_id: None,
            artist_id: None,
            artist_name: None,
            album_id: Some("al-1".to_string()),
            track_id: Some("t-2".to_string()),
        }),
        "the resolved target names the folder, album, and track the Client selects"
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "a listed folder raises no library error"
    );
}

/// Contract (spec `item-library-navigation`, *The folder is gone*): the
/// library error is raised and the active tab and the held target stay
/// unchanged.
#[test]
fn a_missing_folder_raises_the_library_error_and_changes_nothing() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = app_with_one_folder();

    app.execute_context_action(Some(find_in_library("folder-gone")), None);

    assert!(
        matches!(app.try_recv_lib_event(), Some(LibEvent::Error(_))),
        "a folder the server no longer lists is the library-error path"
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

/// Contract (spec `item-library-navigation`, *Artist from Global Search opens
/// its Artist page*; design D4): an artist hit names the folder and the
/// artist's name, and nothing below the artist.
#[test]
fn an_artist_hit_resolves_the_folder_and_artist_name() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = app_with_one_folder();

    app.execute_context_action(Some(find_artist(FOLDER_A, "Miles Davis")), None);

    assert_eq!(
        app.take_pending_library_find(),
        Some(crate::app::state::events::LibraryFindTarget::Music {
            service: MusicService::Subsonic,
            lib_idx: 0,
            group_id: None,
            artist_id: None,
            artist_name: Some("Miles Davis".to_string()),
            album_id: None,
            track_id: None,
        })
    );
    assert!(app.try_recv_lib_event().is_none());
}

/// Contract (spec `item-library-navigation`, *Subsonic album from Global
/// Search lands on a cold Music destination*; design D4): an album hit names
/// its collection and album, with no track.
#[test]
fn an_album_hit_resolves_the_folder_collection_and_album() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = app_with_one_folder();

    app.execute_context_action(Some(find_album(FOLDER_A, "g-1")), None);

    assert_eq!(
        app.take_pending_library_find(),
        Some(crate::app::state::events::LibraryFindTarget::Music {
            service: MusicService::Subsonic,
            lib_idx: 0,
            group_id: Some("g-1".to_string()),
            artist_id: None,
            artist_name: None,
            album_id: Some("al-1".to_string()),
            track_id: None,
        })
    );
    assert!(app.try_recv_lib_event().is_none());
}

/// Design D4: an artist hit names a folder that is gone exactly the way a
/// track's does, so it raises the same library error.
#[test]
fn an_artist_hit_on_a_missing_folder_raises_the_library_error() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = app_with_one_folder();

    app.execute_context_action(Some(find_artist("folder-gone", "Miles Davis")), None);

    assert!(matches!(app.try_recv_lib_event(), Some(LibEvent::Error(_))));
    assert_eq!(app.take_pending_library_find(), None);
}
