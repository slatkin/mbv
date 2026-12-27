//! Contract tests for the walk from a catalog's root feed to the feed holding
//! the whole catalog: the feed that ends it, the navigation entries it follows,
//! and the feed that names no book feed. Every fixture is synthetic Atom: no
//! test reaches a server.

use mbv_opds::books_feed::{AllBooksStep, all_books_step};
use mbv_opds::{OpdsFeed, parse_feed};
use rstest::rstest;

use super::{FEED_URL, acquisition_feed, atom, navigation_feed};

/// A navigation feed whose navigation entries are `entries`, in document order.
fn nav_feed(entries: &str) -> OpdsFeed {
    parse_feed(&atom(entries), FEED_URL).expect("the navigation feed parses")
}

/// One synthetic Atom navigation entry titled `title`, linking to `href`.
fn nav_entry(title: &str, href: &str) -> String {
    format!(
        r#"  <entry>
    <title>{title}</title>
    <link rel="subsection" type="application/atom+xml;profile=opds-catalog" href="{href}"/>
  </entry>
"#
    )
}

#[test]
fn a_feed_holding_books_stops_the_walk() {
    let feed = parse_feed(&acquisition_feed(), FEED_URL).expect("the acquisition feed parses");

    assert_eq!(all_books_step(&feed), Some(AllBooksStep::Here));
}

#[rstest]
#[case::cwa_alphabetical_books(
    &[("Hot Books", "/opds/hot"), ("Alphabetical Books", "/opds/books"), ("Authors", "/opds/author")],
    "https://catalog.example.org/opds/books",
)]
#[case::localized_calibre_web_books_href(
    &[("Neu", "/opds/new"), ("Bücher alphabetisch", "/opds/books"), ("Autoren", "/opds/author")],
    "https://catalog.example.org/opds/books",
)]
#[case::plain_books_title(
    &[("New", "new"), ("Books", "catalog-index"), ("Authors", "authors")],
    "https://catalog.example.org/opds/catalog-index",
)]
#[case::letter_index_all_title(
    &[("A", "books/letter/0A"), ("All", "books/all"), ("B", "books/letter/0B")],
    "https://catalog.example.org/opds/books/all",
)]
#[case::complete_list_00_suffix(
    &[("0", "books/letter/00"), ("A", "books/letter/0A")],
    "https://catalog.example.org/opds/books/letter/00",
)]
fn a_navigation_feed_follows_its_whole_catalog_or_book_index(
    #[case] entries: &[(&str, &str)],
    #[case] expected: &str,
) {
    let body: String = entries
        .iter()
        .map(|(title, href)| nav_entry(title, href))
        .collect();
    let feed = nav_feed(&body);

    assert_eq!(
        all_books_step(&feed),
        Some(AllBooksStep::Follow(expected.to_owned()))
    );
}

#[test]
fn a_feed_naming_no_book_feed_gives_up() {
    let feed = parse_feed(&navigation_feed(), FEED_URL).expect("the navigation feed parses");

    assert_eq!(all_books_step(&feed), None);
}
