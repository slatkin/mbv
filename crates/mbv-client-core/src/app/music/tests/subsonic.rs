//! The Subsonic arms of the Music reads and fetches (change
//! `add-subsonic-service`, tasks 9.2 and 9.3): the shape
//! `[subsonic.music] levels` selects, the album listing one album folder and
//! its disc folders assemble, a failed listing that keeps the content already
//! held, and the level fill's album artist read with its track vote as the
//! fallback.
//!
//! Every fetch here runs over `mbv_net`'s mock transport, so the requests are
//! the client's own and no server is started.

use crate::app::music::MusicFetchError;
use crate::app::music::fetch::{
    GroupAlbumsLanding, MAX_LEVEL_ALBUM_LISTINGS, fetch_bounded, music_group_albums_landing,
};
use crate::app::state::library_fetch_events::LibraryFetchEvent;
use crate::app::state::service_runtime::SubsonicRuntime;
use crate::app::tests::make_app_stub;
use crate::app::{App, LibEvent, MusicEvent};
use mbv_core::service_runtime::ServiceState;
use mbv_music_model::{MusicAlbum, MusicKey, MusicLibraryRef};
use mbv_net::mock_http::MockHttp;
use mbv_queue::ServiceKind;
use mbv_subsonic::{IndexChild, MusicFolder, SubsonicAuth, SubsonicClient};
use mbv_ui_model::music_grouping::derive_album_artist;
use std::collections::HashMap;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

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

/// A `getIndexes` answer for the three album folders of one album-only level:
/// the album that names one artist four times out of five, the album whose name
/// carries its artist and year, and the album that votes for another artist.
const LEVEL_INDEXES: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "indexes": {
            "index": [
                {
                    "name": "A",
                    "artist": [
                        {"id": "al-1", "name": "First Album", "albumCount": 1},
                        {"id": "al-2", "name": "Daft Punk (2001) Discovery", "albumCount": 1},
                        {"id": "al-3", "name": "Third Album", "albumCount": 1}
                    ]
                }
            ]
        }
    }
}"#;

/// The first album's listing: five tracks, four of them naming `De La Soul`.
const VOTED_ALBUM_ONE: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-1",
            "child": [
                {"id": "t-1", "parent": "al-1", "title": "One", "artist": "De La Soul", "track": 1, "suffix": "flac"},
                {"id": "t-2", "parent": "al-1", "title": "Two", "artist": "Other", "track": 2, "suffix": "flac"},
                {"id": "t-3", "parent": "al-1", "title": "Three", "artist": "De La Soul", "track": 3, "suffix": "flac"},
                {"id": "t-4", "parent": "al-1", "title": "Four", "artist": "De La Soul", "track": 4, "suffix": "flac"},
                {"id": "t-5", "parent": "al-1", "title": "Five", "artist": "De La Soul", "track": 5, "suffix": "flac"}
            ]
        }
    }
}"#;

/// The second album's listing: one track that names no artist, so the album
/// votes for nobody.
const UNNAMED_ALBUM: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-2",
            "child": [
                {"id": "t-6", "parent": "al-2", "title": "Six", "track": 1, "suffix": "flac"}
            ]
        }
    }
}"#;

/// The third album's listing: two tracks naming one artist.
const VOTED_ALBUM_THREE: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-3",
            "child": [
                {"id": "t-7", "parent": "al-3", "title": "Seven", "artist": "A Tribe Called Quest", "track": 1, "suffix": "flac"},
                {"id": "t-8", "parent": "al-3", "title": "Eight", "artist": "A Tribe Called Quest", "track": 2, "suffix": "flac"}
            ]
        }
    }
}"#;

