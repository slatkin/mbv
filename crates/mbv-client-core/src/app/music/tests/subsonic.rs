//! The Subsonic arms of the Music reads and fetches (change
//! `add-subsonic-service`, task 9.2): the shape `[subsonic.music] levels`
//! selects, the album listing one album folder and its disc folders assemble,
//! and a failed listing that keeps the content already held.
//!
//! Every fetch here runs over `mbv_net`'s mock transport, so the requests are
//! the client's own and no server is started.

use crate::app::music::MusicFetchError;
use crate::app::music::fetch::{GroupAlbumsLanding, music_group_albums_landing};
use crate::app::state::library_fetch_events::LibraryFetchEvent;
use crate::app::state::service_runtime::SubsonicRuntime;
use crate::app::tests::make_app_stub;
use crate::app::{App, LibEvent, MusicEvent};
use mbv_core::service_runtime::ServiceState;
use mbv_music_model::{MusicAlbum, MusicKey, MusicLibraryRef};
use mbv_net::mock_http::MockHttp;
use mbv_queue::ServiceKind;
use mbv_subsonic::{MusicFolder, SubsonicClient};
use std::time::Duration;

/// The server URL and account the mock transport authenticates as. The
/// password reaches no assertion except the ones that require its absence.
const SERVER_URL: &str = "http://127.0.0.1:1";
const PASSWORD: &str = "sesame";

/// The one Music folder the runtime lists, as `getMusicFolders` reported it.
const FOLDER_ID: &str = "folder-1";

/// A `getIndexes` answer with three entries: two album folders and a folder of
/// loose tracks, which reports no child folder.
const INDEXES: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "indexes": {
            "index": [
                {
                    "name": "A",
                    "artist": [
                        {"id": "al-1", "name": "First Album", "coverArt": "cov-1", "albumCount": 2},
                        {"id": "al-2", "name": "Second Album"},
                        {"id": "loose", "name": "Loose Tracks", "albumCount": 0}
                    ]
                }
            ]
        }
    }
}"#;

/// A `getMusicDirectory` answer for one group folder: one album folder and one
/// loose track. Only the folder is an album.
const GROUP_DIRECTORY: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "grp-1",
            "child": [
                {"id": "al-3", "parent": "grp-1", "isDir": true, "title": "Third Album", "coverArt": "cov-3"},
                {"id": "loose-track", "parent": "grp-1", "title": "Loose", "suffix": "mp3"}
            ]
        }
    }
}"#;

/// A `getMusicDirectory` answer for a two-disc album: the first disc's track
/// and the second disc's folder.
const ALBUM_FOLDER: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-1",
            "child": [
                {"id": "t-1", "parent": "al-1", "title": "One", "artist": "De La Soul", "track": 1, "suffix": "flac"},
                {"id": "al-1-disc2", "parent": "al-1", "isDir": true, "title": "Disc 2"}
            ]
        }
    }
}"#;

/// The second disc's own listing: one track with no disc tag of its own.
const SECOND_DISC: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-1-disc2",
            "child": [
                {"id": "t-2", "parent": "al-1-disc2", "title": "Two", "artist": "De La Soul", "track": 1, "suffix": "flac"}
            ]
        }
    }
}"#;

fn library() -> MusicLibraryRef {
    MusicLibraryRef {
        service: ServiceKind::Subsonic,
        library_id: FOLDER_ID.into(),
    }
}

fn album_key(id: &str) -> MusicKey {
    MusicKey {
        service: ServiceKind::Subsonic,
        id: id.into(),
    }
}

/// The neutral rows one album list landed.
fn landed_albums(app: &App) -> Vec<MusicAlbum> {
    let event = app
        .wait_for_one_library_fetch_event_for_test(Duration::from_secs(5))
        .expect("the album list lands on the Client-only fetch channel");
    match event {
        LibraryFetchEvent::GroupAlbums { result, .. } => result.expect("the listing succeeded"),
        _ => panic!("the landed event is not a group album result"),
    }
}

/// The one music event a Subsonic listing worker sent.
fn land_music_event(app: &mut App) {
    let event = app
        .channels
        .lib_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the listing lands on the shared library channel");
    app.handle_lib_event(event, None);
}

/// An `App` whose Subsonic runtime holds a client over `http` and lists one
/// Music folder, presenting its folders by `levels`.
fn subsonic_app(http: &MockHttp, levels: &[&str]) -> App {
    let mut app = make_app_stub();
    app.config.lock().unwrap().subsonic_music.levels =
        levels.iter().map(|level| (*level).to_owned()).collect();
    let client = SubsonicClient::new(SERVER_URL, "reader", PASSWORD)
        .expect("the client builds")
        .with_test_agent(http.agent());
    let mut runtime = SubsonicRuntime::new(true);
    runtime.state = ServiceState::Ready;
    runtime.client = Some(client);
    runtime.folders = vec![MusicFolder {
        id: FOLDER_ID.into(),
        name: Some("Music".into()),
    }];
    app.subsonic_runtime = runtime;
    app
}

