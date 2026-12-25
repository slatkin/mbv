//! The Books destination's OPDS catalog browse (change `add-opds-ebook-reader`,
//! task 5.2, design D4): the root feed's browse modes, drilled-down breadcrumbs,
//! paginated acquisition feeds, inline search, and the search template cached
//! once per session. Every request goes over `MockHttp`: no test reaches a
//! server.

use super::*;
use mbv_core::service_runtime::ServiceState;
use mbv_net::mock_http::MockHttp;
use mbv_opds::{OpdsClient, OpdsFeed};

/// A URL that never leaves the process: the mock transport ignores it, but it
/// must remain an IP literal so the default resolver never attempts DNS.
const TEST_URL: &str = "http://127.0.0.1:1";

/// A stub whose OPDS Service is Ready over a mock catalog, so a browse intent
/// fetches a scripted answer instead of reaching a server.
fn app_with_mock_catalog() -> (App, MockHttp) {
    let mut app = make_app_stub();
    let http = MockHttp::new();
    let client = OpdsClient::new(TEST_URL, "ada", "secret").with_test_agent(http.agent());
    app.opds_runtime.gate.state = ServiceState::Ready;
    app.opds_runtime.gate.committed = Some(client);
    (app, http)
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

/// One navigation entry of a feed: a browse section leading to `href`.
fn nav(title: &str, href: &str) -> String {
    format!(
        "<entry><title>{title}</title><id>urn:nav{href}</id>\
         <link rel=\"subsection\" type=\"application/atom+xml;profile=opds-catalog\" \
         href=\"{href}\"/></entry>"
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

/// The link advertising the catalog's search endpoint.
fn search_link(href: &str) -> String {
    format!("<link rel=\"search\" type=\"application/atom+xml\" href=\"{href}\"/>")
}

/// The link advertising the next page of a feed.
fn next_link(href: &str) -> String {
    format!("<link rel=\"next\" type=\"application/atom+xml\" href=\"{href}\"/>")
}

/// One `OpenSearch` 1.1 description advertising `template` for Atom feeds.
fn opensearch(template: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <OpenSearchDescription xmlns=\"http://a9.com/-/spec/opensearch/1.1/\">\
         <Url type=\"application/atom+xml\" template=\"{template}\"/></OpenSearchDescription>"
    )
}

/// The book ids `feed` displays, in order.
fn book_ids(feed: &OpdsFeed) -> Vec<&str> {
    feed.books.iter().map(|book| book.id.as_str()).collect()
}

/// The feed on display.
///
/// # Panics
///
/// Panics when the session displays no feed at all.
fn current_feed(app: &App) -> &OpdsFeed {
    app.opds_browse
        .current_feed
        .as_ref()
        .expect("the session must display a feed")
}

/// The title the feed on display is displayed under.
fn current_title(app: &App) -> Option<&str> {
    app.opds_browse
        .current
        .as_ref()
        .map(|crumb| crumb.title.as_str())
}

/// Contract (spec `opds-book-browsing` *Browse modes follow the OPDS root feed*,
/// design D4): `/opds` supplies the browse modes, the first is selected, and its
/// own feed is loaded.
#[test]
fn the_root_feed_supplies_the_browse_modes_and_selects_the_first() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond_when(
        "GET /opds ",
        200,
        &feed(
            "",
            &format!(
                "{}{}",
                nav("New", "/opds/new"),
                nav("All Books", "/opds/all")
            ),
        ),
    );
    http.respond_when("GET /opds/new ", 200, &feed("", &book("book-1", "Dune")));

    app.opds_load_catalog();

    let titles: Vec<&str> = app
        .opds_browse
        .root_entries
        .iter()
        .map(|entry| entry.title.as_str())
        .collect();
    assert_eq!(titles, ["New", "All Books"]);
    assert_eq!(app.opds_browse.active_mode_idx, 0);
    assert_eq!(book_ids(current_feed(&app)), ["book-1"]);
    assert_eq!(current_title(&app), Some("New"));
    assert_eq!(app.opds_browse.breadcrumb, Vec::new());
}

/// Contract (spec `opds-book-browsing` *Browse modes follow the OPDS root feed*):
/// selecting another mode loads its feed and drops the trail the previous mode
/// drilled.
#[test]
fn selecting_a_mode_loads_its_feed_and_clears_the_breadcrumb() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond_when(
        "GET /opds ",
        200,
        &feed(
            "",
            &format!(
                "{}{}",
                nav("New", "/opds/new"),
                nav("All Books", "/opds/all")
            ),
        ),
    );
    http.respond_when(
        "GET /opds/new ",
        200,
        &feed("", &nav("Asimov", "/opds/authors/asimov")),
    );
    http.respond_when(
        "GET /opds/authors/asimov ",
        200,
        &feed("", &book("book-1", "Foundation")),
    );
    http.respond_when("GET /opds/all ", 200, &feed("", &book("book-2", "Dune")));
    app.opds_load_catalog();
    app.opds_navigate_into(0);
    assert_eq!(
        app.opds_browse.breadcrumb.len(),
        1,
        "the drill-down joined the trail"
    );

    app.opds_select_mode(1);

    assert_eq!(app.opds_browse.active_mode_idx, 1);
    assert_eq!(app.opds_browse.breadcrumb, Vec::new());
    assert_eq!(book_ids(current_feed(&app)), ["book-2"]);
    assert_eq!(current_title(&app), Some("All Books"));
}

