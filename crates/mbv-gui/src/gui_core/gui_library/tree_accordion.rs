//! One accordion section type for the letter-group trees (change
//! `share-tree-accordion-and-view-modes` design D1, D2, D3): the Shows and
//! Movies trees open, close, save, and paint the same three-letter section, and
//! they differ only in the prefix of the row ids they mint. The marker type
//! carries that prefix, so a Shows resolver can never read a row id a Movies
//! tree minted, and the trees can never drift apart.

use std::collections::HashMap;
use std::marker::PhantomData;

use super::letter_group::GuiLetterGroup;
use crate::bridge::frame::list::{
    GuiListRowFrame, GuiMetaSegmentFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowRole,
};

/// One letter-group tree's sections (design D1): the marker names the tree and
/// carries the prefix its section row ids mint. The `Clone + Copy` bound lets a
/// section and its store derive their impls without bounding the marker again.
pub trait AccordionTree: Clone + Copy {
    /// The prefix the tree's section row ids carry.
    const SECTION_PREFIX: &'static str;
}

/// The Shows tree's sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShowsTree;

impl AccordionTree for ShowsTree {
    const SECTION_PREFIX: &'static str = "shows-section:";
}

/// The Movies tree's sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoviesTree;

impl AccordionTree for MoviesTree {
    const SECTION_PREFIX: &'static str = "movies-section:";
}

/// The Books tree's sections (change `add-opds-ebook-reader`, design D4): its
/// letter bands group the catalog's authors the way the Shows and Movies bands
/// group their series and films.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BooksTree;

impl AccordionTree for BooksTree {
    const SECTION_PREFIX: &'static str = "books-section:";
}

/// One three-letter group (`A-C`..`Y-Z`) or `#` of the tree `T` holds (design
/// D1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuiTreeSection<T: AccordionTree> {
    group: GuiLetterGroup,
    tree: PhantomData<T>,
}

impl<T: AccordionTree> GuiTreeSection<T> {
    /// The section that holds `group`.
    #[must_use]
    pub const fn new(group: GuiLetterGroup) -> Self {
        Self {
            group,
            tree: PhantomData,
        }
    }

    /// The stable name the launch file saves.
    #[must_use]
    pub fn key(self) -> String {
        self.group.key().to_owned()
    }

    /// The section a saved name names, `None` for any other text. Older
    /// single-letter keys (`letter-A`..`letter-Z`, `letter-#`) migrate to their
    /// containing three-letter group, and the categories the summary panel
    /// paints name no tree section.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        GuiLetterGroup::from_key(key).map(Self::new)
    }

    /// The section row's own key.
    #[must_use]
    pub fn row_id(self) -> String {
        format!("{}{}", T::SECTION_PREFIX, self.group.key())
    }

    /// The section a row key names, `None` for a row that is no section and for
    /// a row the other tree minted.
    #[must_use]
    pub fn from_row_id(row: &str) -> Option<Self> {
        Self::from_key(row.strip_prefix(T::SECTION_PREFIX)?)
    }

    /// The title the section row paints.
    #[must_use]
    pub fn title(self) -> String {
        self.group.title().to_owned()
    }
}

/// The section each library's tree of the marker `T` holds open (design D2):
/// one entry per library the session reported on, `None` once the user closed
/// every section. A library with no entry shows every section closed, which is
/// how the tree opens.
///
/// `Default` is hand-written: a derived one would bound the marker on
/// `Default`, and a store defaults whatever tree it holds.
#[derive(Clone, Debug)]
pub struct GuiOpenSections<T: AccordionTree> {
    /// The open section of each library index.
    entries: HashMap<usize, Option<GuiTreeSection<T>>>,
}

impl<T: AccordionTree> Default for GuiOpenSections<T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }
}

impl<T: AccordionTree> GuiOpenSections<T> {
    /// The section the tree holds open for `lib_idx`, `None` while the library
    /// opens every section closed.
    #[must_use]
    pub fn open(&self, lib_idx: usize) -> Option<GuiTreeSection<T>> {
        self.entries.get(&lib_idx).copied().flatten()
    }

    /// Whether any library's tree holds a section open, so the save writes an
    /// entry and a store that holds none skips the walk.
    #[must_use]
    pub fn has_open(&self) -> bool {
        self.entries.values().any(Option::is_some)
    }

    /// Open `section` for `lib_idx`, or every section closed when it is `None`:
    /// what Find in Library installs.
    pub fn set(&mut self, lib_idx: usize, section: Option<GuiTreeSection<T>>) {
        self.entries.insert(lib_idx, section);
    }

    /// Record the section the tree reported open through `key`: the one
    /// `OpenCollection` handler. A key naming no section row, or no key at all,
    /// reports every section closed.
    pub fn report(&mut self, lib_idx: usize, key: Option<&GuiRowKey>) {
        let section = key.and_then(|key| GuiTreeSection::from_row_id(key.as_str()));
        self.entries.insert(lib_idx, section);
    }

    /// Install `section` for `lib_idx` unless the session already holds one: the
    /// launch restore, where the user's own choice wins.
    pub fn seed(&mut self, lib_idx: usize, section: Option<GuiTreeSection<T>>) {
        self.entries.entry(lib_idx).or_insert(section);
    }

    /// Close every library's tree: Reset UI State.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// One top-level band of a letter-group tree (design D3): it opens and closes
/// and nothing else, carrying its trailing count.
#[must_use]
pub fn band_row<T: AccordionTree>(
    section: GuiTreeSection<T>,
    trailing: Option<GuiMetaSegmentFrame>,
) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(section.row_id()),
        role: GuiRowRole::Collection,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: section.title(),
            subtitle: None,
            facts: Vec::new(),
            trailing,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: true,
        letter_group: true,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: super::command::group_actions(),
            toggle: true,
        },
    }
}

#[cfg(test)]
mod tests;
