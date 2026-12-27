//! The walk from a catalog's root feed to the feed that holds the whole
//! catalog: one pure decision here, which the caller drives, bounded, over the
//! client.
//!
//! A book catalog's root feed is often navigation only, so the feed holding
//! every book sits one or more hops away. [`all_books_step`] answers what the
//! feed on display means for that walk, and [`ALL_BOOKS_HOPS`] bounds how many
//! navigation feeds the walk may fetch before it gives up.

use crate::OpdsFeed;

/// The most navigation feeds the walk may fetch before it gives up.
///
/// A catalog needs one hop to its book index and a second to a complete list
/// behind a letter index, so three leaves room for a catalog that names its
/// complete list once more.
pub const ALL_BOOKS_HOPS: usize = 3;

/// The titles that name the whole catalog, trimmed and lowercased.
const WHOLE_CATALOG_TITLES: &[&str] = &["all", "all books", "all titles", "everything"];

/// The titles that name a book index, trimmed and lowercased.
///
/// `Calibre-Web` and `Calibre-Web-Automated` title their `/opds/books` root
/// entry `Alphabetical Books`.
const BOOK_INDEX_TITLES: &[&str] = &["books", "alphabetical books", "titles", "catalog"];

/// The href path suffix `Calibre-Web` gives its complete book list:
/// `/opds/books/letter/00`.
const COMPLETE_LIST_SUFFIX: &str = "/00";

/// The href path suffix `Calibre-Web` gives its alphabetical book index:
/// `/opds/books`, used regardless of the server's display locale.
const BOOK_INDEX_SUFFIX: &str = "/books";

/// What the walk to the feed holding the whole catalog does next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AllBooksStep {
    /// The feed on display holds books: the walk stops here.
    Here,
    /// The feed on display names a catalog to look at: the walk fetches this
    /// href next.
    Follow(String),
}

/// Decides what the walk to the feed holding the whole catalog does next.
///
/// The rules apply in this order, and the first one that matches decides:
///
/// 1. A feed holding books is the whole catalog, so the walk stops:
///    [`AllBooksStep::Here`].
/// 2. The first navigation entry titled `All`, `All books`, `All titles` or
///    `Everything` is followed: those catalogs name the whole catalog
///    explicitly.
/// 3. The first navigation entry whose path ends in `/00` is followed:
///    `Calibre-Web` publishes its complete list at `/opds/books/letter/00`,
///    whatever title or locale it gives that entry.
/// 4. The first navigation entry titled `Books`, `Alphabetical Books`,
///    `Titles` or `Catalog` is followed: it names the book index the walk is
///    looking for.
/// 5. The first navigation entry whose path ends in `/books` is followed:
///    `Calibre-Web` publishes its alphabetical book index at `/opds/books`,
///    even when its title is localized.
/// 6. Otherwise `None`: the feed names no link to a book feed, so the
///    destination reports the standard failure instead of guessing.
///
/// Titles are compared trimmed and ignoring case, so a catalog's padding and
/// capitalization never decide the match.
#[must_use]
pub fn all_books_step(feed: &OpdsFeed) -> Option<AllBooksStep> {
    if !feed.books.is_empty() {
        return Some(AllBooksStep::Here);
    }
    let href = href_titled(feed, WHOLE_CATALOG_TITLES)
        .or_else(|| href_with_path_suffix(feed, COMPLETE_LIST_SUFFIX))
        .or_else(|| href_titled(feed, BOOK_INDEX_TITLES))
        .or_else(|| href_with_path_suffix(feed, BOOK_INDEX_SUFFIX))?;
    Some(AllBooksStep::Follow(href.to_owned()))
}

/// The href of the first navigation entry whose title is one of `titles`.
fn href_titled<'a>(feed: &'a OpdsFeed, titles: &[&str]) -> Option<&'a str> {
    feed.nav_entries
        .iter()
        .find(|entry| titles.contains(&normalized_title(&entry.title).as_str()))
        .map(|entry| entry.href.as_str())
}

/// The href of the first navigation entry whose path ends with `suffix`,
/// ignoring any query, fragment, or trailing slash.
fn href_with_path_suffix<'a>(feed: &'a OpdsFeed, suffix: &str) -> Option<&'a str> {
    feed.nav_entries
        .iter()
        .find(|entry| href_path(&entry.href).ends_with(suffix))
        .map(|entry| entry.href.as_str())
}

/// The path portion of `href`, without any query, fragment, or trailing slash.
fn href_path(href: &str) -> &str {
    href.split(['?', '#'])
        .next()
        .unwrap_or(href)
        .trim_end_matches('/')
}

/// `title` trimmed and lowercased, so a catalog's padding and capitalization
/// do not decide a match.
fn normalized_title(title: &str) -> String {
    title.trim().to_lowercase()
}
