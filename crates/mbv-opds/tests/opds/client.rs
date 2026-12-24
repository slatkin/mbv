//! Contract tests for `OpdsClient`: the Basic Auth header every request
//! carries, root-feed fetching, status classification, search, cover bytes, and
//! streaming book download. Every request goes over `MockHttp`: no test reaches
//! a server.

use mbv_net::mock_http::MockHttp;
use mbv_opds::OpdsClient;
use rstest::rstest;

use super::{atom, error_kind, navigation_feed, remove_dir, temp_dir};

/// A URL that never leaves the process: the mock transport ignores it, but it
/// must remain an IP literal so the default resolver never attempts DNS.
const TEST_URL: &str = "http://127.0.0.1:1";

/// The `Authorization` header value RFC 7617 derives from `user:secret`.
pub(super) const BASIC_USER_SECRET: &str = "Basic dXNlcjpzZWNyZXQ=";

fn client() -> OpdsClient {
    OpdsClient::new(TEST_URL, "user", "secret")
}

fn mock_client() -> (OpdsClient, MockHttp) {
    let http = MockHttp::new();
    let agent = http.agent();
    (client().with_test_agent(agent), http)
}

/// The `Authorization` header value of one request's wire text. The header name
/// is compared case-insensitively, the value exactly.
pub(super) fn authorization_value(wire: &str) -> Option<&str> {
    wire.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("authorization")
            .then(|| value.trim())
    })
}

#[test]
fn every_request_carries_basic_authentication() {
    let (client, http) = mock_client();
    http.respond(200, &atom(""));

    let _feed = client.fetch_root_feed().expect("the root feed parses");

    assert_eq!(
        authorization_value(&http.requests()[0]),
        Some(BASIC_USER_SECRET)
    );
}

#[test]
fn the_root_feed_comes_from_the_opds_path_and_is_parsed() {
    let (client, http) = mock_client();
    http.respond(200, &navigation_feed());

    let feed = client.fetch_root_feed().expect("the root feed parses");

    assert_eq!(feed.nav_entries.len(), 2);
    assert!(http.requests()[0].starts_with("GET /opds HTTP/1.1"));
}

#[test]
fn a_server_url_already_naming_the_root_feed_is_used_as_it_is() {
    let http = MockHttp::new();
    let client = OpdsClient::new(&format!("{TEST_URL}/opds/"), "user", "secret")
        .with_test_agent(http.agent());
    http.respond(200, &navigation_feed());

    let feed = client.fetch_root_feed().expect("the root feed parses");

    assert_eq!(feed.nav_entries.len(), 2);
    assert!(http.requests()[0].starts_with("GET /opds HTTP/1.1"));
}

#[rstest]
#[case(401, "unauthorized")]
#[case(403, "forbidden")]
#[case(404, "not found")]
#[case(503, "service unavailable")]
#[case(500, "http")]
fn an_answered_status_is_classified(#[case] status: u16, #[case] expected: &str) {
    let (client, http) = mock_client();
    http.respond(status, "");

    let error = client.fetch_root_feed().expect_err("the request fails");

    assert_eq!(error_kind(&error), expected);
}

#[test]
fn a_failed_connection_is_an_http_error() {
    let (client, http) = mock_client();
    http.fail(std::io::ErrorKind::ConnectionRefused);

    let error = client.fetch_root_feed().expect_err("the request fails");

    assert_eq!(error_kind(&error), "http");
}

#[test]
fn a_body_that_is_not_an_atom_feed_is_an_xml_error() {
    let (client, http) = mock_client();
    http.respond(200, "<html><body>Not a catalog</body></html>");

    let error = client.fetch_root_feed().expect_err("the request fails");

    assert_eq!(error_kind(&error), "xml");
}

#[test]
fn search_substitutes_the_percent_encoded_query() {
    let (client, http) = mock_client();
    http.respond(200, &atom(""));
    let template = format!("{TEST_URL}/opds/search?q={{searchTerms}}&mode=books");

    let _feed = client
        .search(&template, "dune messiah & more")
        .expect("the search feed parses");

    assert!(
        http.requests()[0]
            .starts_with("GET /opds/search?q=dune%20messiah%20%26%20more&mode=books HTTP/1.1")
    );
}

/// PR #1166 review: every request used to carry the Basic credential, so a
/// cover or acquisition href that another host serves, an absolute or
/// `//host` href resolved by the feed, sent the OPDS password there, and a
/// `http://` href sent it to a server configured as `https://` in clear text.
///
/// Each case asserts whether the OPDS credential itself travels: a URL may
/// still carry userinfo of its own, which ureq answers with a Basic header the
/// catalog already knows.
#[rstest]
#[case::same_origin("http://127.0.0.1:8080", "http://127.0.0.1:8080/books/1.epub", true)]
#[case::default_port("http://127.0.0.1", "http://127.0.0.1:80/books/1.epub", true)]
#[case::other_port("http://127.0.0.1:8080", "http://127.0.0.1/books/1.epub", false)]
#[case::other_host("http://127.0.0.1:8080", "http://127.0.0.2:8080/books/1.epub", false)]
#[case::other_scheme("https://127.0.0.1:8080", "http://127.0.0.1:8080/books/1.epub", false)]
#[case::userinfo_naming_the_server(
    "http://127.0.0.1:8080",
    "http://catalog@127.0.0.1:8080/books/1.epub",
    true
)]
#[case::userinfo_masking_another_host(
    "http://127.0.0.1:8080",
    "http://127.0.0.1:8080@127.0.0.2:8080/books/1.epub",
    false
)]
fn the_credential_travels_only_to_the_configured_origin(
    #[case] server_url: &str,
    #[case] url: &str,
    #[case] expected: bool,
) {
    let http = MockHttp::new();
    let client = OpdsClient::new(server_url, "user", "secret").with_test_agent(http.agent());
    http.respond(200, "cover bytes");

    let _cover = client.fetch_cover(url).expect("the cover is fetched");

    assert_eq!(
        authorization_value(&http.requests()[0]) == Some(BASIC_USER_SECRET),
        expected
    );
}

