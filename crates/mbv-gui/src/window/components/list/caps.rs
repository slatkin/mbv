//! The capabilities one list level turns on (design D2, D3): a level names only
//! the mechanics it paints, and the empty set is the default.
//!
//! A capability is LIST BASE's switch, not level behaviour: the level supplies
//! the data and the base paints the mechanic once. `ActiveRow` is the row the
//! playhead is on, `Letters` is LIBRARY LIST's letter headings and A to Z rail,
//! and `Header` is the list's header BAR.
//!
//! The drag reorder (design D9) is no capability: it is declared at the one
//! decision point that can arm it — the level's row build takes its sink
//! ([`super::viewport::use_list_rows`]) — so a list that reorders always carries
//! its rows' drag boxes, and no separate flag can disagree with them.

/// One mechanic a list level turns on (design D2, D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListCap {
    /// One row is the active row the playhead is on.
    ActiveRow,
    /// The list paints its letter headings and its A to Z rail.
    Letters,
    /// The list paints its header BAR.
    Header,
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
