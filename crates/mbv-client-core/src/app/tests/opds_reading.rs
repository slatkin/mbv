//! The Books destination's reading state (change `add-opds-ebook-reader`, task
//! 5.2, design D4 and D8): the authenticated cover fetch into the image cache,
//! the book downloads through the local book cache, and the `KOSync`
//! reconciliation an open settles. Every request goes over `MockHttp`, so no
//! test reaches a server, and every download and reconcile runs on the test's
//! own thread against its own temporary cache and state directories.

use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::opds::download::opds_book_key;
use crate::app::infra::image_fetch::fetch::transport::{FetchedBytes, fetch_image_bytes};
use mbv_core::service_runtime::ServiceState;
use mbv_images::{ImageFetchReq, ImageRendition, ImageSource};
use mbv_net::mock_http::MockHttp;
use mbv_opds::{
    BookFormat, KosyncStatus, LocalProgress, OpdsAcquisitionLink, OpdsBook, OpdsClient, OpdsFeed,
    ReconcileResult,
};

/// A URL that never leaves the process: the mock transport ignores it, but it
/// must remain an IP literal so the default resolver never attempts DNS.
const TEST_URL: &str = "http://127.0.0.1:1";

/// The absolute cover URL a feed resolves for its entries.
const COVER_HREF: &str = "http://127.0.0.1:1/covers/dune.jpg";

/// The EPUB acquisition URL of the book every test displays.
const EPUB_HREF: &str = "http://127.0.0.1:1/books/dune.epub";

/// The PDF acquisition URL of the same book.
const PDF_HREF: &str = "http://127.0.0.1:1/books/dune.pdf";

/// The id the book every test displays carries.
const BOOK_ID: &str = "urn:dune";

/// How long a test waits for a worker's request to arrive. The wait is for the
/// outcome, not a delay: it returns as soon as the mock records the request.
const WORKER_WAIT: Duration = Duration::from_secs(10);

/// An app whose OPDS Service is Ready over a mock catalog, with both reading
/// stores open under the test's own temporary directories.
fn app_with_mock_catalog(kosync: KosyncStatus) -> (App, MockHttp) {
    let mut app = make_app_stub();
    let http = MockHttp::new();
    let client = OpdsClient::new(TEST_URL, "ada", "secret").with_test_agent(http.agent());
    app.opds_runtime.gate.state = ServiceState::Ready;
    app.opds_runtime.gate.committed = Some(client);
    app.opds_runtime.kosync = kosync;
    app.opds_library.ensure_books();
    app.opds_library.ensure_progress();
    (app, http)
}

/// One download link of a book, declaring `mime`.
fn acquisition(href: &str, mime: &str) -> OpdsAcquisitionLink {
    OpdsAcquisitionLink {
        href: href.to_owned(),
        mime_type: mime.to_owned(),
        length_bytes: None,
    }
}

/// A feed displaying one book offering `acquisitions`.
fn feed_with_book(acquisitions: Vec<OpdsAcquisitionLink>) -> OpdsFeed {
    OpdsFeed {
        nav_entries: Vec::new(),
        books: vec![OpdsBook {
            id: BOOK_ID.to_owned(),
            title: "Dune".to_owned(),
            authors: vec!["Frank Herbert".to_owned()],
            summary: None,
            published: None,
            categories: Vec::new(),
            cover_href: Some(COVER_HREF.to_owned()),
            acquisitions,
        }],
        next_href: None,
        search_href: None,
    }
}

/// A feed displaying the book in EPUB only.
fn epub_feed() -> OpdsFeed {
    feed_with_book(vec![acquisition(EPUB_HREF, "application/epub+zip")])
}

/// Cache `BOOK_ID`'s EPUB file `book_bytes` and return the file's `KOReader`
/// partial MD5: the identity its progress record is keyed by.
fn cache_epub(app: &mut App, book_bytes: &[u8]) -> String {
    let cache = app
        .opds_library
        .books
        .as_ref()
        .expect("the test opened the book cache");
    let path = cache
        .put(
            &opds_book_key(BOOK_ID, BookFormat::Epub),
            BookFormat::Epub,
            book_bytes,
        )
        .expect("the book bytes land in the cache");
    mbv_opds::koreader_partial_md5(&path).expect("a written file has a partial MD5")
}

/// One position this device recorded `updated_at_unix` at, `percentage`
/// through the book, in the middle of chapter 3.
fn local_position(document: &str, percentage: f64, updated_at_unix: i64) -> LocalProgress {
    LocalProgress {
        partial_md5: document.to_owned(),
        percentage,
        epub_spine_idx: Some(3),
        epub_scroll_fraction: Some(0.5),
        page_index: None,
        updated_at_unix,
    }
}

