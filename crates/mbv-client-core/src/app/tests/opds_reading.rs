//! The Books destination's reading state (change `add-opds-ebook-reader`, task
//! 5.2, design D4): the authenticated cover fetch into the image cache and the
//! book downloads through the local book cache, with the position an open
//! settles in the `progress` submodule. Every request goes over `MockHttp`, so
//! no test reaches a server, and every download runs on the test's own thread
//! against its own temporary cache and state directories.

use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::opds::download::opds_book_key;
use crate::app::infra::image_fetch::fetch::transport::{FetchedBytes, fetch_image_bytes};
use crate::app::tests::opds_requests::{
    answer_opds_requests, answer_opds_requests_late, held_opds_requests, hold_opds_requests,
};
use mbv_core::service_runtime::ServiceState;
use mbv_images::{ImageFetchReq, ImageRendition, ImageSource};
use mbv_net::mock_http::MockHttp;
use mbv_opds::{
    BookFormat, KosyncStatus, LocalProgress, OpdsAcquisitionLink, OpdsBook, OpdsClient, OpdsError,
    OpdsFeed,
};

mod progress;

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

/// The acquisition URL of the second book a takeover test displays.
const SECOND_EPUB_HREF: &str = "http://127.0.0.1:1/books/emma.epub";

/// The id the second book carries.
const SECOND_BOOK_ID: &str = "urn:emma";

/// How long a test waits for a worker's request to arrive. The wait is for the
/// outcome, not a delay: it returns as soon as the mock records the request.
const WORKER_WAIT: Duration = Duration::from_secs(10);

/// An app whose OPDS Service is Ready over a mock catalog, with the reading
/// position store open under the test's own temporary directories. The book
/// cache is not opened here: the worker that first needs it opens it (change
/// `add-opds-ebook-reader`, review fix for PR #1166, finding 7).
fn app_with_mock_catalog(kosync: KosyncStatus) -> (App, MockHttp) {
    let mut app = make_app_stub();
    let http = MockHttp::new();
    let client = OpdsClient::new(TEST_URL, "ada", "secret").with_test_agent(http.agent());
    app.opds_runtime.gate.state = ServiceState::Ready;
    app.opds_runtime.gate.committed = Some(client);
    app.opds_runtime.kosync = kosync;
    // The destination a Read is pressed on: the reader opens only there (change
    // `add-opds-ebook-reader`, review fix for PR #1166, finding 2).
    app.seed_active_tab_for_test(TabSelection::OpdsBooks);
    // The worker seam answers here, at once, so a Read runs the production
    // path and asserts after one drain (change `add-opds-ebook-reader`, review
    // fix for PR #1166, finding 5).
    app.answer_opds_requests_inline_for_test();
    (app, http)
}

/// Open `BOOK_ID` in `format` through the Read action's worker seam, and apply
/// its completion as the Client's tick does.
fn open_book(app: &mut App, format: BookFormat) {
    app.open_opds_reader_book(BOOK_ID, format);
    while app.drain_lib_event() {}
}

/// The bytes the reader holds for the book it opened.
///
/// # Panics
///
/// Panics when the reader holds no book.
fn reader_bytes(app: &App) -> Vec<u8> {
    app.opds_reader_book()
        .expect("the reader holds a book")
        .bytes
        .as_ref()
        .clone()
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
    }
}

/// A feed displaying the book in EPUB only.
fn epub_feed() -> OpdsFeed {
    feed_with_book(vec![acquisition(EPUB_HREF, "application/epub+zip")])
}

/// A feed displaying two books, each offering its EPUB: the shelf a Read of one
/// book can be overtaken on.
fn two_book_feed() -> OpdsFeed {
    let mut feed = epub_feed();
    feed.books.push(OpdsBook {
        id: SECOND_BOOK_ID.to_owned(),
        title: "Emma".to_owned(),
        authors: vec!["Jane Austen".to_owned()],
        summary: None,
        published: None,
        categories: Vec::new(),
        cover_href: None,
        acquisitions: vec![acquisition(SECOND_EPUB_HREF, "application/epub+zip")],
    });
    feed
}

