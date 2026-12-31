//! The level fill's album artist (change `add-subsonic-service`, design D7;
//! spec `subsonic-music-library` *Album artists come from the album's tags
//! before the track vote*): the artist an album's tags name, the five-track vote
//! it falls back to, and the fill's own lifecycle rules.
//!
//! Every fetch runs over `mbv_net`'s mock transport, so the requests are the
//! client's own and no server is started.

use super::{FOLDER_ID, album_key, land_music_event, library, subsonic_app};
use crate::app::music::fetch::{MAX_LEVEL_ALBUM_LISTINGS, fetch_bounded};
use crate::app::{LibEvent, MusicEvent};
use mbv_core::service_runtime::ServiceState;
use mbv_music_model::MusicKey;
use mbv_net::mock_http::MockHttp;
use mbv_queue::ServiceKind;
use mbv_subsonic::IndexChild;
use mbv_ui_model::music_grouping::derive_album_artist;
use std::collections::HashMap;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};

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
            covers: Vec::new(),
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
