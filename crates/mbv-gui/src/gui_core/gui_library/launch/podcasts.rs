//! A Podcasts library's launch entry (change `podcasts-grouped-tree-view`
//! design D5; change `library-summary-panel` design D6; change
//! `unify-tree-group-state-and-podcast-keys` design D2): the one show band its
//! tree has open, saved under the launch file's `Podcasts` collection target,
//! and the Podcasts tree's Service-side facts the shared open-group lifecycle
//! runs over.
//!
//! The tree replaced the library's collection dropdown, so the saved entry keeps
//! the dropdown entry's shape: its one `group_ids` key names the open show band,
//! and no key means every band is closed, which is how the tree opens (the
//! shared `tree_group` entry). A restore is a user's open, so it runs the tree's
//! own open ([`open_podcast_group`]) and the band's content loads from there
//! (design D4).
//!
//! A restore reads only the key this build writes (change
//! `unify-tree-group-state-and-podcast-keys` design D3): every other form — the
//! retired `incoming` band the summary panel's `Recent` tab supersedes (design
//! D6), the single raw show id an older build saved as the dropdown's checked
//! show, and a several-show set — names no saved band, so the tree restores
//! all-closed. The summary panel paints its stream above the tree on every
//! start, whatever the entry says.
//!
//! A saved show id names a show the landed catalog must still list, so
//! [`PodcastTree::listing`] answers [`Listing::Pending`] while that catalog can
//! still arrive (design D5, Risks): a start that restores before the show list
//! lands never reads a saved show as gone.

use mbv_client_core::App;
use mbv_config::{GuiDestinationCollections, GuiLaunchCollectionTarget, TabIdentity};

use super::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::podcasts::open_podcast_group;
use crate::gui_core::gui_library::podcasts_projection::keys::{self, PodcastGroupKey};
use crate::gui_core::gui_library::tree_group::{
    Listing, OpenGroups, TreeGroupKind, entry, restore,
};

/// The Podcasts tree's Service-side facts (change
/// `unify-tree-group-state-and-podcast-keys` design D2): the show catalog is the
/// one listing that decides whether a saved show still has a band, and an open
/// is the data path's own write — the band's committed scope, the failure mark
/// it clears, the store, and the load pass.
pub(in crate::gui_core) struct PodcastTree;

impl TreeGroupKind for PodcastTree {
    type Key = PodcastGroupKey;

    const TARGET: GuiLaunchCollectionTarget = GuiLaunchCollectionTarget::Podcasts;
    const ROW_PREFIX: &'static str = keys::SHOW_GROUP;
    const SAVED_PREFIX: &'static str = keys::SHOW_SAVED;

    fn groups<R>(gui: &GuiClientState, read: impl FnOnce(&OpenGroups<Self::Key>) -> R) -> R {
        read(&gui.podcast_open_groups)
    }

    fn store<R>(
        gui: &mut GuiClientState,
        change: impl FnOnce(&mut OpenGroups<Self::Key>) -> R,
    ) -> R {
        change(&mut gui.podcast_open_groups)
    }

    /// What `lib_idx`'s landed show catalog says about `key` (design D5,
    /// Risks): an unlanded catalog is pending, so the restore retries instead of
    /// reading a saved show as gone.
    fn listing(app: &App, lib_idx: usize, key: &Self::Key) -> Listing {
        if show_catalog_pending(app, lib_idx) {
            Listing::Pending
        } else if show_listed(app, lib_idx, key.show_id()) {
            Listing::Listed
        } else {
            Listing::Gone
        }
    }

    fn open(app: &mut App, gui: &mut GuiClientState, lib_idx: usize, key: Option<Self::Key>) {
        open_podcast_group(app, gui, lib_idx, key.map(|band| band.show_id().to_owned()));
    }
}

impl GuiCore {
    /// One Podcasts library's saved entry: the show band its tree has open, and
    /// no entry while every band is closed, which is how the library opens
    /// (design D5).
    pub(super) fn gui_launch_podcasts_entry(
        &self,
        lib_idx: usize,
        destination: TabIdentity,
    ) -> Option<GuiDestinationCollections> {
        entry::<PodcastTree>(&self.gui, lib_idx, destination)
    }

    /// Apply one saved Podcasts entry to the library it resolved to (design D5,
    /// D6): a saved show key opens its band, and a saved set that names no show
    /// — the retired `incoming`, an older build's raw show id, several shows, or
    /// no key at all — leaves every band closed. The user's own open wins, as it
    /// does for every dropdown. Returns `false` while the show catalog can still
    /// land, so the caller retries rather than reading a saved show as gone.
    pub(super) fn restore_gui_launch_podcasts_entry(
        &mut self,
        lib_idx: usize,
        entry: &GuiDestinationCollections,
    ) -> bool {
        restore::<PodcastTree>(&mut self.app, &mut self.gui, lib_idx, &entry.group_ids)
    }
}

/// Whether `lib_idx`'s show catalog can still land (design D5, Risks): the list
/// is empty and no failure has settled it, so a saved show id must wait rather
/// than read a catalog that has not arrived as a library that lost the show.
pub(in crate::gui_core::gui_library) fn show_catalog_pending(app: &App, lib_idx: usize) -> bool {
    app.audiobookshelf_browse_state(lib_idx)
        .is_some_and(|state| state.shows.is_empty() && state.error.is_none())
}

/// Whether `lib_idx`'s landed show catalog still lists `show_id` (design D5).
pub(in crate::gui_core::gui_library) fn show_listed(
    app: &App,
    lib_idx: usize,
    show_id: &str,
) -> bool {
    app.audiobookshelf_browse_state(lib_idx)
        .is_some_and(|state| {
            state
                .shows
                .iter()
                .any(|show| show.library_item_id == show_id)
        })
}