/// The artist rows the flagged level of [`LEVEL_INDEXES`] votes: the album that
/// names `De La Soul` four times out of five, and the one that votes for
/// `A Tribe Called Quest`.
fn voted_artists() -> HashMap<String, String> {
    HashMap::from([
        ("al-1".to_string(), "De La Soul".to_string()),
        ("al-3".to_string(), "A Tribe Called Quest".to_string()),
    ])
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

/// The tags of one of the level's albums, naming no album artist: gonic sends
/// both tags empty for a folder whose tags name nobody, so the fill keeps the
/// track vote.
const BLANK_ALBUM_TAGS: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "album": {"id": "al-1", "artist": "", "displayArtist": ""}
    }
}"#;

/// Contract (spec `subsonic-music-library`, *Album artists come from the album's
/// tags before the track vote*, scenario *One mistagged track*): the warm-up at
/// Ready votes each album's artist over its first five tracks, because the tags
/// name no album artist, and an album whose tracks name no artist keeps its
/// fallback artist.
#[test]
fn the_ready_warm_up_votes_each_album_artist() {
    let http = MockHttp::new();
    // A folder request and its tag request carry the same one query pair, so the
    // tag needle is registered first: it answers every `getAlbum` request.
    http.respond_when("getAlbum.view", 200, BLANK_ALBUM_TAGS);
    http.respond_when("getIndexes", 200, LEVEL_INDEXES);
    http.respond_when("id=al-1", 200, VOTED_ALBUM_ONE);
    http.respond_when("id=al-2", 200, UNNAMED_ALBUM);
    http.respond_when("id=al-3", 200, VOTED_ALBUM_THREE);
    let mut app = subsonic_app(&http, &["album"]);

    app.spawn_subsonic_music_group_warmup();
    land_music_event(&mut app);

    assert_eq!(
        app.music_album_artists(&library()),
        voted_artists(),
        "the album-only level votes four tracks over one, and the album that names no artist has no row"
    );
    assert_eq!(
        app.music_album_track_count(&album_key("al-2")),
        Some(1),
        "the fill counts the tracks of an album that names no artist too"
    );
}

/// Contract (spec `subsonic-music-library`, *Album artists come from the album's
/// tags before the track vote*, scenario *A listing fails*): a failed album
/// listing leaves that album unresolved, so it keeps the artist its folder name
/// parses to, and the level's other albums still vote.
#[test]
fn a_failed_album_listing_leaves_the_album_on_its_folder_name() {
    let http = MockHttp::new();
    // The tag needle is registered first, as the folder request and its tag
    // request carry the same one query pair.
    http.respond_when("getAlbum.view", 200, BLANK_ALBUM_TAGS);
    http.respond_when("getIndexes", 200, LEVEL_INDEXES);
    http.respond_when("id=al-1", 200, VOTED_ALBUM_ONE);
    http.respond_when("id=al-2", 500, "");
    http.respond_when("id=al-3", 200, VOTED_ALBUM_THREE);
    let mut app = subsonic_app(&http, &["album"]);

    app.subsonic_fill_level(&library(), FOLDER_ID);
    land_music_event(&mut app);
    let artists = app.music_album_artists(&library());

    assert_eq!(
        artists,
        voted_artists(),
        "the failed album stays unresolved and its level's other albums still vote"
    );
    let unresolved = mbv_subsonic::music_album_from_entry(IndexChild {
        id: "al-2".into(),
        name: Some("Daft Punk (2001) Discovery".into()),
        cover_art: None,
        album_count: Some(1),
    });
    assert_eq!(
        derive_album_artist(&unresolved, artists.get("al-2").map(String::as_str)),
        "Daft Punk",
        "an unresolved album takes the artist its folder name parses to"
    );
}

/// A `getIndexes` answer of the one compilation level the album-tag tests list:
/// a folder whose name names no artist, so only its tags or its tracks say which
/// artist it belongs to.
const COMPILATION_INDEXES: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "indexes": {
            "index": [
                {
                    "name": "H",
                    "artist": [
                        {"id": "al-c1", "name": "Hits", "albumCount": 1}
                    ]
                }
            ]
        }
    }
}"#;

