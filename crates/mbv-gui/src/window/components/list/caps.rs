//! The capabilities one list level turns on (design D2, D3, D7): a level names
//! only the mechanics it paints and takes, and the empty set is the default.
//!
//! A capability is a switch, not level behaviour: the level supplies the data
//! and the code that owns the mechanic applies it once. `ActiveRow` is the row
//! the playhead is on, `Letters` is LIBRARY LIST's letter headings and A to Z
//! rail, and `Header` is the list's header BAR — LIST BASE paints those three.
//! `Scroll`, `Filter`, and `Toggle` are the keys LIBRARY LIST's map takes: the
//! movement keys, the `/` field, and the Left and Right node keys. A list key a
//! painted list turns no capability on for is still that list's: the map answers
//! it and acts on nothing, so no key reaches the list the surface floats over.
//!
//! The drag reorder (design D9) is no capability: it is declared at the one
//! decision point that can arm it — the level's row build takes its sink
//! ([`super::viewport::use_list_rows`]) — so a list that reorders always carries
//! its rows' drag boxes, and no separate flag can disagree with them.

/// One mechanic a list level turns on (design D2, D3, D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListCap {
    /// One row is the active row the playhead is on.
    ActiveRow,
    /// The list paints its letter headings and its A to Z rail.
    Letters,
    /// The list paints its header BAR.
    Header,
    /// The list's movement keys move its painted rows (design D3).
    Scroll,
    /// The list arms its `/` filter field over its rows (design D4).
    Filter,
    /// The list's Left and Right keys open and close the node they name
    /// (design D4, D7).
    Toggle,
}

/// The capabilities a list enables (design D2, D3): the empty set paints only
/// the list's rows and its viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ListCaps(&'static [ListCap]);

impl ListCaps {
    /// The capabilities a level paints, named once as its own constant.
    #[must_use]
    pub const fn new(caps: &'static [ListCap]) -> Self {
        Self(caps)
    }

    /// Whether the level turned `cap` on.
    #[must_use]
    pub fn has(self, cap: ListCap) -> bool {
        self.0.contains(&cap)
    }
}
