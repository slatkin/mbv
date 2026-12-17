//! The GUI Library's feed-group tree state (change `homevideos-grouped-tree-view`
//! design D5): the one category band a feed-view Emby library has open, the
//! rolling window its `Incoming` group covers, and the lazy load a user's open
//! starts.
//!
//! A feed-view library's list is a tree of category bands — `Incoming`,
//! `Favourites`, a spacer, and one band per non-empty root folder — and every
//! band loads only when the user opens it (design D5). A pass that paints the
//! destination therefore starts no group's fetch: it loads the library's root
//! folder listing and its folder counts, which the closed folder bands read,
//! and the open group's own target alone ([`super::emby::ensure_emby_feed_fetch`]).
//! The user's open is the one ask that clears a group's terminal failure mark,
//! so a group that failed last time retries on reopening while a repaint never
//! retries it.
//!
//! Every step is a free function over the `App` the GUI core owns and the GUI
//! Client's own state beside it, with the `GuiCore` entry as a one-line call
//! (design D4 of `add-gui-library-panel`).

use mbv_client_core::App;
use mbv_ui_model::feed::{FeedHomeVideoSelection, IncomingWindow};

use super::favourites;
use super::launch::destinations::destination_identity;
use super::request::GuiSectionRequest;
use super::tabs::GuiDestinationKind;
use crate::gui_core::gui_client_state::GuiClientState;

/// The `Incoming` band's row key (change `homevideos-grouped-tree-view`
/// design D2).
pub(in crate::gui_core::gui_library) const INCOMING_KEY: &str = "emby-feed-group:incoming";

/// The `Favourites` band's row key.
pub(in crate::gui_core::gui_library) const FAVOURITES_KEY: &str = "emby-feed-group:favourites";

/// The prefix every folder band's row key carries.
pub(in crate::gui_core::gui_library) const FOLDER_KEY_PREFIX: &str = "emby-feed-group:folder:";

/// The `Incoming` band's key in the GUI launch file.
const SAVED_INCOMING: &str = "incoming";

/// The `Favourites` band's key in the GUI launch file.
const SAVED_FAVOURITES: &str = "favourites";

/// The prefix every saved folder band's key carries.
const SAVED_FOLDER_PREFIX: &str = "folder:";

/// One top-level category band of a feed-view library's tree (change
/// `homevideos-grouped-tree-view` design D5): the library's whole recent
/// stream, its favourites, or one root folder's videos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiEmbyFeedGroup {
    /// The library-wide `Incoming` stream, narrowed by the rolling window.
    Incoming,
    /// The library's favourited videos.
    Favourites,
    /// One root folder's videos, by the folder's stable Service id.
    Folder(String),
}

impl GuiEmbyFeedGroup {
    /// The group the tree row key `key` names: `None` for every key that is no
    /// category band (the spacer, and a video row).
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            INCOMING_KEY => Some(Self::Incoming),
            FAVOURITES_KEY => Some(Self::Favourites),
            _ => key
                .strip_prefix(FOLDER_KEY_PREFIX)
                .filter(|id| !id.is_empty())
                .map(|id| Self::Folder(id.to_string())),
        }
    }

    /// The band's tree row key (change `homevideos-grouped-tree-view` design
    /// D2): the string the tree's open control names, so the open group and the
    /// band row it opens are one key.
    #[must_use]
    pub fn row_key(&self) -> String {
        match self {
            Self::Incoming => INCOMING_KEY.to_owned(),
            Self::Favourites => FAVOURITES_KEY.to_owned(),
            Self::Folder(id) => format!("{FOLDER_KEY_PREFIX}{id}"),
        }
    }

    /// The band's key in the GUI launch file (change
    /// `homevideos-grouped-tree-view` design D6): `incoming`, `favourites`, or
    /// `folder:{id}`, which a feed-view library's `EmbyFeed` entry holds as its
    /// one `group_ids` key. The launch file's key is not the tree's row key, so
    /// the saved file never depends on the tree's key grammar.
    #[must_use]
    pub fn saved_key(&self) -> String {
        match self {
            Self::Incoming => SAVED_INCOMING.to_owned(),
            Self::Favourites => SAVED_FAVOURITES.to_owned(),
            Self::Folder(id) => format!("{SAVED_FOLDER_PREFIX}{id}"),
        }
    }

    /// The feed cache target the band paints: the whole `All` list for
    /// `Incoming`, that folder's list for a folder band. `Favourites` reads the
    /// library's favourites store instead of a target, so it names none.
    #[must_use]
    pub fn target(&self) -> Option<FeedHomeVideoSelection> {
        match self {
            Self::Incoming => Some(FeedHomeVideoSelection::All),
            Self::Favourites => None,
            Self::Folder(id) => Some(FeedHomeVideoSelection::Folder(id.clone())),
        }
    }
}

/// The group `lib_idx` has open (change `homevideos-grouped-tree-view` design
/// D5): `None` while every group is closed, which is how the tree opens.
#[must_use]
pub(crate) fn open_group(gui: &GuiClientState, lib_idx: usize) -> Option<&GuiEmbyFeedGroup> {
    gui.emby_feed_open_groups.get(&lib_idx)?.as_ref()
}

