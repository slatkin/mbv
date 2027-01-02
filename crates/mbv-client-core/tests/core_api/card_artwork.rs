//! The queue card's artwork per item kind (change `add-subsonic-service`,
//! design D13): a Subsonic track's card is its album's cover, under the
//! Subsonic cover key. Regression: a Subsonic track played to a packaged
//! `mbvd` painted the Hero's album art but the queue panel's placeholder,
//! because the card's artwork projection had no Subsonic arm.

use std::path::PathBuf;

use mbv_client_core::{QueueCardArtwork, filesystem_this_machine, make_app_stub};
use mbv_filesystem::Cover;
use mbv_images::{
    CachedImage, FILESYSTEM_HERO_COVER_SIZE, SUBSONIC_HERO_COVER_SIZE, SourceImage,
    filesystem_cover_cache_key, subsonic_cover_cache_key,
};
use mbv_net::mock_http::MockHttp;
use mbv_queue::{FilesystemQueueItem, FilesystemShare, QueueItem, SubsonicQueueItem};
use mbv_subsonic::{SubsonicAuth, SubsonicClient};
use rstest::rstest;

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

/// One queued Filesystem track with explicit origin, library-relative path, and
/// optional share (shared form when streamed to a remote Player owner such as
/// `mbvd`).
fn filesystem_item(origin: &str, path: &str, share: Option<FilesystemShare>) -> QueueItem {
    QueueItem::Filesystem(Box::new(FilesystemQueueItem {
        origin: origin.to_owned(),
        library: "/music".to_owned(),
        path: path.to_owned(),
        title: "Track One".to_owned(),
        artist: "Artist".to_owned(),
        album: "Album".to_owned(),
        duration_secs: Some(210),
        extension: "flac".to_owned(),
        share,
    }))
}

/// Regression: a Filesystem track originating on this machine (including its
/// shared form streamed to `mbvd`, and a track queued from plain-folder
/// browsing) paints its cached cover at the Hero size on the Queue stage.
#[rstest]
#[case::album_folder(
    "Artist/Album/01.flac",
    "/music/Artist/Album",
    "/music/Artist/Album/cover.jpg",
    None
)]
#[case::shared_to_mbvd(
    "Artist/Album/01.flac",
    "/music/Artist/Album",
    "/music/Artist/Album/cover.jpg",
    Some(FilesystemShare {
        url: "http://192.168.1.10:4242/fs/token".to_owned(),
    })
)]
#[case::plain_folder_parent("01.flac", "/music", "/music/cover.jpg", None)]
fn a_filesystem_tracks_card_paints_its_cached_cover(
    #[case] track_path: &str,
    #[case] cover_folder: &str,
    #[case] cover_file: &str,
    #[case] share: Option<FilesystemShare>,
) {
    let mut app = make_app_stub();
    app.enable_card_images_for_test();
    app.seed_filesystem_cover_for_test(cover_folder, Some(Cover::File(PathBuf::from(cover_file))));
    app.seed_local_queue_items_with_active_for_test(
        vec![filesystem_item(
            filesystem_this_machine(),
            track_path,
            share,
        )],
        0,
        0,
    );
    let key = filesystem_cover_cache_key(cover_file, FILESYSTEM_HERO_COVER_SIZE);
    app.insert_cached_image_for_test(&key, cached_cover());

    let artwork = app.queue_card_artwork();

    match artwork {
        QueueCardArtwork::Image {
            key: painted_key, ..
        } => assert_eq!(painted_key, key),
        other => panic!("the card paints the filesystem cover, not {other:?}"),
    }
}

/// A Filesystem track whose origin is another machine paints the placeholder,
/// never reading a cover from this machine's disk (`filesystem-playback` spec).
#[test]
fn a_foreign_filesystem_tracks_card_paints_the_placeholder() {
    let mut app = make_app_stub();
    app.enable_card_images_for_test();
    app.seed_filesystem_cover_for_test(
        "/music/Artist/Album",
        Some(Cover::File(PathBuf::from("/music/Artist/Album/cover.jpg"))),
    );
    app.seed_local_queue_items_with_active_for_test(
        vec![filesystem_item(
            "other-machine",
            "Artist/Album/01.flac",
            Some(FilesystemShare {
                url: "http://192.168.1.20:4242/fs/token".to_owned(),
            }),
        )],
        0,
        0,
    );
    let key =
        filesystem_cover_cache_key("/music/Artist/Album/cover.jpg", FILESYSTEM_HERO_COVER_SIZE);
    app.insert_cached_image_for_test(&key, cached_cover());

    assert_eq!(app.queue_card_artwork(), QueueCardArtwork::Placeholder);
}
