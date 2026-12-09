//! "Go to Library" on a queued Subsonic track (change `add-subsonic-service`,
//! task 9.7, design D13): the item's own `library_id`, `group_id`, and
//! `album_id` resolve the folder with no request, the tab settles on that
//! folder's Music destination, and the landing is held for the Client. A
//! folder the server no longer lists raises the library error and leaves the
//! active tab and any held landing unchanged.

use super::*;
use mbv_net::mock_http::MockHttp;
use mbv_queue::ServiceKind;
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
fn go_to_library(folder_id: &str) -> ContextAction {
    ContextAction::SubsonicGoToLibrary {
        library_id: folder_id.to_string(),
        group_id: String::new(),
        album_id: "al-1".to_string(),
        track_id: "t-2".to_string(),
    }
}

/// Contract (spec `item-library-navigation`, *A Subsonic queue item navigates
/// to its album*): a listed folder settles the tab on the folder's Music
/// destination and holds the landing the Client presents, with no library
/// error.
#[test]
fn a_listed_folder_settles_the_tab_and_holds_the_landing() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = app_with_one_folder();

    app.execute_context_action(Some(go_to_library(FOLDER_A)), None);

    assert_eq!(
        app.active_tab(),
        TabSelection::library(ServiceKind::Subsonic, 0),
        "the tab settles on the item's own folder"
    );
    assert_eq!(
        app.take_music_landing(),
        Some(crate::app::state::events::MusicLanding {
            folder_index: 0,
            library_id: FOLDER_A.to_string(),
            group_id: String::new(),
            album_id: "al-1".to_string(),
            track_id: "t-2".to_string(),
        }),
        "the landing names the album and the track the Client selects"
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "a listed folder raises no library error"
    );
}

/// Contract (spec `item-library-navigation`, *The folder is gone*): the
/// library error is raised and the active tab and the held landing stay
/// unchanged.
#[test]
fn a_missing_folder_raises_the_library_error_and_changes_nothing() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = app_with_one_folder();

    app.execute_context_action(Some(go_to_library("folder-gone")), None);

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
        app.take_music_landing(),
        None,
        "no landing is held for a folder that is gone"
    );
}
