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
//! Until group 4 builds the tree projection and group 5 removes the collection
//! dropdown, the vestigial dropdown derives its checked set from the open group
//! ([`collection_set`]) and maps a press back onto it ([`install_collection_set`]):
//! a dropdown press opens the folder it names, so one store answers both paths.
//!
//! Every step is a free function over the `App` the GUI core owns and the GUI
//! Client's own state beside it, with the `GuiCore` entry as a one-line call
//! (design D4 of `add-gui-library-panel`).

use std::borrow::Cow;

use mbv_client_core::App;
use mbv_ui_model::feed::FeedHomeVideoSelection;

use super::collection::GuiCollectionSet;
use super::favourites;
use super::request::GuiSectionRequest;
use crate::gui_core::gui_client_state::GuiClientState;

/// The `Incoming` band's row key (change `homevideos-grouped-tree-view`
/// design D2).
pub(in crate::gui_core::gui_library) const INCOMING_KEY: &str = "emby-feed-group:incoming";

/// The `Favourites` band's row key.
pub(in crate::gui_core::gui_library) const FAVOURITES_KEY: &str = "emby-feed-group:favourites";

/// The prefix every folder band's row key carries.
pub(in crate::gui_core::gui_library) const FOLDER_KEY_PREFIX: &str = "emby-feed-group:folder:";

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

/// Open `group` in `lib_idx`'s tree, or close every group (change
/// `homevideos-grouped-tree-view` design D5): the user's own open, from the
/// tree's open control and — until the dropdown goes — from its presses. The
/// write is the one ask that clears the opened group's terminal failure mark,
/// so a group whose fetch failed retries here and never on a repaint, and it
/// then runs the destination's load pass, which starts the group's own target
/// when the cache holds no list for it.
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
        // reloads the listing and counts the closed bands read.
        app.refresh_lib(lib_idx);
        return;
    };
    let Some(target) = group.target() else {
        favourites::refetch_favourites(app, gui, lib_idx);
        return;
    };
    gui.emby_feed_refresh_targets
        .insert(lib_idx, vec![target.clone()]);
    clear_feed_claim_failure(gui, lib_idx, &target);
    super::emby::ensure_emby_feed_fetch(app, gui, lib_idx);
}

/// Clear `target`'s terminal failure mark beside `lib_idx`'s claim (change
/// `homevideos-grouped-tree-view` design D5): a user's open or Refresh is the
/// one retry, so the load pass starts the target again.
pub(crate) fn clear_feed_claim_failure(
    gui: &mut GuiClientState,
    lib_idx: usize,
    target: &FeedHomeVideoSelection,
) {
    if let Some(claim) = gui
        .emby_libs
        .get_mut(&lib_idx)
        .and_then(|selection| selection.feed_claim.as_mut())
    {
        claim.failed.remove(target);
    }
}

/// The checked set the vestigial collection dropdown paints, derived from the
/// open group (temporary: group 5 removes the dropdown). A folder band paints
/// that folder checked, and every category band that reads a whole list — and a
/// closed tree — paints `All`.
pub(crate) fn collection_set(gui: &GuiClientState, lib_idx: usize) -> Cow<'_, GuiCollectionSet> {
    match open_group(gui, lib_idx) {
        Some(GuiEmbyFeedGroup::Folder(id)) => {
            Cow::Owned(GuiCollectionSet::Checked(vec![id.clone()]))
        }
        Some(GuiEmbyFeedGroup::Incoming | GuiEmbyFeedGroup::Favourites) | None => {
            Cow::Borrowed(&GuiCollectionSet::ALL)
        }
    }
}

/// Map a dropdown press onto the open group (temporary: group 5 removes the
/// dropdown). The dropdown names one or more checked folders where the tree
/// names one open band, so `All` opens `Incoming` and a checked set opens its
/// last pressed folder — the folder the press itself named.
pub(crate) fn install_collection_set(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    set: GuiCollectionSet,
) {
    let group = match set {
        GuiCollectionSet::All => Some(GuiEmbyFeedGroup::Incoming),
        GuiCollectionSet::Checked(keys) => {
            keys.last().map(|id| GuiEmbyFeedGroup::Folder(id.clone()))
        }
    };
    open_emby_feed_group(app, gui, lib_idx, group);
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
