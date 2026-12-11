//! The GUI Library's destination-neutral single-choice view (emby-favourites
//! design D5): All or Favourites for a plain Emby destination. This is a view of
//! what the destination shows, not a collection set or filter, so it has its
//! own type, command, core state, and frame field. A Shows destination has no
//! view: its tree holds its sections.

use crate::gui_core::gui_client_state::GuiClientState;

use super::tabs::GuiDestinationKind;

/// The Emby destination's one active view (design D5): exactly one entry is
/// active. All is the default and is the destination's own list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuiLibraryView {
    /// The destination's own list: the library's flat list.
    #[default]
    All,
    /// The library's favourite items (design D5). The choice does not
    /// survive a restart.
    Favourites,
}

impl GuiLibraryView {
    /// The choices `destination` offers, in the order the dropdown paints
    /// them (design D5): every non-music Emby library offers All and
    /// Favourites. A Shows destination paints no view dropdown, and a Grouped
    /// Music destination is excluded from favourites everywhere (design D11).
    #[must_use]
    pub fn choices(destination: GuiDestinationKind) -> &'static [Self] {
        match destination {
            GuiDestinationKind::Library { .. } => &[Self::All, Self::Favourites],
            _ => &[],
        }
    }

    /// The frame key the dropdown row press sends.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Favourites => "favourites",
        }
    }

    /// The label the trigger and the dropdown row paint.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Favourites => "Favourites",
        }
    }

    /// The view a frame key names, or `None` for a stale key.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "all" => Some(Self::All),
            "favourites" => Some(Self::Favourites),
            _ => None,
        }
    }
}

/// The stored view of one library (design D5): a library with no stored
/// choice shows All, the default. It reads only the core's library-view
/// store, so it is a core function the projection, the row art, and the
/// launch reach through the `App` they hold.
pub(crate) fn library_view(gui: &GuiClientState, lib_idx: usize) -> GuiLibraryView {
    gui.library_views.get(&lib_idx).copied().unwrap_or_default()
}

impl GuiLibraryView {
    /// Whether the view is the Favourites view (design D5).
    #[must_use]
    pub const fn is_favourites_view(self) -> bool {
        matches!(self, Self::Favourites)
    }
}

/// Whether `lib_idx`'s destination paints a favourites view (emby-favourites
/// design D5, D6, D9): the one predicate every step that forks on the active
/// view reads, so the Music, Shows, and plain Emby destinations answer it the
/// same way.
#[must_use]
pub(crate) fn paints_favourites(gui: &GuiClientState, lib_idx: usize) -> bool {
    library_view(gui, lib_idx).is_favourites_view()
}