/// The JSON `KOSync` answers for one record: a `KOReader` device's own, older
/// or newer than the local record the test wrote.
fn remote_record(document: &str, percentage: f64, timestamp: i64) -> String {
    format!(
        "{{\"document\":\"{document}\",\"progress\":\"koreader:xpointer\",\
         \"percentage\":{percentage},\"device\":\"koreader\",\
         \"device_id\":\"koreader-1\",\"timestamp\":{timestamp}}}"
    )
}

/// Store `position` as this device's record for the book.
fn record_position(app: &App, position: &LocalProgress) {
    app.opds_library
        .progress
        .as_ref()
        .expect("the test opened the progress store")
        .put(BOOK_ID, BookFormat::Epub, position)
        .expect("the position is stored");
}

/// The position the book's record holds now.
fn stored_position(app: &App) -> Option<LocalProgress> {
    app.opds_library
        .progress
        .as_ref()
        .and_then(|store| store.get(BOOK_ID, BookFormat::Epub))
}

/// Contract (design D4 *Covers*): an `Opds` source fetches the feed's
/// `cover_href` through the catalog client's own credentials and lands the
/// bytes in the image cache, so the cover is fetched once and no shell type is
/// involved.
#[test]
fn an_opds_cover_fetches_authenticated_and_caches_the_bytes() {
    let _dir = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("GET /covers/dune.jpg ", 200, "cover-bytes");
    let client = OpdsClient::new(TEST_URL, "ada", "secret").with_test_agent(http.agent());
    let req = ImageFetchReq {
        cache_key: mbv_images::opds_cover_cache_key(COVER_HREF),
        item_id: COVER_HREF.to_owned(),
        series_id: String::new(),
        types: Vec::new(),
        source: ImageSource::Opds {
            server_url: TEST_URL.to_owned(),
            username: "ada".to_owned(),
            password: "secret".to_owned(),
        },
        rendition: ImageRendition::Hero,
    };
    let cache_key = req.cache_key.clone();

    let fetched = fetch_image_bytes(req, "", "", None, Some(client));

    assert_eq!(fetched, FetchedBytes::Bytes(b"cover-bytes".to_vec()));
    let request = &http.requests()[0];
    assert!(
        request.starts_with("GET /covers/dune.jpg "),
        "the cover URL the feed resolved is the request: {request}"
    );
    assert!(
        request
            .to_ascii_lowercase()
            .contains("authorization: basic "),
        "the cover fetch carries the catalog's credentials: {request}"
    );
    assert_eq!(
        mbv_config::read_image_disk_cache(&cache_key),
        Some(b"cover-bytes".to_vec()),
        "the fetched bytes are cached under the cover URL's key"
    );
}

/// Contract (design D4): the request the core builds for a book's cover names
/// the cover URL alone, and neither its cache key nor its `Debug` rendering
/// carries the credential it travels with.
#[test]
fn an_opds_cover_request_keys_the_url_and_hides_the_credential() {
    let mut app = make_app_stub();
    app.config.lock().unwrap().opds_setup = Some(mbv_config::OpdsSetup::new(TEST_URL, "ada"));
    mbv_config::save_opds_secret(&mbv_config::OpdsSecret {
        password: "secret".to_owned(),
    })
    .expect("the test's secret file is writable");
    let client = OpdsClient::new(TEST_URL, "ada", "secret");
    app.opds_runtime.gate.committed = Some(client);

    let req = app
        .opds_cover_request(COVER_HREF)
        .expect("a connected Service builds the request");

    assert!(matches!(req.source, ImageSource::Opds { .. }));
    assert_eq!(req.item_id, COVER_HREF);
    assert_eq!(req.cache_key, mbv_images::opds_cover_cache_key(COVER_HREF));
    assert!(
        !req.cache_key.contains("secret"),
        "no credential reaches the cache key: {}",
        req.cache_key
    );
    let rendered = format!("{:?}", req.source);
    assert!(!rendered.contains("secret"), "{rendered}");
    assert!(rendered.contains("<redacted>"), "{rendered}");
}

