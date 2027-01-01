//! The Subsonic arms of the Music reads and fetches (change
//! `add-subsonic-service`, tasks 9.2 and 9.3): the shape
//! `[subsonic.music] levels` selects, the album listing one album folder and
//! its disc folders assemble, a failed listing that keeps the content already
//! held, and the group warm-up's own folders. What the fill resolves an album's
//! artist from lives in [`level_fill`].
//!
//! Every fetch here runs over `mbv_net`'s mock transport, so the requests are
//! the client's own and no server is started.

use crate::app::music::MusicFetchError;
use crate::app::music::fetch::{GroupAlbumsLanding, fetch_bounded, music_group_albums_landing};
use crate::app::state::library_fetch_events::LibraryFetchEvent;
use crate::app::state::service_runtime::SubsonicRuntime;
use crate::app::tests::make_app_stub;
use crate::app::{App, LibEvent, MusicEvent};
use mbv_core::service_runtime::ServiceState;
use mbv_music_model::MusicService;
use mbv_music_model::{MusicAlbum, MusicKey, MusicLibraryRef};
use mbv_net::mock_http::MockHttp;
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient};
use std::time::Duration;

mod level_fill;

/// The server URL and account the mock transport authenticates as. The
/// password reaches no assertion except the ones that require its absence.
const SERVER_URL: &str = "http://127.0.0.1:1";
const PASSWORD: &str = "sesame";

/// The one Music folder the runtime lists, as `getMusicFolders` reported it.
const FOLDER_ID: &str = "folder-1";

/// A `getIndexes` answer with four entries: two album folders, a folder of
/// loose tracks, which reports no child folder, and a hidden `.pi` folder,
/// which no listing keeps (regression 2026-12-07).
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
                        {"id": "loose", "name": "Loose Tracks", "albumCount": 0},
                        {"id": "hidden", "name": ".pi", "albumCount": 1}
                    ]
                }
            ]
        }
    }
}"#;

/// A `getMusicDirectory` answer for one group folder: one album folder, one
/// hidden folder, and one loose track. Only the visible folder is an album.
const GROUP_DIRECTORY: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "grp-1",
            "child": [
                {"id": "al-3", "parent": "grp-1", "isDir": true, "title": "Third Album", "coverArt": "cov-3"},
                {"id": "hidden-dir", "parent": "grp-1", "isDir": true, "title": ".hidden"},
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
        service: MusicService::Subsonic,
        library_id: FOLDER_ID.into(),
    }
}

fn album_key(id: &str) -> MusicKey {
    MusicKey {
        service: MusicService::Subsonic,
        id: id.into(),
    }
}

/// The neutral rows one album list landed.
fn landed_albums(app: &mut App) -> Vec<MusicAlbum> {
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
        .recv_lib_event_within_for_test(Duration::from_secs(5))
        .expect("the listing lands on the shared library channel");
    app.handle_lib_event(event, None);
}

/// An `App` whose Subsonic runtime holds a client over `http` and lists one
/// Music folder, presenting its folders by `levels`.
fn subsonic_app(http: &MockHttp, levels: &[&str]) -> App {
    let mut app = make_app_stub();
    app.config.lock().unwrap().subsonic_music.levels =
        levels.iter().map(|level| (*level).to_owned()).collect();
    let client = SubsonicClient::new(
        SERVER_URL,
        "reader",
        &SubsonicAuth::Password(PASSWORD.into()),
    )
    .expect("the client builds")
    .with_test_agent(http.agent());
    let mut runtime = SubsonicRuntime::new(true);
    runtime.gate.state = ServiceState::Ready;
    runtime.gate.committed = Some(client);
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
    let mut app = subsonic_app(&http, &["album"]);

    let groups = app.music_groups(&library());
    app.music_fetch_group_albums(&library(), FOLDER_ID);
    let albums = landed_albums(&mut app);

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
    let albums = landed_albums(&mut app);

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
    let mut app = subsonic_app(&http, &["group", "album"]);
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

/// The album folder of the group shape's listing: one track naming its artist,
/// so the group's fill has something to vote.
const GROUP_ALBUM_TRACKS: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-3",
            "child": [
                {"id": "t-9", "parent": "al-3", "title": "Nine", "artist": "De La Soul", "track": 1, "suffix": "flac"}
            ]
        }
    }
}"#;

/// Contract (design D7 of `add-subsonic-service`): the group shape warms up one
/// level fill per group folder the library lists, and a folder that reports no
/// child folder is not a group. The fills run concurrently, so the test waits
/// for the two folders' own requests rather than for a count of them.
#[test]
fn the_group_shape_warm_up_fills_each_group_folder() {
    let http = MockHttp::new();
    http.respond_when("getIndexes", 200, INDEXES);
    http.respond_when("id=al-1", 200, GROUP_DIRECTORY);
    http.respond_when("id=al-2", 200, GROUP_DIRECTORY);
    http.respond_when("id=al-3", 200, GROUP_ALBUM_TRACKS);
    let mut app = subsonic_app(&http, &["group", "album"]);

    app.spawn_subsonic_music_group_warmup();
    land_music_event(&mut app);
    let filled = http.wait_for_requests_containing(&["id=al-1", "id=al-2"], Duration::from_secs(5));
    let requests = http.requests();

    assert!(
        filled,
        "each group folder is its own level fill: {requests:?}"
    );
    assert!(
        !requests.iter().any(|request| request.contains("id=loose")),
        "a folder that reports no child folder is not a group: {requests:?}"
    );
}

