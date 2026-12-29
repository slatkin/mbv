//! The queue card's artwork per item kind (change `add-subsonic-service`,
//! design D13): a Subsonic track's card is its album's cover, under the
//! Subsonic cover key. Regression: a Subsonic track played to a packaged
//! `mbvd` painted the Hero's album art but the queue panel's placeholder,
//! because the card's artwork projection had no Subsonic arm.

use mbv_client_core::{QueueCardArtwork, make_app_stub};
use mbv_images::{CachedImage, SUBSONIC_HERO_COVER_SIZE, SourceImage, subsonic_cover_cache_key};
use mbv_net::mock_http::MockHttp;
use mbv_queue::{QueueItem, SubsonicQueueItem};
use mbv_subsonic::{SubsonicAuth, SubsonicClient};

/// The one Music folder and cover id the queued track names.
const LIBRARY_ID: &str = "folder-1";
const COVER_ID: &str = "cover-1";

/// One queued Subsonic track of an album whose folder names [`COVER_ID`].
fn subsonic_item() -> QueueItem {
    QueueItem::Subsonic(Box::new(SubsonicQueueItem {
        library_id: LIBRARY_ID.to_owned(),
        group_id: String::new(),
        album_id: "album-1".to_owned(),
        track_id: "track-1".to_owned(),
        title: "Conformance Track".to_owned(),
        artist: "Conformance Artist".to_owned(),
        album: "Conformance Album".to_owned(),
        duration_secs: 185,
        cover_id: Some(COVER_ID.to_owned()),
        suffix: Some("flac".to_owned()),
    }))
}

/// A fetched image entry as the card reads it: the server's bytes, no decode.
fn cached_cover() -> CachedImage {
    CachedImage {
        img: None,
        source: Some(SourceImage {
            bytes: Vec::new().into(),
            mime: "image/png",
            dimensions: (1, 1),
        }),
        cover_box: None,
        applied_logo_key: None,
    }
}

/// A Subsonic track's card paints the album's cover, read from the Service's
/// own cover key at the Hero size, the one the library Hero fetches.
#[test]
fn a_subsonic_tracks_card_paints_its_album_cover() {
    let mut app = make_app_stub();
    app.enable_card_images_for_test();
    let http = MockHttp::new();
    let client = SubsonicClient::new(
        "http://127.0.0.1:1",
        "reader",
        &SubsonicAuth::Password("sesame".to_owned()),
    )
    .expect("the client builds")
    .with_test_agent(http.agent());
    app.install_subsonic_music_for_test(Vec::new(), client);
    app.seed_local_queue_items_with_active_for_test(vec![subsonic_item()], 0, 0);
    let key = subsonic_cover_cache_key(LIBRARY_ID, COVER_ID, SUBSONIC_HERO_COVER_SIZE);
    app.insert_cached_image_for_test(&key, cached_cover());

    let artwork = app.queue_card_artwork();

    match artwork {
        QueueCardArtwork::Image {
            key: painted_key, ..
        } => assert_eq!(painted_key, key),
        other => panic!("the card paints the album cover, not {other:?}"),
    }
}
