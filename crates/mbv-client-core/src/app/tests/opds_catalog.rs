//! The Books destination's OPDS catalog walk (change `add-opds-ebook-reader`,
//! design D4): the whole catalog the tree groups, filled page by page from each
//! page's own `rel="next"` link, the guards that land a book the walk already
//! landed once and fail the walk at a page it already asked, the page that fails
//! without blanking the rows that landed, the refresh that reloads the catalog
//! in place, and the launch file's pick that waits for its page. Every request
//! goes over `MockHttp`: no test reaches a server.

use super::*;
use mbv_net::mock_http::MockHttp;
use mbv_opds::{OpdsBook, OpdsClient};

/// A URL that never leaves the process: the mock transport ignores it, but it
/// must remain an IP literal so the default resolver never attempts DNS.
const TEST_URL: &str = "http://127.0.0.1:1";

/// A stub whose OPDS Service is Ready over a mock catalog, with the worker seam
/// answering here, at once, so a test asserts after one drain.
fn app_with_mock_catalog() -> (App, MockHttp) {
    let mut app = make_app_stub();
    let http = MockHttp::new();
    let client = OpdsClient::new(TEST_URL, "ada", "secret").with_test_agent(http.agent());
    app.install_opds_catalog_for_test(client);
    app.answer_opds_requests_inline_for_test();
    (app, http)
}

/// Apply the completions the walk queued, as the Client's tick does.
fn drain(app: &mut App) {
    while app.drain_lib_event() {}
}

/// One Atom feed document carrying `links` (the feed's own `rel` links) and
/// `entries`.
fn feed(links: &str, entries: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <feed xmlns=\"http://www.w3.org/2005/Atom\">\
         <id>urn:feed</id><title>Catalog</title><updated>2024-01-01T00:00:00Z</updated>\
         {links}{entries}</feed>"
    )
}

/// One acquisition entry of a feed: an EPUB book.
fn book(id: &str, title: &str) -> String {
    format!(
        "<entry><title>{title}</title><id>{id}</id>\
         <link rel=\"http://opds-spec.org/acquisition\" type=\"application/epub+zip\" \
         href=\"/books/{id}.epub\"/></entry>"
    )
}

/// One navigation entry of a feed, linking to `href`.
fn nav(title: &str, href: &str) -> String {
    format!(
        "<entry><title>{title}</title><id>{href}</id>\
         <link type=\"application/atom+xml;profile=opds-catalog\" href=\"{href}\"/></entry>"
    )
}

/// The link advertising the next page of a feed.
fn next_link(href: &str) -> String {
    format!("<link rel=\"next\" type=\"application/atom+xml\" href=\"{href}\"/>")
}

/// The book ids the catalog published, in the order its pages landed them.
fn catalog_ids(app: &App) -> Vec<&str> {
    app.opds_catalog_books()
        .iter()
        .map(|book| book.id.as_str())
        .collect()
}

/// One book of a catalog a test seeds, keyed and titled by its id.
fn landed_book(id: &str) -> OpdsBook {
    OpdsBook {
        id: id.to_owned(),
        title: id.to_owned(),
        authors: Vec::new(),
        summary: None,
        published: None,
        categories: Vec::new(),
        cover_href: None,
        acquisitions: Vec::new(),
    }
}

/// Contract (change `add-opds-ebook-reader`, design D4; regression for PR #1166
/// manual testing against Calibre-Web-Automated): a root navigation feed whose
/// alphabetical index is titled `Alphabetical Books` walks through `/opds/books`
/// and `/opds/books/letter/00` to land the catalog's books.
#[test]
fn a_calibre_web_root_walks_alphabetical_books_to_the_complete_list() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond_when(
        "GET /opds ",
        200,
        &feed(
            "",
            &format!(
                "{}{}",
                nav("Alphabetical Books", "/opds/books"),
                nav("Hot Books", "/opds/hot"),
            ),
        ),
    );
    http.respond_when(
        "GET /opds/books ",
        200,
        &feed(
            "",
            &format!(
                "{}{}",
                nav("All", "/opds/books/letter/00"),
                nav("A", "/opds/books/letter/A"),
            ),
        ),
    );
    http.respond_when(
        "GET /opds/books/letter/00 ",
        200,
        &feed("", &book("book-1", "Dune")),
    );

    app.opds_load_catalog();
    drain(&mut app);

    assert_eq!(catalog_ids(&app), ["book-1"]);
    assert!(!app.opds_catalog_failed());
}

/// Contract (change `add-opds-ebook-reader`, design D4: the walk follows each
/// page's own `rel="next"` link): every page's books land in catalog order, and
/// a book id the server lists on two pages lands once.
#[test]
fn the_walk_lands_every_pages_books_once_in_order() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond_when(
        "GET /opds ",
        200,
        &feed(
            &next_link("/opds?page=2"),
            &format!("{}{}", book("book-1", "Dune"), book("book-2", "Emma")),
        ),
    );
    http.respond_when(
        "GET /opds?page=2 ",
        200,
        &feed(
            "",
            &format!("{}{}", book("book-2", "Emma"), book("book-3", "Ulysses")),
        ),
    );

    app.opds_load_catalog();
    drain(&mut app);

    assert_eq!(
        catalog_ids(&app),
        ["book-1", "book-2", "book-3"],
        "the pages land in order, and the book both pages list lands once"
    );
}

