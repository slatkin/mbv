//! Tests of the row art resolver (gui-delineated-rows design D4, D5, D6): the
//! Hero artwork policy decides whether a row has a source at all, the cache
//! read answers the three sourced states, and the fit comes from the cached
//! image's own pixels. Every boundary is the in-memory cache, so no request
//! leaves the process.

use mbv_emby_model::test_support::make_item;
use mbv_images::CachedImage;
use mbv_queue::{AudiobookshelfEpisodeCatalog, EpisodeResume};
use rstest::rstest;

use super::*;
use mbv_client_core::make_app_stub;

/// A feed entry of `kind`: the Feeds destination's row input.
fn feed_entry(kind: FeedKind) -> FeedEntry {
    FeedEntry {
        guid: "f1".to_owned(),
        title: "A Feed Entry".to_owned(),
        enclosure_url: Some("https://example.invalid/e.mp3".to_owned()),
        link: None,
        mime_type: None,
        duration_ticks: None,
        pub_date_secs: None,
        feed_kind: Some(kind),
        feed_id: Some("https://example.invalid/feed.xml".to_owned()),
        position_ticks: 0,
        played: false,
        image_url: None,
    }
}

/// One podcast episode over the show `show_id`, with a cover declared.
fn episode(show_id: &str) -> AudiobookshelfQueueItem {
    AudiobookshelfQueueItem::from_catalog(
        AudiobookshelfEpisodeCatalog {
            library_item_id: show_id.to_owned(),
            episode_id: "ep-1".to_owned(),
            title: "An Episode".to_owned(),
            show_title: Some("A Show".to_owned()),
            author: None,
            description: None,
            duration_ticks: None,
            pub_date_secs: None,
            cover_path: Some("cover.jpg".to_owned()),
        },
        EpisodeResume::NOT_STARTED,
    )
}

/// An `App` whose Audiobookshelf setup names `server`, with the image cache
/// holding no entry for the row keys the tests read.
fn app_with_audiobookshelf(server: &str) -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_audiobookshelf_server_url_for_test(server);
    app
}

/// A feed row declares no art source (design D5), so the cache read answers the
/// no-source state and the core queues no request for it.
#[test]
fn a_feed_row_has_no_source_and_makes_no_request() {
    let app = make_app_stub();

    let source = feed_row_source(&feed_entry(FeedKind::Audio));

    assert_eq!(source, None, "the feed artwork policy declares no source");
    assert_eq!(
        row_art(&app, None, source.as_ref()),
        GuiRowArt::NoSource,
        "a row with no source paints the no-source state"
    );
    assert_eq!(
        app.card_image_fetch_count_for_test(),
        0,
        "no row fetch is reserved for a row with no source"
    );
}

/// A feed entry that declares a thumbnail or channel cover URL resolves to a
/// `Feed` row source, builds a `Feed` fetch request under `feed_art_cache_key`,
/// and paints its cached image.
#[test]
fn a_feed_row_with_image_url_resolves_its_cached_art() {
    let url = "https://example.invalid/cover.jpg";
    let mut entry = feed_entry(FeedKind::Audio);
    entry.image_url = Some(url.to_owned());
    let mut app = make_app_stub();

    let source = feed_row_source(&entry);
    assert_eq!(
        source,
        Some(GuiRowSource::Feed {
            image_url: url.to_owned(),
        })
    );
    let key = mbv_images::feed_art_cache_key(url);
    let req = row_fetch_req(&app, None, source.as_ref().expect("source present"))
        .expect("a feed row with image_url builds a fetch request");
    assert_eq!(req.cache_key, key);
    assert_eq!(row_art(&app, None, source.as_ref()), GuiRowArt::Loading);

    app.seed_card_image_for_test(
        key.clone(),
        image::DynamicImage::ImageRgba8(image::RgbaImage::new(100, 100)),
    );
    assert_eq!(
        row_art(&app, None, source.as_ref()),
        GuiRowArt::Image { key, square: true }
    );
}

/// A cached square cover paints whole (design D2, D4): the fit comes from the
/// cached image's own pixels, not from the arm the policy declared.
#[test]
fn a_cached_square_cover_paints_whole() {
    let server = "http://127.0.0.1:1";
    let mut app = app_with_audiobookshelf(server);
    let source = episode_row_source(&episode("show-1"), 7).expect("a podcast cover source");
    let key = mbv_images::abs_row_cache_key(server, "show-1", 7, mbv_images::RowSize::Compact);
    app.seed_card_image_for_test(
        key.clone(),
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            72,
            72,
            image::Rgba([20, 40, 60, 255]),
        )),
    );

    assert_eq!(
        row_art(&app, None, Some(&source)),
        GuiRowArt::Image { key, square: true },
        "a square cover's pixels show the whole image"
    );
}

