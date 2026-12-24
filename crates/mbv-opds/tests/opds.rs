//! Contract tests for the OPDS 1.2 Atom parser and the `OpenSearch` template
//! parser. Every fixture is synthetic XML: no test reaches a server.

use mbv_opds::{
    BookFormat, OpdsAcquisitionLink, OpdsBook, OpdsError, parse_feed, parse_opensearch_template,
};
use rstest::rstest;

mod opds {
    use super::*;

    mod cache;
    mod client;
    mod kosync;
    mod progress;
}

/// The feed URL every fixture resolves its relative hrefs against, so its
/// directory is `https://catalog.example.org/opds/`.
const FEED_URL: &str = "https://catalog.example.org/opds/new";

/// Wraps `body` in the Atom envelope an OPDS document carries.
fn atom(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xmlns:opds="http://opds-spec.org/2010/catalog">
{body}
</feed>"#
    )
}

/// A navigation feed: two browse sections, one of them with a subtitle.
fn navigation_feed() -> String {
    atom(
        r#"  <id>urn:uuid:root</id>
  <title>Catalog</title>
  <entry>
    <id>urn:uuid:new</id>
    <title>New arrivals</title>
    <subtitle>Recently added books</subtitle>
    <link rel="subsection" type="application/atom+xml;profile=opds-catalog" href="new"/>
  </entry>
  <entry>
    <id>urn:uuid:authors</id>
    <title>Authors</title>
    <link type="application/atom+xml;profile=opds-catalog" href="/opds/authors"/>
  </entry>"#,
    )
}

/// A navigation feed holding exactly one child link to `href`.
fn navigation_feed_with_href(href: &str) -> String {
    atom(&format!(
        r#"  <entry>
    <id>urn:uuid:child</id>
    <title>Child</title>
    <link rel="subsection" type="application/atom+xml" href="{href}"/>
  </entry>"#
    ))
}

/// An acquisition feed: one fully described book offering PDF, an unsupported
/// MOBI, CBZ, and EPUB, plus the feed's pagination and search links.
fn acquisition_feed() -> String {
    atom(
        r#"  <id>urn:uuid:new</id>
  <title>New arrivals</title>
  <link rel="next" href="page/2"/>
  <link rel="search" type="application/atom+xml" href="opensearch.xml"/>
  <entry>
    <id>urn:uuid:book-1</id>
    <title>Deep Work</title>
    <author>
      <name>Cal Newport</name>
    </author>
    <author>
      <name>Ada Lovelace</name>
    </author>
    <summary>Deep work &amp; focus &#8212; a book</summary>
    <published>2016-01-05T00:00:00+00:00</published>
    <updated>2020-02-02T00:00:00+00:00</updated>
    <category term="business" label="Business"/>
    <category term="computing"/>
    <link rel="http://opds-spec.org/image" type="image/jpeg" href="covers/1.jpg"/>
    <link rel="http://opds-spec.org/image/thumbnail" type="image/jpeg" href="covers/1-thumb.jpg"/>
    <link rel="http://opds-spec.org/acquisition" type="application/pdf" href="books/1.pdf" length="3072"/>
    <link rel="http://opds-spec.org/acquisition/open-access" type="application/x-mobipocket-ebook" href="books/1.mobi"/>
    <link rel="http://opds-spec.org/acquisition" type="application/vnd.comicbook+zip" href="books/1.cbz" length="2048"/>
    <link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="books/1.epub" length="1024"/>
  </entry>"#,
    )
}

/// An acquisition feed whose book carries neither a summary nor a published
/// date.
fn content_only_feed() -> String {
    atom(
        r#"  <entry>
    <id>urn:uuid:book-2</id>
    <title>Content Only</title>
    <content type="text">Only content here.</content>
    <updated>2021-03-04T00:00:00+00:00</updated>
    <link rel="http://opds-spec.org/acquisition" type="application/pdf" href="books/2.pdf"/>
  </entry>"#,
    )
}

/// An `OpenSearch` description whose first `Url` is HTML and whose second is the
/// Atom template mbv searches with.
fn opensearch_description() -> &'static str {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/">
  <ShortName>Catalog</ShortName>
  <Description>Search the catalog</Description>
  <Url type="text/html" template="https://catalog.example.org/opds/search?q={searchTerms}"/>
  <Url type="application/atom+xml" template="https://catalog.example.org/opds/search?q={searchTerms}&amp;feed=books"/>