/// Contract (change `add-opds-ebook-reader`, design D4; review fix for PR #1166,
/// finding 2: a `rel="next"` link that names a page the walk already asked fails
/// the walk like a page that did not answer): the walk asks no page twice, the
/// standard failure reports, and a Refresh keeps the catalog it published rather
/// than the partial pages it staged.
#[test]
fn a_next_link_the_walk_already_asked_fails_the_walk() {
    let (mut app, http) = app_with_mock_catalog();
    app.seed_opds_catalog_for_test(vec![landed_book("book-1"), landed_book("book-2")]);
    http.respond_when(
        "GET /opds ",
        200,
        &feed(&next_link("/opds?page=2"), &book("book-3", "Ulysses")),
    );
    http.respond_when(
        "GET /opds?page=2 ",
        200,
        &feed(&next_link("/opds"), &book("book-4", "Emma")),
    );

    app.opds_refresh_catalog();
    drain(&mut app);

    assert_eq!(
        http.request_count(),
        2,
        "the walk asks its two pages once each and stops where the link loops back"
    );
    assert_eq!(
        catalog_ids(&app),
        ["book-1", "book-2"],
        "a looping walk publishes none of its pages over the catalog the tree serves"
    );
    assert!(
        app.newest_toast_text()
            .starts_with("Could not load the OPDS catalog"),
        "the walk reports the failure a page that did not answer reports"
    );
}

/// Contract (change `add-opds-ebook-reader`, design D4: a page that fails keeps
/// the books that landed and ends the walk): the failure notice belongs to a
/// catalog that holds no book, so a walk that landed rows paints none.
#[test]
fn a_page_that_fails_keeps_the_books_that_landed() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond_when(
        "GET /opds ",
        200,
        &feed(&next_link("/opds?page=2"), &book("book-1", "Dune")),
    );
    http.respond_when("GET /opds?page=2 ", 500, "");

    app.opds_load_catalog();
    drain(&mut app);

    assert_eq!(catalog_ids(&app), ["book-1"], "the page that landed stays");
    assert!(
        !app.opds_catalog_failed(),
        "a catalog that holds a book paints no failure notice"
    );
    assert!(!app.opds_catalog_loading(), "the walk ended");
}

/// Contract (change `add-opds-ebook-reader`, design D4: Refresh reloads the
/// whole catalog in place): the published list becomes exactly what the server
/// answered this time, and a pick the new answer still holds stays picked.
#[test]
fn refresh_reloads_the_catalog_in_place_and_keeps_a_pick_it_still_holds() {
    let (mut app, http) = app_with_mock_catalog();
    app.seed_opds_catalog_for_test(vec![landed_book("book-1"), landed_book("book-2")]);
    app.opds_select_book("book-1");
    http.respond_when("GET /opds ", 200, &feed("", &book("book-1", "Dune")));

    app.opds_refresh_catalog();
    drain(&mut app);

    assert_eq!(
        catalog_ids(&app),
        ["book-1"],
        "the published list is exactly what the server answered this time"
    );
    assert_eq!(
        app.opds_catalog_selected(),
        Some("book-1"),
        "the pick the reloaded catalog still holds stays"
    );
}

/// Contract (change `add-opds-ebook-reader`, review fix for PR #1166, finding 1:
/// the launch file's pick waits for the page that holds its book): a restored
/// pick is held while no page has landed its book, the page that lands it lands
/// the pick with it, and the walk that ends without it drops it.
#[test]
fn a_restored_pick_waits_for_its_page_and_goes_when_the_catalog_lacks_it() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond(
        200,
        &feed(&next_link("/opds?page=2"), &book("book-1", "Dune")),
    );
    http.respond(200, &feed("", &book("book-2", "Emma")));

    app.opds_restore_book_pick("book-1");
    assert_eq!(
        app.opds_catalog_selected(),
        Some("book-1"),
        "the pick waits before any page holds its book"
    );

    app.opds_load_catalog();
    drain(&mut app);
    assert_eq!(
        app.opds_catalog_selected(),
        Some("book-1"),
        "the page that lands the book fills the pick it waited for"
    );

    http.respond(200, &feed("", &book("book-2", "Emma")));
    app.opds_refresh_catalog();
    drain(&mut app);

    assert_eq!(
        app.opds_catalog_selected(),
        None,
        "a walk that ends without the book drops the pick"
    );
}

/// Contract (change `add-opds-ebook-reader`, review fix for PR #1166, finding 1:
/// a pick the session made wins): a restored pick never replaces the book the
/// session already picked.
#[test]
fn a_restored_pick_never_replaces_the_sessions_own_pick() {
    let mut app = make_app_stub();
    app.seed_opds_catalog_for_test(vec![landed_book("book-1"), landed_book("book-2")]);
    app.opds_select_book("book-2");

    app.opds_restore_book_pick("book-1");

    assert_eq!(
        app.opds_catalog_selected(),
        Some("book-2"),
        "the session's own pick holds"
    );
}