/// Cache `BOOK_ID`'s EPUB file `book_bytes` and return the file's `KOReader`
/// partial MD5: the identity its progress record is keyed by.
fn cache_epub(app: &mut App, book_bytes: &[u8]) -> String {
    let cache = app
        .opds_library
        .books
        .open()
        .expect("the test opens the book cache");
    let path = cache
        .put(
            &opds_book_key(BOOK_ID, BookFormat::Epub),
            BookFormat::Epub,
            book_bytes,
        )
        .expect("the book bytes land in the cache");
    mbv_opds::koreader_partial_md5(&path).expect("a written file has a partial MD5")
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
        source: ImageSource::Opds,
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
/// the cover URL alone, and carries no credential — neither in its cache key
/// nor in its `Debug` rendering — because the fetch rides the committed
/// client.
#[test]
fn an_opds_cover_request_keys_the_url_and_hides_the_credential() {
    let mut app = make_app_stub();
    let client = OpdsClient::new(TEST_URL, "ada", "secret");
    app.opds_runtime.gate.committed = Some(client);

    let req = app
        .opds_cover_request(COVER_HREF)
        .expect("a connected Service builds the request");

    assert!(matches!(req.source, ImageSource::Opds));
    assert_eq!(req.item_id, COVER_HREF);
    assert_eq!(req.cache_key, mbv_images::opds_cover_cache_key(COVER_HREF));
    assert!(
        !req.cache_key.contains("secret"),
        "no credential reaches the cache key: {}",
        req.cache_key
    );
    assert_eq!(format!("{:?}", req.source), "Opds");
}

/// Contract (design D4): a book the cache does not hold is downloaded from the
/// acquisition link the feed advertised, published into the cache, and opened in
/// the reader.
#[test]
fn a_book_the_cache_lacks_is_downloaded_and_opened() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(epub_feed().books);
    http.respond_when("GET /books/dune.epub ", 200, "epub-bytes");

    open_book(&mut app, BookFormat::Epub);

    assert_eq!(reader_bytes(&app), b"epub-bytes");
    assert_eq!(http.request_count(), 1);
    assert!(
        app.opds_library.books.open().is_ok_and(
            |cache| cache.contains(&opds_book_key(BOOK_ID, BookFormat::Epub), BookFormat::Epub)
        ),
        "the cache holds the book under its own key"
    );
}

/// Contract (design D4, `download-cache reuse`): a book the cache already holds
/// is opened as it is, without a request to the catalog and with no committed
/// client behind it.
#[test]
fn a_book_the_cache_holds_is_opened_without_a_request() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(epub_feed().books);
    cache_epub(&mut app, b"cached-bytes");
    app.opds_runtime.gate.committed = None;

    open_book(&mut app, BookFormat::Epub);

    assert_eq!(reader_bytes(&app), b"cached-bytes");
    assert_eq!(
        http.request_count(),
        0,
        "a cache hit asks the server nothing"
    );
}

/// Contract (design D4, `download-cache reuse`): the cache is the answer before
/// the catalog is, so a book already on disk opens while the catalog carries no
/// acquisition in the requested format.
#[test]
fn a_cached_book_is_opened_when_the_feed_no_longer_offers_it() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    // The catalog still holds the book, but advertises its PDF alone.
    app.seed_opds_catalog_for_test(
        feed_with_book(vec![acquisition(PDF_HREF, "application/pdf")]).books,
    );
    cache_epub(&mut app, b"cached-bytes");

    open_book(&mut app, BookFormat::Epub);

    assert_eq!(reader_bytes(&app), b"cached-bytes");
    assert_eq!(
        http.request_count(),
        0,
        "a cache hit needs no acquisition link"
    );
}

/// Contract (design D4 *Book Hero & Format Selection*): the requested format
/// picks its own acquisition link, so one book's EPUB and PDF are two files.
#[test]
fn the_requested_format_selects_its_own_acquisition_link() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(
        feed_with_book(vec![
            acquisition(EPUB_HREF, "application/epub+zip"),
            acquisition(PDF_HREF, "application/pdf"),
        ])
        .books,
    );
    http.respond_when("GET /books/dune.pdf ", 200, "pdf-bytes");

    open_book(&mut app, BookFormat::Pdf);

    assert_eq!(reader_bytes(&app), b"pdf-bytes");
    assert!(
        http.requests()[0].starts_with("GET /books/dune.pdf "),
        "the PDF link is the one fetched: {}",
        http.requests()[0]
    );
    assert!(
        !app.opds_library.books.open().is_ok_and(
            |cache| cache.contains(&opds_book_key(BOOK_ID, BookFormat::Epub), BookFormat::Epub)
        ),
        "the EPUB the test did not ask for was not downloaded"
    );
}

