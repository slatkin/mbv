//! The GUI Library panel's one List layout (gui-library-first-layout design
//! D7): the three layouts a flat list offers, the lists that offer them, the
//! store keyed by the destination's stable identity, and the write the
//! layout-switch press runs. The store sits beside the sort store
//! (`GuiClientState::list_layouts`), because a layout is sticky per destination
//! and survives a restart through the launch file, and because it decides the
//! row image size and the Hero's artwork — core facts, not window interaction
//! state.

use mbv_config::TabIdentity;
use mbv_images::RowSize;

use super::tabs::GuiDestinationKind;
use super::{GuiLibraryCommand, log_ignored_library_command};
use crate::bridge::frame::summary::GuiSummaryMode;
use crate::gui_core::GuiCore;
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
pub enum GuiLayoutList {
    /// Home's section list.
    Home,
    /// A plain Emby library's flat All list, or a feed-view library's group
    /// tree, whose row art reads the same destination identity.
    Library(usize),
    /// A destination's Favourites list: every Favourites view offers a layout,
    /// keyed by the destination whose view it is.
    Favourites(GuiDestinationKind),
    /// The Shows destination's tree.
    ShowsTree,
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
            Self::Audiobooks(lib_idx) => Some(GuiDestinationKind::Audiobooks { lib_idx }),
            Self::Podcasts(lib_idx) => Some(GuiDestinationKind::Podcasts { lib_idx }),
            Self::Feeds => Some(GuiDestinationKind::Feeds),
            Self::ShowsTree | Self::MusicTree | Self::Search | Self::HeroBody | Self::Playlists => {
                None
            }
        }
    }
}

/// The layout a list offers before its destination's store is read (design
/// D7): `Some` on the flat lists the `gui-library-layouts` requirement names —
/// Home, a plain Emby library, Podcasts, Audiobooks, Feeds, and every
/// Favourites view — and `None` on the Music, Shows, and feed-view tree lists,
/// Search results, a Hero list band, and the Playlists screen. A feed-view
/// library's tree paints no layout switch (change
/// `homevideos-grouped-tree-view` design D7) but reads its stored layout, so
/// its rows request the art size that layout names.
#[must_use]
pub(crate) const fn offered_layout(list: GuiLayoutList) -> Option<GuiListLayout> {
    match list {
        GuiLayoutList::Home
        | GuiLayoutList::Library(_)
        | GuiLayoutList::Favourites(_)
        | GuiLayoutList::Audiobooks(_)
        | GuiLayoutList::Podcasts(_)
        | GuiLayoutList::Feeds => Some(GuiListLayout::Compact),
        GuiLayoutList::ShowsTree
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
        .and_then(|destination| super::launch::destinations::destination_identity(app, destination))
        .and_then(|identity| list_layout_stored(gui, &identity));
    Some(stored.unwrap_or(offered))
}

/// The row image size class a list paints (design D10): the class its List
/// layout asks of the rows it shows — the small thumb in Compact, the larger
/// row in Large, the 400 px tile in Thumbnails — and Compact for a list whose
/// destination holds no layout, so the rows in view request the size they
/// paint.
#[must_use]
pub(in crate::gui_core::gui_library) const fn painted_row_size(
    layout: Option<GuiListLayout>,
) -> RowSize {
    match layout {
        Some(GuiListLayout::Large) => RowSize::Large,
        Some(GuiListLayout::Thumbnails) => RowSize::Tile,
        Some(GuiListLayout::Compact) | None => RowSize::Compact,
    }
}

/// The List layout the summary panel's rows take (change
/// `library-summary-panel` design D5): the Thumbnails grid while the panel
/// paints its carousel, so a card asks for the Tile size its slot paints, and
/// none while it paints the vertical list, whose rows stay Compact. The panel's
/// row art (`row_art`) and its row fetches (`row_fetch_req`) both key the image
/// cache by this layout's size, so both read this one helper and a carousel
/// card's read always addresses the key its fetch writes.
#[must_use]
pub(crate) const fn summary_row_layout(mode: GuiSummaryMode) -> Option<GuiListLayout> {
    match mode {
        GuiSummaryMode::Carousel => Some(GuiListLayout::Thumbnails),
        GuiSummaryMode::List => None,
    }
}

/// The layout the store holds for `identity` (design D7): the restore reads it
/// to leave a destination the session already laid out alone.
#[must_use]
pub(in crate::gui_core::gui_library) fn list_layout_stored(
    gui: &GuiClientState,
    identity: &TabIdentity,
) -> Option<GuiListLayout> {
    super::list_sort::stored_by_identity(&gui.list_layouts, identity)
}

/// The command a press on `list`'s layout switch runs (design D7): the list the
/// switch belongs to and the layout it chose. A list whose header paints no
/// switch resolves to nothing, so the act never names a layout for a
/// destination that stores none.
pub(in crate::gui_core::gui_library) fn layout_command(
    list: GuiLayoutList,
    layout: GuiListLayout,
) -> Option<GuiLibraryCommand> {
    offered_layout(list)?;
    Some(GuiLibraryCommand::ListLayout {
        target: list,
        layout,
    })
}

/// Apply one layout command over the `App` the GUI core owns (design D7): a
/// list that offers no layout is logged and ignored, and a list whose
/// destination identity does not resolve yet stores nothing; anything else
/// writes that destination's store and nothing else, so the destination's
/// sort, collections, pick, and rows stay as they were.
///
/// The write re-requests the rows in view at the new layout's size (design
/// D10): their ids stay, but their row cache keys change, so the waiting
/// requests the previous layout queued are dropped and the new size's requests
/// take their place. The window paints the loading state until they arrive.
pub(in crate::gui_core::gui_library) fn apply_list_layout(
    app: &mut App,
    gui: &mut GuiClientState,
    target: GuiLayoutList,
    layout: GuiListLayout,
) {
    if offered_layout(target).is_none() {
        log_ignored_library_command("listLayout", "the list offers no List layout");
        return;
    }
    match layout_target_identity(app, target) {
        Some(identity) => {
            install_list_layout(gui, identity, layout);
            app.drop_pending_row_fetches();
            super::rows_in_view::queue_in_view_row_fetches(app, gui);
        }
        None => log_ignored_library_command(
            "listLayout",
            "the destination's identity does not resolve yet",
        ),
    }
}

/// Install one destination's layout by its stable identity (design D7): the
/// entry is replaced in place, or pushed when the destination has none, so the
/// store keeps the order its destinations were first laid out in, as the sort
/// store does.
pub(in crate::gui_core::gui_library) fn install_list_layout(
    gui: &mut GuiClientState,
    identity: TabIdentity,
    layout: GuiListLayout,
) {
    super::list_sort::install_by_identity(&mut gui.list_layouts, identity, layout);
}

/// The stable identity `list`'s layout is keyed by (design D7): the
/// destination identity the launch surface resolves for the list's
/// destination, so a library keeps its layout across a restart and two
/// libraries of one kind keep their own.
fn layout_target_identity(app: &App, list: GuiLayoutList) -> Option<TabIdentity> {
    let destination = list.destination_kind()?;
    super::launch::destinations::destination_identity(app, destination)
}

impl GuiCore {
    /// Apply one layout command (design D7): the write the layout switch's
    /// press runs.
    pub(in crate::gui_core::gui_library) fn apply_gui_list_layout(
        &mut self,
        target: GuiLayoutList,
        layout: GuiListLayout,
    ) {
        apply_list_layout(&mut self.app, &mut self.gui, target, layout);
    }
}