/// A fetch that answered with no image is final (design D4, invariant 27): the
/// row paints the missing state, not a loading state.
#[test]
fn an_empty_fetch_paints_missing() {
    let server = "http://127.0.0.1:1";
    let mut app = app_with_audiobookshelf(server);
    let source = episode_row_source(&episode("show-1"), 7).expect("a podcast cover source");
    let key = mbv_images::abs_row_cache_key(server, "show-1", 7, mbv_images::RowSize::Compact);
    app.insert_cached_image_for_test(&key, CachedImage::empty());

    assert_eq!(
        row_art(&app, None, Some(&source)),
        GuiRowArt::Missing,
        "an entry with no art is the missing state"
    );
}

/// An Emby row with no declared image and no id has no source: the policy's
/// empty item answers the no-source state.
#[test]
fn an_emby_row_without_declared_images_has_no_source() {
    let app = make_app_stub();
    let mut item = make_item("A Movie", "Movie");
    item.id = "m-1".to_owned();

    assert_eq!(emby_row_source(&item), None);
    assert_eq!(row_art(&app, None, None), GuiRowArt::NoSource);
}

/// Contract (change `add-filesystem-service`, design D4): a track of a disc
/// sub-folder reads its album folder's cover — the folder that holds the disc,
/// which is the key the covers are cached under — so a multi-disc album's rows
/// paint the album's art and not the disc's.
#[test]
fn a_disc_folder_track_reads_its_album_folders_cover() {
    let app = make_app_stub();
    let origin = app.filesystem_origin().to_owned();
    let mut item = filesystem_item(&origin);
    item.path = "De La Soul/3 Feet High/Disc 2/01 Eye Know.flac".to_owned();

    assert_eq!(
        queue_item_row_source(&app, &QueueItem::Filesystem(Box::new(item))),
        Some(GuiRowSource::Filesystem {
            album: "/music/De La Soul/3 Feet High".to_owned(),
        }),
        "a disc folder's track names the album folder's cover"
    );
}

/// A row that is not cached yet is loading, whatever the fetch's state: the
/// projection reads the cache alone and never waits on a fetch.
#[test]
fn an_uncached_row_paints_loading() {
    let server = "http://127.0.0.1:1";
    let app = app_with_audiobookshelf(server);
    let source = episode_row_source(&episode("show-1"), 7).expect("a podcast cover source");

    assert_eq!(row_art(&app, None, Some(&source)), GuiRowArt::Loading);
}

/// A Filesystem queue item of the machine `origin` holds, in the album folder
/// `/music/De La Soul/3 Feet High`.
fn filesystem_item(origin: &str) -> FilesystemQueueItem {
    FilesystemQueueItem {
        origin: origin.to_owned(),
        library: "/music".to_owned(),
        path: "De La Soul/3 Feet High/01 Eye Know.flac".to_owned(),
        title: "Eye Know".to_owned(),
        artist: "De La Soul".to_owned(),
        album: "3 Feet High and Rising".to_owned(),
        duration_secs: Some(240),
        extension: "flac".to_owned(),
        share: None,
    }
}

/// Contract (change `add-filesystem-service`, design D4): a Filesystem track's
/// row art is its album's cover on the machine that holds the file, and an item
/// of another origin asks for no image at all.
#[rstest]
#[case::this_machine(
    true,
    Some(GuiRowSource::Filesystem {
        album: "/music/De La Soul/3 Feet High".to_owned(),
    })
)]
#[case::another_machine(false, None)]
fn a_filesystem_row_reads_its_cover_only_on_its_own_machine(
    #[case] this_machine: bool,
    #[case] expected: Option<GuiRowSource>,
) {
    let app = make_app_stub();
    let origin = if this_machine {
        app.filesystem_origin().to_owned()
    } else {
        "another-machine".to_owned()
    };
    let item = QueueItem::Filesystem(Box::new(filesystem_item(&origin)));

    assert_eq!(
        queue_item_row_source(&app, &item),
        expected,
        "only a track this machine holds names its album's cover"
    );
}