/// PR #1166 review: ureq drops the `Authorization` header on every redirect it
/// follows, so a server behind a reverse proxy that answers `GET /opds` with
/// `301 Location: /opds/` rejected the redirected request with 401, and setup
/// and the catalog failed with Unauthorized. The client follows the redirect
/// itself and asks `authorization_for` again for every hop.
///
/// A hop that changes scheme is not in this table: `MockHttp` is not TLS, and
/// ureq refuses an `https` URL on it. The scheme answer is
/// `the_credential_travels_only_to_the_configured_origin`'s
/// `case::other_scheme`, which is the same decision this loop asks per hop.
#[rstest]
#[case::same_origin("http://127.0.0.1:8080", "http://127.0.0.1:8080/opds/", true)]
#[case::path_only("http://127.0.0.1:8080", "/opds/", true)]
#[case::other_port("http://127.0.0.1:8080", "http://127.0.0.1:9090/opds/", false)]
#[case::other_host("http://127.0.0.1:8080", "http://127.0.0.2:8080/opds/", false)]
fn a_redirect_keeps_the_credential_only_on_the_configured_origin(
    #[case] server_url: &str,
    #[case] location: &str,
    #[case] expected: bool,
) {
    let http = MockHttp::new();
    let client = OpdsClient::new(server_url, "user", "secret").with_test_agent(http.agent());
    http.respond_redirect(301, location);
    http.respond(200, &navigation_feed());

    let feed = client.fetch_root_feed().expect("the redirect is followed");

    assert_eq!(feed.nav_entries.len(), 2);
    assert_eq!(
        authorization_value(&http.requests()[1]) == Some(BASIC_USER_SECRET),
        expected
    );
}

/// Queues `count` redirects back to `/opds`: a server that redirects for ever.
fn redirect_forever(http: &MockHttp, count: usize) {
    for _ in 0..count {
        http.respond_redirect(302, "/opds");
    }
}

/// PR #1166 review: the client follows redirects itself, so it bounds them: a
/// server that keeps redirecting fails the request instead of looping.
#[test]
fn redirects_stop_at_the_limit() {
    let (client, http) = mock_client();
    redirect_forever(&http, OpdsClient::MAX_REDIRECTS + 2);

    let error = client
        .fetch_root_feed()
        .expect_err("the redirect loop fails");

    assert_eq!(error_kind(&error), "http");
    assert_eq!(http.request_count(), OpdsClient::MAX_REDIRECTS + 1);
}

#[test]
fn a_cover_is_returned_as_its_bytes() {
    let (client, http) = mock_client();
    http.respond(200, "cover bytes");

    let cover = client
        .fetch_cover(&format!("{TEST_URL}/covers/1.jpg"))
        .expect("the cover is fetched");

    assert_eq!(cover, b"cover bytes");
    assert!(http.requests()[0].starts_with("GET /covers/1.jpg HTTP/1.1"));
}

#[test]
fn a_book_downloads_to_a_file() {
    let (client, http) = mock_client();
    http.respond(200, "epub bytes");
    let dir = temp_dir("download");
    let dest = dir.join("book.epub");

    client
        .download_book(&format!("{TEST_URL}/books/1.epub"), &dest)
        .expect("the book downloads");

    assert_eq!(
        std::fs::read(&dest).expect("the downloaded file is readable"),
        b"epub bytes"
    );
    remove_dir(&dir);
}

/// PR #1166 review: the client follows a book's redirect itself, so the file
/// holds the body of the hop that answers it.
#[test]
fn a_book_download_follows_a_redirect() {
    let (client, http) = mock_client();
    http.respond_redirect(302, "/books/1.epub");
    http.respond(200, "epub bytes");
    let dir = temp_dir("download-redirect");
    let dest = dir.join("book.epub");

    client
        .download_book(&format!("{TEST_URL}/books/1"), &dest)
        .expect("the book downloads");

    assert_eq!(
        std::fs::read(&dest).expect("the downloaded file is readable"),
        b"epub bytes"
    );
    remove_dir(&dir);
}

/// An `OpenSearch` description whose Atom template is relative to the
/// description document, the shape an aggregating catalog advertises.
fn relative_search_description() -> &'static str {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/">
  <Url type="application/atom+xml" template="/opds/search?q={searchTerms}&amp;feed=books"/>
</OpenSearchDescription>"#
}

/// PR #1166 review: `fetch_search_template` returned the `template` attribute
/// as written, so a relative template stayed relative, `search` sent it as a
/// request path, and every search failed with a bad URI.
#[test]
fn a_relative_search_template_resolves_against_the_description_url() {
    let (client, http) = mock_client();
    http.respond(200, relative_search_description());
    let description = format!("{TEST_URL}/opds/opensearch.xml");

    let template = client
        .fetch_search_template(&description)
        .expect("the description parses");
    http.respond(200, &atom(""));
    let _feed = client
        .search(&template.url_template, "dune")
        .expect("the search feed parses");

    assert_eq!(
        template.url_template,
        format!("{TEST_URL}/opds/search?q={{searchTerms}}&feed=books")
    );
    assert!(http.requests()[1].starts_with("GET /opds/search?q=dune&feed=books HTTP/1.1"));
}