/// Contract (design D4): a book the cache does not hold is downloaded from the
/// acquisition link the feed advertised and published into the cache.
#[test]
fn a_book_the_cache_lacks_is_downloaded_into_it() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.opds_browse.current_feed = Some(epub_feed());
    http.respond_when("GET /books/dune.epub ", 200, "epub-bytes");

    let path = app
        .download_opds_book(BOOK_ID, BookFormat::Epub)
        .expect("the acquisition link answers");

    assert_eq!(
        std::fs::read(&path).expect("the book file is readable"),
        b"epub-bytes"
    );
    let root = app
        .opds_library
        .books
        .as_ref()
        .expect("the test opened the book cache")
        .root();
    assert!(path.starts_with(root), "the book landed in the cache");
    assert_eq!(http.request_count(), 1);
    assert!(
        app.opds_library.books.as_ref().is_some_and(
            |cache| cache.contains(&opds_book_key(BOOK_ID, BookFormat::Epub), BookFormat::Epub)
        ),
        "the cache holds the book under its own key"
    );
}

/// Contract (design D4, `download-cache reuse`): a book the cache already holds
/// is returned as it is, without a request to the catalog.
#[test]
fn a_book_the_cache_holds_is_reused_without_a_request() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.opds_browse.current_feed = Some(epub_feed());
    let cached = app
        .opds_library
        .books
        .as_ref()
        .expect("the test opened the book cache")
        .put(
            &opds_book_key(BOOK_ID, BookFormat::Epub),
            BookFormat::Epub,
            b"cached-bytes",
        )
        .expect("the cached book lands");

    let path = app
        .download_opds_book(BOOK_ID, BookFormat::Epub)
        .expect("a cached book is the answer");

    assert_eq!(path, cached);
    assert_eq!(
        std::fs::read(&path).expect("the book file is readable"),
        b"cached-bytes"
    );
    assert_eq!(
        http.request_count(),
        0,
        "a cache hit asks the server nothing"
    );
}

/// Contract (design D4, `download-cache reuse`): the cache is the answer before
/// the network is, so a book already on disk opens while the Service holds no
/// committed client at all.
#[test]
fn a_cached_book_is_returned_without_a_committed_client() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.opds_browse.current_feed = Some(epub_feed());
    let cached = app
        .opds_library
        .books
        .as_ref()
        .expect("the test opened the book cache")
        .put(
            &opds_book_key(BOOK_ID, BookFormat::Epub),
            BookFormat::Epub,
            b"cached-bytes",
        )
        .expect("the cached book lands");
    app.opds_runtime.gate.committed = None;

    let path = app
        .download_opds_book(BOOK_ID, BookFormat::Epub)
        .expect("a cached book needs no client");

    assert_eq!(path, cached);
    assert_eq!(
        std::fs::read(&path).expect("the book file is readable"),
        b"cached-bytes"
    );
    assert_eq!(
        http.request_count(),
        0,
        "a cache hit asks the server nothing"
    );
}

/// Contract (design D4, `download-cache reuse`): the cache is the answer before
/// the feed is, so a book already on disk opens while the feed on display
/// carries no acquisition in the requested format.
#[test]
fn a_cached_book_is_returned_when_the_feed_no_longer_offers_it() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    // The feed still displays the book, but advertises its PDF alone.
    app.opds_browse.current_feed = Some(feed_with_book(vec![acquisition(
        PDF_HREF,
        "application/pdf",
    )]));
    let cached = app
        .opds_library
        .books
        .as_ref()
        .expect("the test opened the book cache")
        .put(
            &opds_book_key(BOOK_ID, BookFormat::Epub),
            BookFormat::Epub,
            b"cached-bytes",
        )
        .expect("the cached book lands");

    let path = app
        .download_opds_book(BOOK_ID, BookFormat::Epub)
        .expect("a cached book needs no acquisition link");

    assert_eq!(path, cached);
    assert_eq!(
        std::fs::read(&path).expect("the book file is readable"),
        b"cached-bytes"
    );
    assert_eq!(
        http.request_count(),
        0,
        "a cache hit asks the server nothing"
    );
}

/// Contract (design D4 *Book Hero & Format Selection*): the requested format
/// picks its own acquisition link, so one book's EPUB and PDF are two files.
#[test]
fn the_requested_format_selects_its_own_acquisition_link() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.opds_browse.current_feed = Some(feed_with_book(vec![
        acquisition(EPUB_HREF, "application/epub+zip"),
        acquisition(PDF_HREF, "application/pdf"),
    ]));
    http.respond_when("GET /books/dune.pdf ", 200, "pdf-bytes");

    let path = app
        .download_opds_book(BOOK_ID, BookFormat::Pdf)
        .expect("the PDF acquisition link answers");

    assert_eq!(
        std::fs::read(&path).expect("the book file is readable"),
        b"pdf-bytes"
    );
    assert_eq!(
        path.extension().and_then(std::ffi::OsStr::to_str),
        Some("pdf")
    );
    assert!(
        http.requests()[0].starts_with("GET /books/dune.pdf "),
        "the PDF link is the one fetched: {}",
        http.requests()[0]
    );
    assert!(
        !app.opds_library.books.as_ref().is_some_and(
            |cache| cache.contains(&opds_book_key(BOOK_ID, BookFormat::Epub), BookFormat::Epub)
        ),
        "the EPUB the test did not ask for was not downloaded"
    );
}