</OpenSearchDescription>"#
}

/// An acquisition feed whose book writes its title and summary as CDATA, the
/// way an aggregated catalog escapes markup.
fn cdata_feed() -> String {
    atom(
        r#"  <entry>
    <id>urn:uuid:book-3</id>
    <title><![CDATA[Book Title]]></title>
    <summary><![CDATA[Hello & <world>]]></summary>
    <link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="books/3.epub"/>
  </entry>"#,
    )
}

/// An acquisition feed whose book carries an Atom `<source>`: the catalog it
/// was copied from, with a title, an id, a category, and links of its own.
fn sourced_feed() -> String {
    atom(
        r#"  <entry>
    <id>urn:uuid:book-4</id>
    <title>Aggregated Book</title>
    <source>
      <id>urn:uuid:origin</id>
      <title>Origin Catalog</title>
      <category term="origin"/>
      <link rel="self" type="application/atom+xml" href="origin.xml"/>
      <link rel="http://opds-spec.org/image" type="image/jpeg" href="origin-cover.jpg"/>
    </source>
    <link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="books/4.epub"/>
  </entry>"#,
    )
}

#[rstest]
#[case(
    0,
    "urn:uuid:new",
    "New arrivals",
    "https://catalog.example.org/opds/new"
)]
#[case(
    1,
    "urn:uuid:authors",
    "Authors",
    "https://catalog.example.org/opds/authors"
)]
fn navigation_entries_parse(
    #[case] index: usize,
    #[case] id: &str,
    #[case] title: &str,
    #[case] href: &str,
) {
    let feed = parse_feed(&navigation_feed(), FEED_URL).unwrap();

    assert_eq!(feed.nav_entries[index].id, id);
    assert_eq!(feed.nav_entries[index].title, title);
    assert_eq!(feed.nav_entries[index].href, href);
}

#[test]
fn navigation_entry_carries_its_subtitle() {
    let feed = parse_feed(&navigation_feed(), FEED_URL).unwrap();

    assert_eq!(
        feed.nav_entries[0].subtitle.as_deref(),
        Some("Recently added books")
    );
}

#[test]
fn navigation_feed_has_no_books() {
    let feed = parse_feed(&navigation_feed(), FEED_URL).unwrap();

    assert_eq!(feed.books.len(), 0);
}

#[test]
fn acquisition_entry_becomes_a_book() {
    let feed = parse_feed(&acquisition_feed(), FEED_URL).unwrap();

    assert_eq!(
        feed.books,
        [OpdsBook {
            id: "urn:uuid:book-1".to_owned(),
            title: "Deep Work".to_owned(),
            authors: vec!["Cal Newport".to_owned(), "Ada Lovelace".to_owned()],
            summary: Some("Deep work & focus \u{2014} a book".to_owned()),
            published: Some("2016-01-05T00:00:00+00:00".to_owned()),
            categories: vec!["Business".to_owned(), "computing".to_owned()],
            cover_href: Some("https://catalog.example.org/opds/covers/1.jpg".to_owned()),
            acquisitions: vec![
                OpdsAcquisitionLink {
                    href: "https://catalog.example.org/opds/books/1.epub".to_owned(),
                    mime_type: "application/epub+zip".to_owned(),
                    length_bytes: Some(1024),
                },
                OpdsAcquisitionLink {
                    href: "https://catalog.example.org/opds/books/1.cbz".to_owned(),
                    mime_type: "application/vnd.comicbook+zip".to_owned(),
                    length_bytes: Some(2048),
                },
                OpdsAcquisitionLink {
                    href: "https://catalog.example.org/opds/books/1.pdf".to_owned(),
                    mime_type: "application/pdf".to_owned(),
                    length_bytes: Some(3072),
                },
            ],
        }]
    );
}

#[test]
fn acquisition_entry_never_becomes_a_navigation_entry() {
    let feed = parse_feed(&acquisition_feed(), FEED_URL).unwrap();

    assert_eq!(feed.nav_entries.len(), 0);
}

#[test]
fn acquisitions_keep_only_supported_formats_in_priority_order() {
    let feed = parse_feed(&acquisition_feed(), FEED_URL).unwrap();
    let mimes: Vec<&str> = feed.books[0]
        .acquisitions
        .iter()
        .map(|link| link.mime_type.as_str())
        .collect();

    assert_eq!(
        mimes,
        [
            "application/epub+zip",
            "application/vnd.comicbook+zip",
            "application/pdf"
        ]
    );
}

