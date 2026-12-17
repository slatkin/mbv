//! The GUI Library's feed-group tree state (change `homevideos-grouped-tree-view`
//! design D5; change `library-summary-panel` design D4): the one root folder
//! band a feed-view Emby library has open, and the lazy load a user's open
//! starts.
//!
//! A feed-view library's tree is one band per non-empty root folder, and every
//! band loads only when the user opens it (design D5). A pass that paints the
//! destination therefore starts no folder's video fetch: it loads the library's
//! `All` list and its favourites for the summary panel's `Recent` and
//! `Favourites` tabs, the root folder listing and its folder counts, which the
//! closed folder bands read, and the open group's own target alone
//! ([`super::emby::ensure_emby_feed_fetch`]). The user's open is the one ask
//! that clears a group's terminal failure mark, so a group that failed last time
//! retries on reopening while a repaint never retries it.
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

/// The prefix every folder band's row key carries.
pub(in crate::gui_core::gui_library) const FOLDER_KEY_PREFIX: &str = "emby-feed-group:folder:";

/// The `Incoming` band's key in the GUI launch file: a band the summary panel
/// paints now, which restores every band closed (change `library-summary-panel`
/// design D6).
const SAVED_INCOMING: &str = "incoming";

/// The `Favourites` band's key in the GUI launch file, which restores every
/// band closed for the same reason.
const SAVED_FAVOURITES: &str = "favourites";

/// The prefix every saved folder band's key carries.
const SAVED_FOLDER_PREFIX: &str = "folder:";

/// One top-level category band of a feed-view library's tree (change
/// `homevideos-grouped-tree-view` design D5; change `library-summary-panel`
/// design D4): one root folder's videos. The library's recent and favourite
/// videos paint in the summary panel above the tree, not as bands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiEmbyFeedGroup {
    /// One root folder's videos, by the folder's stable Service id.
    Folder(String),
}

impl GuiEmbyFeedGroup {
    /// The group the tree row key `key` names: `None` for every key that is no
    /// category band (a video row).
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        key.strip_prefix(FOLDER_KEY_PREFIX)
            .filter(|id| !id.is_empty())
            .map(|id| Self::Folder(id.to_string()))
    }

    /// The band's tree row key (change `homevideos-grouped-tree-view` design
    /// D2): the string the tree's open control names, so the open group and the
    /// band row it opens are one key.
    #[must_use]
    pub fn row_key(&self) -> String {
        match self {
            Self::Folder(id) => format!("{FOLDER_KEY_PREFIX}{id}"),
        }
    }

    /// The band's key in the GUI launch file (change
    /// `homevideos-grouped-tree-view` design D6): `folder:{id}`, which a
    /// feed-view library's `EmbyFeed` entry holds as its one `group_ids` key.
    /// The launch file's key is not the tree's row key, so the saved file never
    /// depends on the tree's key grammar.
    #[must_use]
    pub fn saved_key(&self) -> String {
        match self {
            Self::Folder(id) => format!("{SAVED_FOLDER_PREFIX}{id}"),
        }
    }

    /// The feed cache target the band paints: that folder's list.
    #[must_use]
    pub fn target(&self) -> FeedHomeVideoSelection {
        match self {
            Self::Folder(id) => FeedHomeVideoSelection::Folder(id.clone()),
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
/// set opens every group closed. An entry naming `incoming` or `favourites`
/// names a band the summary panel paints now, so it opens no band either
/// (change `library-summary-panel` design D6).
#[must_use]
pub(crate) fn saved_group(app: &App, lib_idx: usize, keys: &[String]) -> Option<GuiEmbyFeedGroup> {
    let [key] = keys else {
        // An empty set was the old `All`, and a set of two or more was the old
        // multi-folder check: both open no group.
        return None;
    };
    match key.as_str() {
        SAVED_INCOMING | SAVED_FAVOURITES => None,
        // An entry written before this tree holds the raw root folder id.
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
    if let Some(target) = group.as_ref().map(GuiEmbyFeedGroup::target) {
        clear_feed_claim_failure(gui, lib_idx, &target);
    }
    gui.emby_feed_open_groups.insert(lib_idx, group);
    super::emby::ensure_emby_feed_fetch(app, gui, lib_idx);
}

/// Refetch `lib_idx`'s lists (change `homevideos-grouped-tree-view` design D5;
/// change `library-summary-panel` design D4): the header's Refresh action for a
/// feed-view library. The summary panel's `Recent` and `Favourites` tabs always
/// paint, so their lists are refetched whether or not a folder band is open, and
/// so are the root folder listing and its counts the closed bands read. That
/// reload empties the feed cache through the core's own rule, so the queued
/// lists wait for it to land ([`super::emby::ensure_emby_feed_fetch`] starts no
/// target while it is out) and each then refetches once, in place: a fetch
/// started before the wipe would be discarded unused and asked for again. The
/// open folder band's own list joins them (design D4), and a closed folder's
/// list stays unloaded until its band opens. The load pass starts the queued
/// targets one at a time.
pub(crate) fn refresh_open_feed_group(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    app.refresh_lib(lib_idx);
    favourites::refetch_favourites(app, gui, lib_idx);
    let mut targets = vec![FeedHomeVideoSelection::All];
    if let Some(target) = open_group(gui, lib_idx).map(GuiEmbyFeedGroup::target) {
        targets.push(target);
    }
    for target in &targets {
        clear_feed_claim_failure(gui, lib_idx, target);
    }
    gui.emby_feed_refresh_targets.insert(lib_idx, targets);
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

/// The rolling window `lib_idx`'s summary `Recent` tab covers (design D3, D4),
/// read from the summary panel's shared per-destination window table (change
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

/// Start `lib_idx`'s favourites fetch when the store holds no landed list
/// (change `homevideos-grouped-tree-view` design D5; change
/// `library-summary-panel` design D4): the summary panel's `Favourites` tab
/// paints the library's favourites list, so an open loads it whether or not a
/// band is open. `true` while the store held no landed list, so the load pass's
/// step ends on the fetch it started (design D3).
pub(crate) fn ensure_favourites_loaded(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
) -> bool {
    let landed = app.emby_library_id(lib_idx).is_some_and(|library_id| {
        matches!(
            gui.favourites.get(library_id),
            Some(GuiSectionRequest::Landed(_))
        )
    });
    if landed {
        return false;
    }
    favourites::refetch_favourites(app, gui, lib_idx);
    true
}