/// The group a saved launch entry names (change `homevideos-grouped-tree-view`
/// design D6), migrating an entry an older build wrote: the dropdown this tree
/// replaced saved the library's checked root folders, `[raw_id]` when exactly
/// one folder was checked and nothing when `All` or several were, so a single
/// root folder this build still knows opens that folder and every other saved
/// set opens every group closed.
#[must_use]
pub(crate) fn saved_group(app: &App, lib_idx: usize, keys: &[String]) -> Option<GuiEmbyFeedGroup> {
    let [key] = keys else {
        // An empty set was the old `All`, and a set of two or more was the old
        // multi-folder check: both open no group.
        return None;
    };
    match key.as_str() {
        SAVED_INCOMING => Some(GuiEmbyFeedGroup::Incoming),
        SAVED_FAVOURITES => Some(GuiEmbyFeedGroup::Favourites),
        // An entry written before this change holds the raw root folder id.
        saved => saved_folder(
            app,
            lib_idx,
            saved.strip_prefix(SAVED_FOLDER_PREFIX).unwrap_or(saved),
        ),
    }
}

/// The folder band `id` opens, or nothing when the library's landed root
/// listing no longer names it (design D6). A listing that has not landed names
/// nothing stale, so the saved folder stands, and the tree's own fetch gate
/// drops it if the listing later loses it.
fn saved_folder(app: &App, lib_idx: usize, id: &str) -> Option<GuiEmbyFeedGroup> {
    (!id.is_empty() && super::emby::emby_folder_known(app, lib_idx, id))
        .then(|| GuiEmbyFeedGroup::Folder(id.to_owned()))
}

/// Open `group` in `lib_idx`'s tree, or close every group (change
/// `homevideos-grouped-tree-view` design D5): the user's own open, from the
/// tree's open control. The write is the one ask that clears the opened
/// group's terminal failure mark, so a group whose fetch failed retries here
/// and never on a repaint, and it then runs the destination's load pass, which
/// starts the group's own target when the cache holds no list for it.
pub(crate) fn open_emby_feed_group(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    group: Option<GuiEmbyFeedGroup>,
) {
    // Closing every group ends the previous group's in-flight interest: the
    // queue names targets to refetch, and no band paints a closed group.
    gui.emby_feed_refresh_targets.remove(&lib_idx);
    if let Some(target) = group.as_ref().and_then(GuiEmbyFeedGroup::target) {
        clear_feed_claim_failure(gui, lib_idx, &target);
    }
    let favourites_open = matches!(group, Some(GuiEmbyFeedGroup::Favourites));
    gui.emby_feed_open_groups.insert(lib_idx, group);
    if favourites_open {
        // The favourites store keeps no failure mark, so the user's open is
        // what retries its list, as the Favourites view's own open does
        // (`favourites::refetch_open_favourites`).
        favourites::refetch_favourites(app, gui, lib_idx);
        return;
    }
    super::emby::ensure_emby_feed_fetch(app, gui, lib_idx);
}

/// Refetch `lib_idx`'s open group in place, keeping the rows it paints
/// (change `homevideos-grouped-tree-view` design D5): the header's Refresh
/// action for a feed-view library. `Incoming` and a folder band queue their own
/// target — a refresh refetches a cached list, which a paint would skip — and a
/// closed tree refreshes the library's root folder listing and its folder
/// counts without fetching any group's videos.
pub(crate) fn refresh_open_feed_group(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    let Some(group) = open_group(gui, lib_idx).cloned() else {
        // Every group is closed, so no group's videos paint: the refresh
        // reloads the listing and counts the closed bands read, and refreshes
        // favourites so the Favourites band shows or hides with them.
        app.refresh_lib(lib_idx);
        favourites::refetch_favourites(app, gui, lib_idx);
        return;
    };
    let Some(target) = group.target() else {
        favourites::refetch_favourites(app, gui, lib_idx);
        return;
    };
    gui.emby_feed_refresh_targets
        .insert(lib_idx, target.clone());
    clear_feed_claim_failure(gui, lib_idx, &target);
    super::emby::ensure_emby_feed_fetch(app, gui, lib_idx);
}

/// Clear `target`'s terminal failure mark beside `lib_idx`'s claim (change
/// `homevideos-grouped-tree-view` design D5): a user's open or Refresh is the
/// one retry, so the load pass starts the target again.
fn clear_feed_claim_failure(
    gui: &mut GuiClientState,
    lib_idx: usize,
    target: &FeedHomeVideoSelection,
) {
    if let Some(claim) = gui.feed_claim_mut(lib_idx) {
        claim.failed.remove(target);
    }
}

/// The rolling window `lib_idx`'s `Incoming` band covers (design D3), read from
/// the summary panel's shared per-destination window table (change
/// `library-summary-panel` design D6).
pub(in crate::gui_core::gui_library) fn incoming_window(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> IncomingWindow {
    destination_identity(app, GuiDestinationKind::Library { lib_idx })
        .map_or_else(IncomingWindow::default, |identity| {
            gui.incoming_window(&identity)
        })
}

/// Store `lib_idx`'s `Incoming` window by its destination identity, in the
/// summary panel's shared per-destination window table.
pub(in crate::gui_core::gui_library) fn set_incoming_window(
    app: &App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    window: IncomingWindow,
) {
    if let Some(identity) = destination_identity(app, GuiDestinationKind::Library { lib_idx }) {
        gui.set_incoming_window(identity, window);
    }
}

/// Start `lib_idx`'s favourites fetch when the store holds no landed list
/// (change `homevideos-grouped-tree-view` design D5): a pass that paints the
/// destination loads the open group's list alone, and a landed list is what the
/// Favourites band paints.
pub(crate) fn ensure_favourites_loaded(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    let landed = app.emby_library_id(lib_idx).is_some_and(|library_id| {
        matches!(
            gui.favourites.get(library_id),
            Some(GuiSectionRequest::Landed(_))
        )
    });
    if !landed {
        favourites::refetch_favourites(app, gui, lib_idx);
    }
}