#[test]
fn summary_falls_back_to_content() {
    let feed = parse_feed(&content_only_feed(), FEED_URL).unwrap();

    assert_eq!(feed.books[0].summary.as_deref(), Some("Only content here."));
}

#[test]
fn published_falls_back_to_updated() {
    let feed = parse_feed(&content_only_feed(), FEED_URL).unwrap();

    assert_eq!(
        feed.books[0].published.as_deref(),
        Some("2021-03-04T00:00:00+00:00")
    );
}

/// Review P2: quick-xml reports `<![CDATA[...]]>` as its own event, so a CDATA
/// summary used to be dropped and parse as `None`.
#[test]
fn cdata_summary_is_captured() {
    let feed = parse_feed(&cdata_feed(), FEED_URL).unwrap();

    assert_eq!(feed.books[0].summary.as_deref(), Some("Hello & <world>"));
}

/// Review P2: the same dropped event left a CDATA title as the empty string.
#[test]
fn cdata_title_is_captured() {
    let feed = parse_feed(&cdata_feed(), FEED_URL).unwrap();

    assert_eq!(feed.books[0].title, "Book Title");
}

/// Review P2: an Atom `<source>` describes the feed an entry was copied from,
/// so its title, id, category and links must not join the entry's own.
#[test]
fn source_block_does_not_overwrite_entry_fields() {
    let feed = parse_feed(&sourced_feed(), FEED_URL).unwrap();
    let book = &feed.books[0];

    assert_eq!(book.id, "urn:uuid:book-4");
    assert_eq!(book.title, "Aggregated Book");
    assert!(
        book.categories.is_empty(),
        "a source category must not join the entry's categories"
    );
    assert!(
        book.cover_href.is_none(),
        "a source link must not join the entry's links"
    );
}

#[test]
fn pagination_next_link_resolves() {
    let feed = parse_feed(&acquisition_feed(), FEED_URL).unwrap();

    assert_eq!(
        feed.next_href.as_deref(),
        Some("https://catalog.example.org/opds/page/2")
    );
}

#[test]
fn search_link_resolves() {
    let feed = parse_feed(&acquisition_feed(), FEED_URL).unwrap();

    assert_eq!(
        feed.search_href.as_deref(),
        Some("https://catalog.example.org/opds/opensearch.xml")
    );
}

#[rstest]
#[case("shelf/next.xml", "https://catalog.example.org/opds/shelf/next.xml")]
#[case("./here.xml", "https://catalog.example.org/opds/here.xml")]
#[case("../top.xml", "https://catalog.example.org/top.xml")]
#[case("/absolute.xml", "https://catalog.example.org/absolute.xml")]
#[case("?page=2", "https://catalog.example.org/opds/new?page=2")]
#[case("//mirror.example.org/x.xml", "https://mirror.example.org/x.xml")]
#[case("https://other.example.org/x.xml", "https://other.example.org/x.xml")]
fn relative_hrefs_resolve_against_the_feed_url(#[case] href: &str, #[case] expected: &str) {
    let feed = parse_feed(&navigation_feed_with_href(href), FEED_URL).unwrap();

    assert_eq!(feed.nav_entries[0].href, expected);
}

#[test]
fn opensearch_template_parses() {
    let template = parse_opensearch_template(opensearch_description()).unwrap();

    assert_eq!(
        template.url_template,
        "https://catalog.example.org/opds/search?q={searchTerms}&feed=books"
    );
}

#[test]
fn opensearch_description_without_an_atom_template_is_an_xml_error() {
    let description = r#"<?xml version="1.0"?>
<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/">
  <Url type="text/html" template="https://catalog.example.org/search?q={searchTerms}"/>
</OpenSearchDescription>"#;

    assert!(matches!(
        parse_opensearch_template(description),
        Err(OpdsError::Xml { .. })
    ));
}