/// Contract (design D7 of `add-subsonic-service`): a `fetch` that panics panics
/// the caller of `fetch_bounded`, so a worker's panic never shifts an answer
/// onto another item. Issue #1118 moved the fetch onto workers that take the
/// next index from a counter; the panic still surfaces.
#[test]
#[should_panic(expected = "the fetch panicked")]
fn a_panicking_fetch_panics_the_caller() {
    let album_ids = ["al-1"];
    let _answers: Vec<String> =
        fetch_bounded(&album_ids, 1, |_album_id| panic!("the fetch panicked"));
}

/// A `getIndexes` answer whose one entry reports no child folder, so the folder
/// names no group at all.
const GROUP_FREE_INDEXES: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "indexes": {
            "index": [
                {
                    "name": "L",
                    "artist": [
                        {"id": "loose", "name": "Loose Tracks", "albumCount": 0}
                    ]
                }
            ]
        }
    }
}"#;

/// One album row of an album-level listing, by its folder id and its name.
fn album_row(id: &str, name: &str) -> MusicAlbum {
    MusicAlbum {
        id: id.into(),
        name: name.into(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: None,
    }
}

/// Contract (spec `subsonic-music-library`, *Refresh reloads the shown
/// content*): a folder listing a setup submit or cancel outlived still retires
/// the folder's in-flight mark. A landing that dropped with its mark set would
/// leave the collection selector waiting on a listing that already arrived, and
/// every later load would start nothing.
#[test]
fn a_stale_folder_listing_frees_its_in_flight_mark() {
    let http = MockHttp::new();
    let mut app = subsonic_app(&http, &["group", "album"]);
    app.subsonic_music.mark_loading_roots(FOLDER_ID);
    let stale = app.subsonic_runtime.generation();
    assert!(
        app.subsonic_runtime
            .cancel_setup(stale, ServiceState::Ready),
        "a setup submit replaces the running generation"
    );

    app.handle_subsonic_groups_fetched(stale, &library(), Ok(Vec::new()));

    assert!(
        !app.subsonic_music.is_loading_roots(FOLDER_ID),
        "the dropped landing still retires the folder's in-flight mark"
    );
}

/// Contract (spec `subsonic-music-library`, *Refresh reloads the shown
/// content*): an album listing a setup submit or cancel outlived retires the
/// album's in-flight mark for the reason the folder landing does.
#[test]
fn a_stale_album_listing_frees_its_in_flight_mark() {
    let http = MockHttp::new();
    let mut app = subsonic_app(&http, &["album"]);
    app.subsonic_music.mark_loading("al-1");
    let stale = app.subsonic_runtime.generation();
    assert!(
        app.subsonic_runtime
            .cancel_setup(stale, ServiceState::Ready),
        "a setup submit replaces the running generation"
    );

    app.handle_subsonic_album_tracks_fetched(stale, "al-1", Ok(Vec::new()));

    assert!(
        !app.subsonic_music.is_loading("al-1"),
        "the dropped landing still retires the album's in-flight mark"
    );
}

/// Contract (spec `subsonic-music-library`, *The folder shape comes from the
/// Subsonic levels setting*, scenario *Album-only shape*): each folder's
/// album-only rows are keyed by the folder that listed them, so two music
/// folders keep their own rows and an album of one never answers with the
/// other's facts.
#[test]
fn two_album_only_folders_keep_their_own_album_rows() {
    let http = MockHttp::new();
    let mut app = subsonic_app(&http, &["album"]);
    let generation = app.subsonic_runtime.generation();

    app.handle_subsonic_album_rows_fetched(
        generation,
        "folder-1".into(),
        None,
        vec![album_row("al-1", "First Album")],
    );
    app.handle_subsonic_album_rows_fetched(
        generation,
        "folder-2".into(),
        None,
        vec![album_row("al-2", "Second Album")],
    );

    let first = app.subsonic_music.album_row("al-1");
    let second = app.subsonic_music.album_row("al-2");
    assert_eq!(
        (
            first.map(|(_, row)| row.name.as_str()),
            second.map(|(_, row)| row.name.as_str())
        ),
        (Some("First Album"), Some("Second Album")),
        "the second folder's rows leave the first folder's own in place"
    );
}

/// Contract (spec `subsonic-music-library`, *The folder shape comes from the
/// Subsonic levels setting*; change `add-subsonic-service` design D13): a
/// folder listing that names no group has landed, so a per-frame load starts no
/// second request for it, while a refresh still reloads it.
#[test]
fn a_folder_listing_that_names_no_group_is_settled() {
    let http = MockHttp::new();
    http.respond_when("getIndexes", 200, GROUP_FREE_INDEXES);
    let mut app = subsonic_app(&http, &["group", "album"]);

    app.music_fetch_groups(&library());
    land_music_event(&mut app);
    app.music_fetch_groups(&library());

    assert!(
        app.music_groups(&library()).is_empty(),
        "the folder reports no group"
    );
    assert_eq!(
        http.request_count(),
        1,
        "the landed listing starts no second request for the folder"
    );

    app.music_refetch_groups(&library());
    assert!(
        http.wait_for_requests(2, Duration::from_secs(5)),
        "a refresh reloads the folder's listing"
    );
}