/// Contract (spec `opds-book-browsing` scenario *Drilling into an Author or
/// Series feed*, design D4): an entry's child feed replaces the feed on display
/// and joins the breadcrumb trail, and Back pops the trail and restores the
/// parent feed.
#[test]
fn drilling_into_a_feed_pushes_the_breadcrumb_and_back_restores_the_parent() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond_when("GET /opds ", 200, &feed("", &nav("New", "/opds/new")));
    http.respond_when(
        "GET /opds/new ",
        200,
        &feed("", &nav("Asimov", "/opds/authors/asimov")),
    );
    http.respond_when(
        "GET /opds/authors/asimov ",
        200,
        &feed("", &book("book-1", "Foundation")),
    );
    app.opds_load_catalog();

    app.opds_navigate_into(0);

    assert_eq!(app.opds_browse.breadcrumb.len(), 1);
    assert_eq!(
        app.opds_browse.breadcrumb[0].title, "New",
        "the trail names the feed the drill-down left"
    );
    assert_eq!(book_ids(current_feed(&app)), ["book-1"]);
    assert_eq!(current_title(&app), Some("Asimov"));

    app.opds_navigate_back();

    assert_eq!(app.opds_browse.breadcrumb, Vec::new());
    assert_eq!(
        current_feed(&app).nav_entries.len(),
        1,
        "the parent feed is back"
    );
    assert_eq!(current_title(&app), Some("New"));
}

/// Contract (spec `opds-book-browsing` scenario *Reaching the bottom of a
/// paginated book feed*, design D4): a `rel="next"` page is appended in order,
/// a book the feed already holds is not duplicated, and the page's own
/// `rel="next"` decides whether the pagination continues.
#[test]
fn a_feed_with_a_next_link_appends_the_next_page_without_duplicating() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond_when("GET /opds ", 200, &feed("", &nav("New", "/opds/new")));
    http.respond_when(
        "GET /opds/new ",
        200,
        &feed(
            &next_link("/opds/new?page=2"),
            &format!("{}{}", book("book-1", "Dune"), book("book-2", "Emma")),
        ),
    );
    http.respond_when(
        "GET /opds/new?page=2 ",
        200,
        &feed(
            "",
            &format!("{}{}", book("book-2", "Emma"), book("book-3", "Ulysses")),
        ),
    );
    app.opds_load_catalog();

    app.opds_load_next_page();

    assert_eq!(
        book_ids(current_feed(&app)),
        ["book-1", "book-2", "book-3"],
        "the page is appended in order, and the book both pages list once"
    );
    assert!(
        current_feed(&app).next_href.is_none(),
        "the last page ends the pagination"
    );
}

/// Contract (spec `opds-book-browsing` scenario *Searching for a book title or
/// author*, design D4): the root feed's `rel="search"` template answers the
/// query with the matching acquisition entries, and the query names the feed on
/// display.
#[test]
fn a_search_link_answers_a_query_with_the_matching_books() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond_when(
        "GET /opds ",
        200,
        &feed(
            &search_link("/opds/search/{searchTerms}"),
            &nav("New", "/opds/new"),
        ),
    );
    http.respond_when("GET /opds/new ", 200, &feed("", &book("book-1", "Dune")));
    http.respond_when(
        "GET /opds/search/dune ",
        200,
        &feed("", &book("book-9", "Dune Messiah")),
    );
    app.opds_load_catalog();

    app.opds_search("dune");

    assert_eq!(app.opds_browse.search_query.as_deref(), Some("dune"));
    assert_eq!(book_ids(current_feed(&app)), ["book-9"]);
}

/// Contract (spec `opds-book-browsing` scenario *Clearing inline search*): the
/// browse mode the search replaced comes back, with its trail intact.
#[test]
fn clearing_a_search_restores_the_mode_feed() {
    let (mut app, http) = app_with_mock_catalog();
    http.respond_when(
        "GET /opds ",
        200,
        &feed(
            &search_link("/opds/search/{searchTerms}"),
            &nav("New", "/opds/new"),
        ),
    );
    http.respond_when("GET /opds/new ", 200, &feed("", &book("book-1", "Dune")));
    http.respond_when(
        "GET /opds/search/dune ",
        200,
        &feed("", &book("book-9", "Dune Messiah")),
    );
    app.opds_load_catalog();
    app.opds_search("dune");

    app.opds_clear_search();

    assert!(app.opds_browse.search_query.is_none());
    assert_eq!(app.opds_browse.active_mode_idx, 0);
    assert_eq!(book_ids(current_feed(&app)), ["book-1"]);
    assert_eq!(current_title(&app), Some("New"));
}

/// Contract (design D4 *Inline search*: the `OpenSearch` description "resolves
/// lazily once per session and caches in memory"): the description is fetched
/// for the first search only, and every later query reuses the cached template.
#[test]
fn an_opensearch_description_is_fetched_once_and_cached() {
    let (mut app, http) = app_with_mock_catalog();
    let template = format!("{TEST_URL}/opds/search/{{searchTerms}}");
    http.respond_when(
        "GET /opds ",
        200,
        &feed(&search_link("/opds/osd"), &nav("New", "/opds/new")),
    );
    http.respond_when("GET /opds/new ", 200, &feed("", &book("book-1", "Dune")));
    http.respond_when("GET /opds/osd ", 200, &opensearch(&template));
    http.respond_when(
        "GET /opds/search/dune ",
        200,
        &feed("", &book("book-9", "Dune Messiah")),
    );
    http.respond_when(
        "GET /opds/search/emma ",
        200,
        &feed("", &book("book-8", "Emma")),
    );
    app.opds_load_catalog();

    app.opds_search("dune");
    app.opds_search("emma");

    let description_requests = http
        .requests()
        .iter()
        .filter(|request| request.contains("GET /opds/osd "))
        .count();
    assert_eq!(description_requests, 1, "the description is fetched once");
    assert_eq!(app.opds_browse.search_query.as_deref(), Some("emma"));
    assert_eq!(book_ids(current_feed(&app)), ["book-8"]);
}