#[rstest]
#[case("application/epub+zip", Some(BookFormat::Epub))]
#[case("application/epub+zip; charset=utf-8", Some(BookFormat::Epub))]
#[case("application/vnd.comicbook+zip", Some(BookFormat::Cbz))]
#[case("application/x-cbz", Some(BookFormat::Cbz))]
#[case("application/pdf", Some(BookFormat::Pdf))]
#[case("Application/PDF", Some(BookFormat::Pdf))]
#[case("application/x-mobipocket-ebook", None)]
#[case("", None)]
fn book_format_from_mime(#[case] mime: &str, #[case] expected: Option<BookFormat>) {
    assert_eq!(BookFormat::from_mime(mime), expected);
}

#[test]
fn book_format_priority_orders_epub_before_cbz_before_pdf() {
    assert!(BookFormat::Epub.priority() < BookFormat::Cbz.priority());
    assert!(BookFormat::Cbz.priority() < BookFormat::Pdf.priority());
}

#[rstest]
#[case(BookFormat::Epub, "epub")]
#[case(BookFormat::Cbz, "cbz")]
#[case(BookFormat::Pdf, "pdf")]
fn book_format_slug_names_the_format(#[case] format: BookFormat, #[case] expected: &str) {
    assert_eq!(format.slug(), expected);
}

#[test]
fn malformed_xml_is_an_xml_error() {
    assert!(matches!(
        parse_feed("<feed><entry></feed>", FEED_URL),
        Err(OpdsError::Xml { .. })
    ));
}

#[test]
fn a_document_that_is_not_an_atom_feed_is_an_xml_error() {
    assert!(matches!(
        parse_feed("<html><body>Not a catalog</body></html>", FEED_URL),
        Err(OpdsError::Xml { .. })
    ));
}

#[test]
fn a_truncated_feed_is_an_xml_error() {
    assert!(matches!(
        parse_feed("<feed><entry>", FEED_URL),
        Err(OpdsError::Xml { .. })
    ));
}

#[test]
fn an_empty_document_is_an_xml_error() {
    assert!(matches!(
        parse_feed("", FEED_URL),
        Err(OpdsError::Xml { .. })
    ));
}

#[test]
fn a_relative_feed_url_is_an_invalid_url_error() {
    assert!(matches!(
        parse_feed(&navigation_feed(), "/opds/new"),
        Err(OpdsError::InvalidUrl { .. })
    ));
}

#[rstest]
#[case(OpdsError::Unauthorized, "the OPDS server rejected the credentials")]
#[case(OpdsError::Forbidden, "the OPDS server denied access to the catalog")]
#[case(OpdsError::NotFound, "the OPDS resource does not exist")]
#[case(OpdsError::ServiceUnavailable, "the OPDS server is unavailable")]
#[case(
    OpdsError::Http { detail: "connection refused".to_owned() },
    "the OPDS request failed: connection refused"
)]
#[case(
    OpdsError::Xml { detail: "unexpected EOF".to_owned() },
    "invalid OPDS XML: unexpected EOF"
)]
#[case(
    OpdsError::InvalidUrl { url: "not-a-url".to_owned() },
    "invalid OPDS URL: not-a-url"
)]
#[case(
    OpdsError::Json { detail: "expected value".to_owned() },
    "invalid OPDS JSON: expected value"
)]
#[case(
    OpdsError::Io(std::io::Error::other("disk full")),
    "OPDS storage failed: disk full"
)]
fn error_messages_are_sensible(#[case] error: OpdsError, #[case] expected: &str) {
    assert_eq!(error.to_string(), expected);
}

/// The name of the [`OpdsError`] variant `error` is, for `#[case]` tables that
/// compare classifications without a `PartialEq` on the error.
fn error_kind(error: &OpdsError) -> &'static str {
    match error {
        OpdsError::Http { .. } => "http",
        OpdsError::Unauthorized => "unauthorized",
        OpdsError::Forbidden => "forbidden",
        OpdsError::NotFound => "not found",
        OpdsError::ServiceUnavailable => "service unavailable",
        OpdsError::Xml { .. } => "xml",
        OpdsError::Io(_) => "io",
        OpdsError::InvalidUrl { .. } => "invalid url",
        OpdsError::Json { .. } => "json",
    }
}

/// A fresh directory under the system temporary directory for one named
/// test's files, emptied first so a rerun never inherits a stale one.
fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mbv-opds-{}-{name}", std::process::id()));
    let _removed = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the temp directory is created");
    dir
}

/// Removes one test's temp directory and everything in it.
fn remove_dir(dir: &std::path::Path) {
    std::fs::remove_dir_all(dir).expect("the temp directory is removed");
}