/// Contract (change `add-opds-ebook-reader`, review fix for PR #1166, finding
/// 15): a Read that cannot download reports why in the toast a failed catalog
/// load raises, and leaves the reader it would replace as it was — the failure
/// used to reach a log line the window never shows.
#[test]
fn a_read_that_cannot_download_reports_the_reason() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(epub_feed().books);
    http.respond_when("GET /books/dune.epub ", 500, "");
    app.clear_toasts_for_test();

    open_book(&mut app, BookFormat::Epub);

    assert!(
        app.newest_toast_text()
            .starts_with("Could not open the book: "),
        "the failure reaches the user: {}",
        app.newest_toast_text()
    );
    assert!(
        app.newest_toast_text().contains("HTTP 500"),
        "the toast carries the reason: {}",
        app.newest_toast_text()
    );
    assert!(app.opds_reader_book().is_none(), "no book opens");
}

/// Contract (change `add-opds-ebook-reader`, review fix for PR #1166, finding 5:
/// "a second press on the same book while it downloads starts no second
/// download"): the request in flight already names the book and the format, so
/// the second press starts nothing and the one download opens the reader.
#[test]
fn a_second_press_on_the_downloading_book_starts_no_second_download() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(epub_feed().books);
    http.respond_when("GET /books/dune.epub ", 200, "epub-bytes");
    let held = hold_opds_requests(&mut app);

    app.open_opds_reader_book(BOOK_ID, BookFormat::Epub);
    app.open_opds_reader_book(BOOK_ID, BookFormat::Epub);

    assert_eq!(held_opds_requests(&held), 1, "one download for one book");
    answer_opds_requests(&mut app, &held);
    assert_eq!(reader_bytes(&app), b"epub-bytes");
}

/// Contract (finding 5: "a Read of another book takes over. ... The reader opens
/// when the latest request completes"): the book the user pressed second is the
/// one that opens, whatever order the answers arrive in.
#[test]
fn a_read_of_another_book_takes_over() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(two_book_feed().books);
    http.respond_when("GET /books/dune.epub ", 200, "dune-bytes");
    http.respond_when("GET /books/emma.epub ", 200, "emma-bytes");
    let held = hold_opds_requests(&mut app);

    app.open_opds_reader_book(BOOK_ID, BookFormat::Epub);
    app.open_opds_reader_book(SECOND_BOOK_ID, BookFormat::Epub);
    answer_opds_requests_late(&mut app, &held);

    assert_eq!(
        app.opds_reader_book().map(|book| book.book_id.as_str()),
        Some(SECOND_BOOK_ID),
        "the reader opens the book the user asked for last"
    );
    assert_eq!(reader_bytes(&app), b"emma-bytes");
}