/// Contract (spec `subsonic-music-library`, *The folder shape comes from the
/// Subsonic levels setting*, scenario *Album-only shape*): with the default
/// `["album"]` shape the folder's own children are the albums of one implicit
/// group.
#[test]
fn the_album_only_shape_lists_the_folder_children_as_albums() {
    let http = MockHttp::new();
    http.respond(200, INDEXES);
    let app = subsonic_app(&http, &["album"]);

    let groups = app.music_groups(&library());
    app.music_fetch_group_albums(&library(), FOLDER_ID);
    let albums = landed_albums(&app);

    assert_eq!(
        groups,
        vec![mbv_music_model::MusicGroup {
            id: FOLDER_ID.into(),
            name: "Music".into(),
            child_count: None,
        }],
        "the album-only shape has one implicit group, the folder itself"
    );
    assert_eq!(
        albums
            .iter()
            .map(|album| album.id.as_str())
            .collect::<Vec<_>>(),
        vec!["al-1", "al-2", "loose"],
        "every entry is an album folder, whatever child count it reports"
    );
    assert_eq!(albums[0].cover_id.as_deref(), Some("cov-1"));
    let requests = http.requests();
    assert!(
        requests[0].contains("getIndexes") && requests[0].contains("musicFolderId=folder-1"),
        "the album-only shape reads the folder's index listing: {requests:?}"
    );
}

/// Contract (spec `subsonic-music-library`, *The folder shape comes from the
/// Subsonic levels setting*, scenario *Group shape*): with `["group",
/// "album"]` the folder's children are the groups, a folder that reports no
/// child folder is not one, and a group's children are its albums.
#[test]
fn the_group_shape_lists_the_folder_children_as_groups() {
    let http = MockHttp::new();
    http.respond(200, INDEXES);
    http.respond(200, GROUP_DIRECTORY);
    let mut app = subsonic_app(&http, &["group", "album"]);

    app.music_fetch_groups(&library());
    land_music_event(&mut app);
    let groups = app.music_groups(&library());
    app.music_fetch_group_albums(&library(), "grp-1");
    let albums = landed_albums(&app);

    assert_eq!(
        groups
            .iter()
            .map(|group| (group.id.as_str(), group.child_count))
            .collect::<Vec<_>>(),
        vec![("al-1", Some(2)), ("al-2", None)],
        "a folder with no child folder is not a group"
    );
    assert_eq!(
        albums
            .iter()
            .map(|album| (album.id.as_str(), album.name.as_str()))
            .collect::<Vec<_>>(),
        vec![("al-3", "Third Album")],
        "only a folder child of the group is an album"
    );
    assert_eq!(albums[0].cover_id.as_deref(), Some("cov-3"));
    let requests = http.requests();
    assert!(
        requests[1].contains("getMusicDirectory") && requests[1].contains("id=grp-1"),
        "the group shape reads the group folder's listing: {requests:?}"
    );
}

/// Contract (spec `subsonic-music-library`, *Albums, groups, and tracks come
/// from folders*, scenario *A multi-disc album*): an album folder and its disc
/// sub-folders list every track in disc and track order.
#[test]
fn a_multi_disc_album_lists_every_disc_in_order() {
    let http = MockHttp::new();
    http.respond_when("id=al-1-disc2", 200, SECOND_DISC);
    http.respond_when("id=al-1", 200, ALBUM_FOLDER);
    let mut app = subsonic_app(&http, &["album"]);

    app.music_fetch_album_tracks(&library(), "al-1");
    land_music_event(&mut app);
    let tracks = app.music_album_tracks(&album_key("al-1"));

    assert_eq!(
        tracks
            .iter()
            .map(|track| (track.title.as_str(), track.album_id.as_str()))
            .collect::<Vec<_>>(),
        vec![("One", "al-1"), ("Two", "al-1")],
        "the disc folders' tracks follow the album folder's own"
    );
    assert_eq!(http.request_count(), 2, "one request per disc folder");
}

/// Contract (spec `subsonic-music-library`, *Refresh reloads the shown
/// content*): a failed group listing reports the failure, and the landing rule
/// keeps the album list the destination already shows.
#[test]
fn a_failed_listing_keeps_the_held_albums() {
    let http = MockHttp::new();
    http.fail(std::io::ErrorKind::ConnectionRefused);
    let app = subsonic_app(&http, &["group", "album"]);
    let held = vec![MusicAlbum {
        id: "al-1".into(),
        name: "First Album".into(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: Some("cov-1".into()),
    }];

    app.music_fetch_group_albums(&library(), "grp-1");
    let event = app
        .wait_for_one_library_fetch_event_for_test(Duration::from_secs(5))
        .expect("the failed listing reports on the Client-only fetch channel");

    let LibraryFetchEvent::GroupAlbums { result, .. } = event else {
        panic!("the landed event is not a group album result");
    };
    assert!(matches!(result, Err(MusicFetchError::Subsonic(_))));
    assert!(matches!(
        music_group_albums_landing(Some(&held), result),
        GroupAlbumsLanding::KeepHeld(_)
    ));
}

/// Contract (spec `subsonic-music-library`, *Refresh reloads the shown
/// content*): a failed album listing keeps the track list the cache holds.
#[test]
fn a_failed_album_listing_keeps_the_cached_tracks() {
    let http = MockHttp::new();
    http.respond_when("id=al-1-disc2", 200, SECOND_DISC);
    http.respond_when("id=al-1", 200, ALBUM_FOLDER);
    let mut app = subsonic_app(&http, &["album"]);
    app.music_fetch_album_tracks(&library(), "al-1");
    land_music_event(&mut app);

    let generation = app.subsonic_runtime.generation();
    app.handle_lib_event(
        LibEvent::Music(MusicEvent::SubsonicAlbumTracksFetched {
            generation,
            album_id: "al-1".into(),
            result: Err(mbv_subsonic::SubsonicError::Unreachable),
        }),
        None,
    );
    let tracks = app.music_album_tracks(&album_key("al-1"));

    assert_eq!(
        tracks
            .iter()
            .map(|track| track.id.as_str())
            .collect::<Vec<_>>(),
        vec!["t-1", "t-2"],
        "the failed listing keeps the assembled tracks"
    );
}
