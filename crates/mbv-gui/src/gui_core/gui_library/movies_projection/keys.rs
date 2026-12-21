//! The row identities and view-mode vocabulary of the Movies grouped tree
//! (change `movies-grouped-tree-view` design D2, D4): the top-level section
//! rows and the branch-scoped item rows, so a movie the summary panel lists
//! under Recent or Favourites and its letter group holds has one unique key per
//! place (change `library-summary-panel` design D4).

use super::super::tree_accordion::{GuiTreeSection, MoviesTree};

/// The choice id the header's `Grouped` / `Flat` switch carries (design D3):
/// the `Choose` act names it, and the core resolves its option keys.
pub const VIEW_MODE_CHOICE_ID: &str = "view-mode";

/// The option key that selects the grouped tree.
pub const VIEW_MODE_GROUPED: &str = "grouped";

/// The option key that selects the flat list.
pub const VIEW_MODE_FLAT: &str = "flat";

const RECENT_PREFIX: &str = "movies-recent:";
const FAVOURITE_PREFIX: &str = "movies-fav:";
const LETTER_PREFIX: &str = "movies-letter:";

/// The view mode a Movies destination paints: the grouped tree or the full
/// flat list. Absent saved modes open Grouped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuiMoviesViewMode {
    /// The grouped letter tree.
    #[default]
    Grouped,
    /// The full flat movie list.
    Flat,
}

impl GuiMoviesViewMode {
    /// The stable key saved in the launch file and carried by a switch option.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Grouped => VIEW_MODE_GROUPED,
            Self::Flat => VIEW_MODE_FLAT,
        }
    }

    /// The mode a switch option key names, `None` for any other text.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            VIEW_MODE_GROUPED => Some(Self::Grouped),
            VIEW_MODE_FLAT => Some(Self::Flat),
            _ => None,
        }
    }
}

/// A top-level row of the Movies grouped tree: one row for each three-letter
/// group (and `#`) that holds a movie. The Recent and Favourites categories
/// paint in the summary panel above the tree (change `library-summary-panel`
/// design D4). The section type is the one both letter-group trees share
/// (change `share-tree-accordion-and-view-modes` design D1).
pub type GuiMoviesSection = GuiTreeSection<MoviesTree>;

/// The row key of one movie in the summary panel's Recent tab.
#[must_use]
pub(crate) fn recent_row_id(item_id: &str) -> String {
    format!("{RECENT_PREFIX}{item_id}")
}

/// The row key of one movie in the summary panel's Favourites tab.
#[must_use]
pub(crate) fn favourite_row_id(item_id: &str) -> String {
    format!("{FAVOURITE_PREFIX}{item_id}")
}

/// The row key of one movie under its letter group.
#[must_use]
pub(crate) fn letter_row_id(item_id: &str) -> String {
    format!("{LETTER_PREFIX}{item_id}")
}

/// Whether `row` is a summary panel card's key (change `library-summary-panel`
/// design D7): the panel paints it above the tree and the tree never does.
#[must_use]
pub(crate) fn is_summary_row(row: &str) -> bool {
    row.starts_with(RECENT_PREFIX) || row.starts_with(FAVOURITE_PREFIX)
}

/// The item id a branch-scoped movie row key names, `None` for every other
/// row key: the bridge that keeps the Hero pick stable across Grouped and Flat
/// modes, the summary panel's tabs, and a band that no longer lists the movie
/// (design D6).
#[must_use]
pub(crate) fn movies_item_id(row: &str) -> Option<&str> {
    row.strip_prefix(RECENT_PREFIX)
        .or_else(|| row.strip_prefix(FAVOURITE_PREFIX))
        .or_else(|| row.strip_prefix(LETTER_PREFIX))
}