/// The book files the cache directory holds, by name.
fn cache_files() -> Vec<String> {
    let root = mbv_config::cache_dir().join("opds").join("books");
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// One Service transition that outlives the requests a destination has out: a
/// setup attempt of the same server that fails, a disable, and a removal each
/// raise the setup generation, so every completion still in flight is refused.
#[derive(Debug, Clone, Copy)]
enum OpdsTransition {
    /// A setup attempt of the same server that fails.
    FailedSetup,
    /// The Service is disabled.
    Disabled,
    /// The Service is removed.
    Removed,
}

/// Run `transition`, as the Service screen's press leaves it.
fn outlive_service(app: &mut App, transition: OpdsTransition) {
    match transition {
        OpdsTransition::FailedSetup => {
            let generation = app.opds_runtime.begin_setup();
            app.opds_runtime
                .complete(generation, ServiceState::Unavailable);
        }
        OpdsTransition::Disabled => app.stop_service_worker(mbv_config::Service::Opds),
        OpdsTransition::Removed => app.remove_opds_confirmed(),
    }
}

/// Contract (change `add-opds-ebook-reader`, review fix for PR #1166, finding
/// 4): a completion the setup generation refuses retires the mark its request
/// held, so a failed re-setup of the same server, a disable, and a removal never
/// leave the loading spinner or a Read's opening mark set for ever.
#[rstest::rstest]
#[case::failed_setup(OpdsTransition::FailedSetup)]
#[case::disabled(OpdsTransition::Disabled)]
#[case::removed(OpdsTransition::Removed)]
fn a_completion_a_new_generation_refuses_retires_its_mark(#[case] transition: OpdsTransition) {
    let _dir = TestStateDirGuard::new();
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(epub_feed().books);
    http.respond_repeated(500, "", 4);
    let held = hold_opds_requests(&mut app);

    app.opds_load_catalog();
    app.open_opds_reader_book(BOOK_ID, BookFormat::Epub);
    outlive_service(&mut app, transition);
    answer_opds_requests(&mut app, &held);

    assert!(
        !app.opds_catalog_loading(),
        "the loading spinner retires with the completion the generation refused"
    );
    assert!(
        app.opds_library.opening.is_none(),
        "and the Read's opening mark retires with it"
    );
}

/// Contract (change `add-opds-ebook-reader`, review fix for PR #1166, finding
/// 2): a Read that completes after the user left the Books destination drops its
/// open silently, and the book it downloaded stays in the cache, so the next
/// Read of it is immediate.
#[test]
fn a_read_that_lands_after_the_user_left_books_opens_no_reader() {
    let _dir = TestStateDirGuard::new();
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(epub_feed().books);
    http.respond_when("GET /books/dune.epub ", 200, "epub-bytes");
    let held = hold_opds_requests(&mut app);

    app.open_opds_reader_book(BOOK_ID, BookFormat::Epub);
    app.seed_active_tab_for_test(TabSelection::Home);
    answer_opds_requests(&mut app, &held);

    assert!(
        app.opds_reader_book().is_none(),
        "no reader opens over the destination the user shows"
    );
    assert!(
        app.opds_library.opening.is_none(),
        "the Read's mark retires whether the reader opens or not"
    );

    app.seed_active_tab_for_test(TabSelection::OpdsBooks);
    app.open_opds_reader_book(BOOK_ID, BookFormat::Epub);
    answer_opds_requests(&mut app, &held);

    assert_eq!(
        reader_bytes(&app),
        b"epub-bytes",
        "the cached book opens at once"
    );
    assert_eq!(
        http.request_count(),
        1,
        "the second Read of the dropped open asks the server nothing"
    );
}

/// Contract (change `add-opds-ebook-reader`, review fix for PR #1166, finding
/// 7): the book cache opens on the worker that first needs it, so the core
/// thread that takes a Read creates, scans, and locks no cache directory.
#[test]
fn a_read_opens_the_book_cache_on_its_worker() {
    let _dir = TestStateDirGuard::new();
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(epub_feed().books);
    http.respond_when("GET /books/dune.epub ", 200, "epub-bytes");
    let held = hold_opds_requests(&mut app);

    app.open_opds_reader_book(BOOK_ID, BookFormat::Epub);

    assert!(
        !mbv_config::cache_dir().join("opds").exists(),
        "the core thread that took the Read created no cache directory"
    );

    answer_opds_requests(&mut app, &held);

    assert_eq!(reader_bytes(&app), b"epub-bytes");
    assert!(
        !cache_files().is_empty(),
        "the worker opened the one cache the state shares"
    );
}

/// Contract (spec `opds-service` *Downloaded books are cached locally and purged
/// on Service replacement or removal*; change `add-opds-ebook-reader`, review fix
/// for PR #1166, finding 9): a replacement or a removal cancels the publish gate
/// the download in flight holds, and a cancelled gate publishes nothing, so the
/// book of a removed server can neither survive the purge nor make it fail.
#[test]
fn a_download_the_purged_service_outlived_publishes_nothing() {
    let _dir = TestStateDirGuard::new();
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Unavailable);
    app.seed_opds_catalog_for_test(epub_feed().books);
    http.respond_when("GET /books/dune.epub ", 200, "epub-bytes");
    let cache = app
        .opds_library
        .books
        .open()
        .expect("the test opens the cache");
    // The press's job: the cache handle and the gate it publishes through.
    let ask = app.opds_read_ask(BOOK_ID, BookFormat::Epub);
    let downloaded = cache.root().join("download-0000000000000001.epub.tmp");
    std::fs::write(&downloaded, b"epub-bytes").expect("the download lands beside the cache");

    app.remove_opds_confirmed();
    let published = crate::app::dispatch::opds::worker::publish(&ask, &cache, &downloaded);

    assert!(
        matches!(published, Err(OpdsError::Cancelled)),
        "the purge cancels the publish in flight, got {published:?}"
    );
    assert!(
        cache_files().is_empty(),
        "no book of the removed Service is left in the purged cache: {:?}",
        cache_files()
    );
}