/// The compilation's folder: three tracks naming three different artists, so the
/// track vote would file the album under the first of them.
const COMPILATION_FOLDER: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-c1",
            "child": [
                {"id": "t-c1", "parent": "al-c1", "title": "One", "artist": "Alpha", "track": 1, "suffix": "flac"},
                {"id": "t-c2", "parent": "al-c1", "title": "Two", "artist": "Beta", "track": 2, "suffix": "flac"},
                {"id": "t-c3", "parent": "al-c1", "title": "Three", "artist": "Gamma", "track": 3, "suffix": "flac"}
            ]
        }
    }
}"#;

/// An album's tags: the `OpenSubsonic` credit names the album artist that neither
/// the folder name nor the tracks name. The mock answers it for every folder,
/// and mbv reads no field of it but the two artist tags.
const ALBUM_TAGS: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "album": {"id": "al-c1", "name": "Hits", "artist": "Various", "displayArtist": "Various Artists", "songCount": 3}
    }
}"#;

/// Contract (spec `subsonic-music-library`, *Album artists come from the album's
/// tags before the track vote*, scenario *A compilation*): an album whose tracks
/// name different artists belongs to the album artist its tags name, and not to
/// the artist of its first tracks.
#[test]
fn a_compilation_takes_the_album_artist_its_tags_name() {
    let http = MockHttp::new();
    http.respond_when("getAlbum.view", 200, ALBUM_TAGS);
    http.respond_when("getIndexes", 200, COMPILATION_INDEXES);
    http.respond_when("getMusicDirectory.view", 200, COMPILATION_FOLDER);
    let mut app = subsonic_app(&http, &["album"]);

    app.subsonic_fill_level(&library(), FOLDER_ID);
    land_music_event(&mut app);

    assert_eq!(
        app.music_album_artists(&library()),
        HashMap::from([("al-c1".to_string(), "Various Artists".to_string())]),
        "the album artist the tags name wins over the artist of the tracks"
    );
}

/// Contract (spec `subsonic-music-library`, *Album artists come from the album's
/// tags before the track vote*, scenario *A failed tag read*): a tag read that
/// fails falls back to the track vote, and the album keeps its track count so
/// the level resolves its albums either way.
#[test]
fn a_failed_tag_read_falls_back_to_the_track_vote() {
    let http = MockHttp::new();
    http.respond_when("getAlbum.view", 500, "");
    http.respond_when("getIndexes", 200, COMPILATION_INDEXES);
    http.respond_when("getMusicDirectory.view", 200, COMPILATION_FOLDER);
    let mut app = subsonic_app(&http, &["album"]);

    app.subsonic_fill_level(&library(), FOLDER_ID);
    land_music_event(&mut app);

    assert_eq!(
        app.music_album_artists(&library()),
        HashMap::from([("al-c1".to_string(), "Alpha".to_string())]),
        "a tag read that fails leaves the vote over the album's tracks"
    );
    assert_eq!(
        app.music_album_track_count(&album_key("al-c1")),
        Some(3),
        "the failed tag read loses no track count"
    );
}

/// A `getIndexes` answer of the one multi-disc album the disc-tag test lists.
const DISC_ALBUM_INDEXES: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "indexes": {
            "index": [
                {
                    "name": "H",
                    "artist": [
                        {"id": "al-m1", "name": "Hits", "albumCount": 1}
                    ]
                }
            ]
        }
    }
}"#;

/// The multi-disc album's folder: no track of its own, only its two disc
/// folders, so its tags sit on the discs.
const DISC_ALBUM_FOLDER: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-m1",
            "child": [
                {"id": "al-m1-d1", "parent": "al-m1", "isDir": true, "title": "Disc 1"},
                {"id": "al-m1-d2", "parent": "al-m1", "isDir": true, "title": "Disc 2"}
            ]
        }
    }
}"#;

/// The first disc's listing: one track, naming one of the album's two artists.
const DISC_ONE: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-m1-d1",
            "child": [
                {"id": "t-d1", "parent": "al-m1-d1", "title": "One", "artist": "Alpha", "track": 1, "suffix": "flac"}
            ]
        }
    }
}"#;