/// Contract (design D8, `KOSync timestamp-reconciliation`): a server record
/// written after the local one is the position the book opens at, and it is
/// saved locally so the next open finds both sides agreeing.
#[test]
fn a_newer_remote_position_wins_and_is_saved_locally() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    record_position(&app, &local_position(&document, 0.25, 1_000));
    http.respond(200, &remote_record(&document, 0.75, 2_000));

    let result = app.reconcile_opds_reading_position(BOOK_ID, BookFormat::Epub);

    let ReconcileResult::UseRemote(position) = result else {
        panic!("the newer server record must win, got {result:?}");
    };
    assert_eq!(position.percentage, 0.75);
    assert_eq!(stored_position(&app), Some(position));
    assert_eq!(http.request_count(), 1);
    assert!(
        http.requests()[0].contains(&document),
        "the cached file's partial MD5 keys the request: {}",
        http.requests()[0]
    );
}

/// Contract (design D8): a local record the server has not seen is the position
/// the book opens at, and it is queued for upload behind the idle window —
/// pushed only once the window passes, with the position token the reader's
/// place names.
#[test]
fn a_newer_local_position_wins_and_is_uploaded_after_the_idle_window() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    let position = local_position(&document, 0.5, 3_000);
    record_position(&app, &position);
    http.respond(200, &remote_record(&document, 0.2, 2_000));

    let result = app.reconcile_opds_reading_position(BOOK_ID, BookFormat::Epub);

    let ReconcileResult::PushLocal(kept) = result else {
        panic!("the newer local record must win, got {result:?}");
    };
    assert_eq!(kept.percentage, 0.5);
    assert_eq!(stored_position(&app), Some(position));
    // The position waits out the idle window the next tick checks.
    app.flush_due_opds_kosync_uploads(Instant::now());
    assert_eq!(
        http.request_count(),
        1,
        "the upload has not been pushed yet"
    );
    app.flush_opds_kosync_uploads();
    assert!(
        http.wait_for_requests(2, WORKER_WAIT),
        "the flush pushes the queued position"
    );
    let upload = &http.requests()[1];
    assert!(
        upload.starts_with("PUT /kosync/syncs/progress "),
        "{upload}"
    );
    assert!(upload.contains("mbv:epub:3:5000"), "{upload}");
    assert!(upload.contains("\"device\":\"mbv\""), "{upload}");
    assert!(upload.contains("\"document\":\""), "{upload}");
    assert!(upload.contains(&document), "{upload}");
}

/// Contract (design D8): a book the server holds no record of keeps this
/// device's position, which is pushed as the reading's only record.
#[test]
fn a_local_position_the_server_lacks_is_pushed() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    record_position(&app, &local_position(&document, 0.6, 4_000));
    http.respond(404, "");

    let result = app.reconcile_opds_reading_position(BOOK_ID, BookFormat::Epub);

    assert!(
        matches!(result, ReconcileResult::PushLocal(_)),
        "a book the server holds nothing for keeps the local position, got {result:?}"
    );
    app.flush_opds_kosync_uploads();
    assert!(http.wait_for_requests(2, WORKER_WAIT));
    assert_eq!(
        stored_position(&app)
            .expect("the local record stands")
            .percentage,
        0.6
    );
}

/// Contract (design D8): a book this device has no record of opens where the
/// server says, and that position is saved locally.
#[test]
fn a_remote_position_the_device_lacks_is_used() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    http.respond(200, &remote_record(&document, 0.4, 5_000));

    let result = app.reconcile_opds_reading_position(BOOK_ID, BookFormat::Epub);

    let ReconcileResult::UseRemote(position) = result else {
        panic!("the server's only record is the position, got {result:?}");
    };
    assert_eq!(position.percentage, 0.4);
    assert_eq!(position.updated_at_unix, 5_000);
    assert_eq!(stored_position(&app), Some(position));
}
