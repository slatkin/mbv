//! The GUI Library panel's one List layout (gui-library-first-layout design
//! D7): the three layouts a flat list offers, the lists that offer them, and
//! the store keyed by the destination's stable identity. The store sits beside
//! the sort store (`GuiClientState::list_layouts`), because a layout is sticky
//! per destination and survives a restart through the launch file, and because
//! it decides the row image size and the Hero's artwork — core facts, not
//! window interaction state.

use mbv_config::TabIdentity;

use super::tabs::GuiDestinationKind;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// The List layout of one flat GUI Library list (design D7): the shape its rows
/// paint in. Compact list is the default, so a list whose destination holds no
/// layout paints today's rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuiListLayout {
    /// The rows every flat list paints today: the current row height and the
    /// small thumb, with the Fact columns the measured width holds.
    #[default]
    Compact,
    /// Taller rows with a larger thumb in the item's shape and one line of the
    /// item's description under the title.
    Large,
    /// A grid of tiles: each item's art in its shape, with its title beneath.
    Thumbnails,
}

/// One list whose header carries the layout fact (design D7): every list the
/// `gui-library-layouts` requirement names, so that requirement's placement
/// rule is one exhaustive match here. The variants that offer a layout carry
/// the facts their destination identity resolves through; the variants that
/// offer none carry nothing to key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GuiLayoutList {
    /// Home's section list.
    Home,
    /// A plain Emby library's flat All list, in the plain mode and in the
    /// feed-group mode, which share their destination's identity.
    Library(usize),
    /// A destination's Favourites list: every Favourites view offers a layout,
    /// keyed by the destination whose view it is.
    Favourites(GuiDestinationKind),
    /// The Shows destination's flat New list.
    ShowsNew(usize),
    /// The Shows destination's All series tree.
    ShowsTree,
    /// The Shows destination's Upcoming list.
    ShowsUpcoming,
    /// The Audiobooks book list.
    Audiobooks(usize),
    /// The Podcasts episode list.
    Podcasts(usize),
    /// The Feeds entry list.
    Feeds,
    /// The Music destination's artist and album tree.
    MusicTree,
    /// The Search screen's results.
    Search,
    /// A Hero's list band: the body list a Hero paints under its facts.
    HeroBody,
    /// The Playlists screen's tree.
    Playlists,
}

impl GuiLayoutList {
    /// The destination whose stable identity keys the list's layout (design
    /// D7): a list that offers no layout keys nothing.
    #[must_use]
    const fn destination_kind(self) -> Option<GuiDestinationKind> {
        match self {
            Self::Home => Some(GuiDestinationKind::Home),
            Self::Library(lib_idx) => Some(GuiDestinationKind::Library { lib_idx }),
            Self::Favourites(destination) => Some(destination),
            Self::ShowsNew(lib_idx) => Some(GuiDestinationKind::Shows { lib_idx }),
            Self::Audiobooks(lib_idx) => Some(GuiDestinationKind::Audiobooks { lib_idx }),
            Self::Podcasts(lib_idx) => Some(GuiDestinationKind::Podcasts { lib_idx }),
            Self::Feeds => Some(GuiDestinationKind::Feeds),
            Self::ShowsTree
            | Self::ShowsUpcoming
            | Self::MusicTree
            | Self::Search
            | Self::HeroBody
            | Self::Playlists => None,
        }
    }
}

/// The layout a list offers before its destination's store is read (design
/// D7): `Some` on the flat lists the `gui-library-layouts` requirement names —
/// Home, a plain Emby library and an Emby library in feed-group mode, Podcasts,
/// Audiobooks, Feeds, the Shows New view, and every Favourites view — and
/// `None` on the Music and Shows tree lists, the Shows Upcoming view, Search
/// results, a Hero list band, and the Playlists screen.
#[must_use]
pub(crate) const fn offered_layout(list: GuiLayoutList) -> Option<GuiListLayout> {
    match list {
        GuiLayoutList::Home
        | GuiLayoutList::Library(_)
        | GuiLayoutList::Favourites(_)
        | GuiLayoutList::ShowsNew(_)
        | GuiLayoutList::Audiobooks(_)
        | GuiLayoutList::Podcasts(_)
        | GuiLayoutList::Feeds => Some(GuiListLayout::Compact),
        GuiLayoutList::ShowsTree
        | GuiLayoutList::ShowsUpcoming
        | GuiLayoutList::MusicTree
        | GuiLayoutList::Search
        | GuiLayoutList::HeroBody
        | GuiLayoutList::Playlists => None,
    }
}

/// The layout `list` paints (design D7): the layout its destination's store
/// holds, else Compact, and `None` on a list that offers no layout. A
/// destination whose identity does not resolve yet reads Compact, as the sort
/// store's read does, so a list minted before the catalog lands still carries
/// a layout.
#[must_use]
pub(crate) fn list_layout(
    app: &App,
    gui: &GuiClientState,
    list: GuiLayoutList,
) -> Option<GuiListLayout> {
    let offered = offered_layout(list)?;
    let stored = list
        .destination_kind()
        .and_then(|destination| super::launch::destination_identity(app, destination))
        .and_then(|identity| list_layout_stored(gui, &identity));
    Some(stored.unwrap_or(offered))
}

/// The layout the store holds for `identity` (design D7): the restore reads it
/// to leave a destination the session already laid out alone.
#[must_use]
pub(in crate::gui_core::gui_library) fn list_layout_stored(
    gui: &GuiClientState,
    identity: &TabIdentity,
) -> Option<GuiListLayout> {
    gui.list_layouts
        .iter()
        .find(|(stored, _)| stored == identity)
        .map(|(_, layout)| *layout)
}
