//! The author a book groups under (change `add-opds-ebook-reader`, design D4):
//! the one rule the Audiobookshelf grouping and the Books tree share, so a
//! book's author row and its surname letter cannot disagree with the
//! audiobook's.
//!
//! The rule is the Audiobookshelf grouping's own: only the first-listed author
//! participates, its surname is the last title-cased whitespace token, and the
//! letter is that surname's first letter. A book that names no author groups
//! under one `Unknown author` row, whose empty sort key puts it in `#` at the
//! end of the bands.

use std::cmp::Ordering;

use mbv_audiobookshelf::{audiobook_author_sort_key, first_listed_author_sort_key};

/// The row a catalog's books without an author group under.
pub const UNKNOWN_AUTHOR: &str = "Unknown author";

/// One author a catalog's books group under: the name the author row paints
/// and the key the tree sorts and saves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorGroup {
    /// The row's label: the first-listed author's name, or
    /// [`UNKNOWN_AUTHOR`].
    pub name: String,
    /// The surname the tree sorts the row and reads its letter from, empty for
    /// the unknown-author row.
    pub sort_key: String,
}

impl Ord for AuthorGroup {
    /// Authors order by surname, and two authors of one surname by name, so the
    /// tree's rows and its bands agree with the audiobook list's order.
    fn cmp(&self, other: &Self) -> Ordering {
        self.sort_key
            .cmp(&other.sort_key)
            .then_with(|| self.name.cmp(&other.name))
    }
}

impl PartialOrd for AuthorGroup {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl AuthorGroup {
    /// The letter section the author row belongs to: the sort key's first
    /// letter, or `#` for the unknown-author row.
    #[must_use]
    pub fn letter(&self) -> char {
        match self.sort_key.chars().next() {
            Some(first) if first.is_ascii_alphabetic() => first.to_ascii_uppercase(),
            Some(_) | None => '#',
        }
    }
}

/// The author a book with `authors` groups under: the first-listed author, its
/// surname taken by the audiobook grouping's own rule. A book that names no
/// author — an empty list, or one whose entries are all blank — groups under
/// [`UNKNOWN_AUTHOR`].
#[must_use]
pub fn author_group(authors: &[String]) -> AuthorGroup {
    let Some(first) = first_named(authors) else {
        return AuthorGroup {
            name: UNKNOWN_AUTHOR.to_owned(),
            sort_key: String::new(),
        };
    };
    AuthorGroup {
        name: first.to_owned(),
        sort_key: first_listed_author_sort_key(first),
    }
}

/// The author credit a book paints when it belongs to more than one author: the
/// joined list the audiobook grouping displays, one `, ` between names.
#[must_use]
pub fn author_credit(authors: &[String]) -> Option<String> {
    let named: Vec<&str> = authors
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|author| !author.is_empty())
        .collect();
    (!named.is_empty()).then(|| named.join(", "))
}

/// The first author that names one: a trimmed, non-empty entry.
fn first_named(authors: &[String]) -> Option<&str> {
    authors
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .find(|author| !author.is_empty())
}

/// The surname key one author name sorts by: the audiobook grouping's rule,
/// which a caller outside the crate reads from here so no second copy of it
/// exists.
#[must_use]
pub fn author_surname(name: &str) -> String {
    audiobook_author_sort_key(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn author_group_takes_the_first_listed_author_and_its_surname() {
        let authors = vec!["Ursula K. Le Guin".to_owned(), "Someone Else".to_owned()];

        let group = author_group(&authors);

        assert_eq!(group.name, "Ursula K. Le Guin");
        assert_eq!(group.sort_key, "Guin");
        assert_eq!(group.letter(), 'G');
    }

    #[test]
    fn author_group_puts_a_book_with_no_author_under_unknown() {
        let group = author_group(&[" ".to_owned()]);

        assert_eq!(group.name, UNKNOWN_AUTHOR);
        assert_eq!(group.sort_key, String::new());
        assert_eq!(group.letter(), '#');
    }
}