/// The second disc's listing: one track naming the other artist.
const DISC_TWO: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-m1-d2",
            "child": [
                {"id": "t-d2", "parent": "al-m1-d2", "title": "Two", "artist": "Beta", "track": 1, "suffix": "flac"}
            ]
        }
    }
}"#;

/// Contract (spec `subsonic-music-library`, *Album artists come from the album's
/// tags before the track vote*, scenario *A multi-disc album's tags*): an album
/// whose tracks sit only in disc folders reads the album artist from the first
/// disc folder that holds them, because gonic files the tags there.
#[test]
fn a_multi_disc_album_reads_the_album_artist_of_its_disc_folder() {
    let http = MockHttp::new();
    http.respond_when("getAlbum.view", 200, ALBUM_TAGS);
    http.respond_when("getIndexes", 200, DISC_ALBUM_INDEXES);
    http.respond_when("id=al-m1-d1", 200, DISC_ONE);
    http.respond_when("id=al-m1-d2", 200, DISC_TWO);
    http.respond_when("id=al-m1", 200, DISC_ALBUM_FOLDER);
    let mut app = subsonic_app(&http, &["album"]);

    app.subsonic_fill_level(&library(), FOLDER_ID);
    land_music_event(&mut app);

    assert_eq!(
        app.music_album_artists(&library()),
        HashMap::from([("al-m1".to_string(), "Various Artists".to_string())]),
        "the album artist comes from the disc folder's tags"
    );
    let requests = http.requests();
    let tags: Vec<&String> = requests
        .iter()
        .filter(|request| request.contains("getAlbum.view"))
        .collect();
    assert_eq!(tags.len(), 1, "one tag read per album: {requests:?}");
    assert!(
        tags[0].contains("id=al-m1-d1"),
        "the tag read names the first disc folder that holds a track: {requests:?}"
    );
}

/// Contract (design D7 of `add-subsonic-service`): a level fill the replaced
/// setup outlived drops, so no artist of the old server reaches the cache.
#[test]
fn a_replaced_setup_drops_a_late_level_result() {
    let http = MockHttp::new();
    let mut app = subsonic_app(&http, &["album"]);
    let generation = app.subsonic_runtime.generation();
    assert!(
        app.subsonic_runtime
            .cancel_setup(generation, ServiceState::Unavailable),
        "the setup attempt replaces the running generation"
    );

    app.handle_lib_event(
        LibEvent::Music(MusicEvent::AlbumArtistLevelFetched {
            level: MusicKey {
                service: ServiceKind::Subsonic,
                id: FOLDER_ID.into(),
            },
            generation,
            artists: vec![("al-1".into(), "De La Soul".into())],
            track_counts: vec![("al-1".into(), 24)],
        }),
        None,
    );

    assert!(
        app.album_artist_cache_is_empty_for_test(),
        "the late result of the replaced setup lands nothing"
    );
}

/// Contract (design D7 of `add-subsonic-service`): one level fill keeps at most
/// `MAX_LEVEL_ALBUM_LISTINGS` album listings in flight, and every album of the
/// level answers in the level's order. The fetch's own barrier holds each wave
/// open, so the peak is measured rather than waited for.
#[test]
fn a_level_fill_never_keeps_more_listings_in_flight_than_the_bound() {
    let cap = MAX_LEVEL_ALBUM_LISTINGS;
    let album_ids: Vec<String> = (0..2 * cap).map(|index| format!("al-{index}")).collect();
    let running = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let barrier = Barrier::new(cap);

    let answers = fetch_bounded(&album_ids, cap, |album_id| {
        peak.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        barrier.wait();
        running.fetch_sub(1, Ordering::SeqCst);
        album_id.clone()
    });

    assert_eq!(
        answers, album_ids,
        "every album answers, in the level's order"
    );
    assert_eq!(
        peak.load(Ordering::SeqCst),
        cap,
        "the fill keeps the bounded number of listings in flight and no more"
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
