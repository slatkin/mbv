//! A feed-view Emby library's launch entries (change
//! `homevideos-grouped-tree-view` design D6; change
//! `unify-tree-group-state-and-podcast-keys` design D2): the one category band
//! its tree has open, saved under the launch file's `EmbyFeed` collection
//! target, and the feed tree's Service-side facts the shared open-group
//! lifecycle runs over. The rolling window its summary panel's `Recent` tab
//! covers saves in the file's shared `incoming_windows` through the summary
//! entries ([`super::summary`]), the one table a Podcasts library's summary
//! panel writes too.
//!
//! The tree replaced the library's folder dropdown, so the saved entry keeps the
//! dropdown entry's shape: its one `group_ids` key names the open band, and no
//! key means every band is closed, which is how the tree opens (the shared
//! `tree_group` entry). A restore is a user's open, so it runs the tree's own
//! open ([`open_emby_feed_group`]) and the band's content loads lazily from
//! there (design D5) rather than in this module.
//!
//! The feed tree keeps four facts the shared lifecycle leaves to its Service.
//! Its listing answers [`Listing::Gone`] only once a landed root listing has
//! dropped the folder, so a saved folder stands until that listing arrives and
//! the tree's fetch gate ([`crate::gui_core::gui_library::emby::ensure_emby_feed_fetch`])
//! drops it later — the feed tree never answers [`Listing::Pending`] and never
//! retries. A group whose item vanished is dropped in that same gate. An open
//! clears the refresh queue and the target's failure mark before it loads the
//! target. And a saved entry an older build wrote is migrated here, before the
//! shared call: the dropdown saved the library's checked root folders, so a
//! single raw root folder id is read as that folder's band, while `incoming`,
//! `favourites`, no key, and several keys open no band.

use mbv_client_core::App;
use mbv_config::{GuiDestinationCollections, GuiLaunchCollectionTarget, TabIdentity};

use super::GuiCore;
use super::summary::names_moved_summary_band;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::emby::emby_folder_known;
use crate::gui_core::gui_library::emby_feed::{GuiEmbyFeedGroup, open_emby_feed_group};
use crate::gui_core::gui_library::tree_group::{
    GroupKey, Listing, OpenGroups, TreeGroupKind, entry, restore,
};

/// The prefix every folder band's row key carries, and the feed tree's row kind
/// prefix (change `unify-tree-group-state-and-podcast-keys` design D2), so the
/// one codec reads this constant's bytes and no literal is written twice.
const FOLDER_KEY_PREFIX: &str = "emby-feed-group:folder:";

/// The prefix every saved folder band's key carries, and the feed tree's saved
/// kind prefix, for the same reason: `folder:{id}` is the form the launch file
/// holds and the form the old dropdown's raw id migrates into.
const SAVED_FOLDER_PREFIX: &str = "folder:";

/// The `Incoming` band's key in the GUI launch file: a band the summary panel
/// paints now, which restores every band closed (change `library-summary-panel`
/// design D6).
const SAVED_INCOMING: &str = "incoming";

/// The `Favourites` band's key in the GUI launch file, which restores every
/// band closed for the same reason.
const SAVED_FAVOURITES: &str = "favourites";

/// The feed tree's Service-side facts (change
/// `unify-tree-group-state-and-podcast-keys` design D2): the library's root
/// listing is the one listing that decides whether a saved folder still has a
/// band, and an open is the tree's own write — the failure mark it clears, the
/// refresh queue it ends, the store, and the load pass.
pub(in crate::gui_core) struct FeedTree;

impl TreeGroupKind for FeedTree {
    type Key = GuiEmbyFeedGroup;

    const TARGET: GuiLaunchCollectionTarget = GuiLaunchCollectionTarget::EmbyFeed;
    const ROW_PREFIX: &'static str = FOLDER_KEY_PREFIX;
    const SAVED_PREFIX: &'static str = SAVED_FOLDER_PREFIX;

    fn groups<R>(gui: &GuiClientState, read: impl FnOnce(&OpenGroups<Self::Key>) -> R) -> R {
        read(&gui.emby_feed_open_groups)
    }

    fn store<R>(
        gui: &mut GuiClientState,
        change: impl FnOnce(&mut OpenGroups<Self::Key>) -> R,
    ) -> R {
        change(&mut gui.emby_feed_open_groups)
    }

    /// What `lib_idx`'s landed root listing says about `key` (design D6,
    /// D2): only a landed listing that has dropped the folder reads the band
    /// gone, so a saved folder stands while the listing is still coming and the
    /// tree's fetch gate drops it later. The feed tree is never pending, because
    /// it never retries a restore.
    fn listing(app: &App, lib_idx: usize, key: &Self::Key) -> Listing {
        if emby_folder_known(app, lib_idx, key.id()) {
            Listing::Listed
        } else {
            Listing::Gone
        }
    }

    fn open(app: &mut App, gui: &mut GuiClientState, lib_idx: usize, key: Option<Self::Key>) {
        open_emby_feed_group(app, gui, lib_idx, key);
    }
}

impl GuiCore {
    /// One feed-view library's saved entry: the band its tree has open, and no
    /// entry while every band is closed, which is how the library opens
    /// (design D6).
    pub(super) fn gui_launch_feed_entry(
        &self,
        lib_idx: usize,
        destination: TabIdentity,
    ) -> Option<GuiDestinationCollections> {
        entry::<FeedTree>(&self.gui, lib_idx, destination)
    }

    /// Apply one saved feed-view entry to the library it resolved to (design
    /// D6): the band it names opens, and a saved set that names no band leaves
    /// every band closed. A library that presents no feed-view tree installs
    /// nothing, and the restore is a user's open, so the band's content loads
    /// lazily from the tree's own open (design D5).
    pub(super) fn restore_gui_launch_feed_entry(
        &mut self,
        lib_idx: usize,
        entry: &GuiDestinationCollections,
    ) {
        if !self.app.is_feed_home_video_library(lib_idx) {
            return;
        }
        if names_moved_summary_band(entry) {
            // The entry names a band the summary panel paints now (change
            // `library-summary-panel` design D6), so no tree band opens.
            return;
        }
        let keys = migrated_feed_keys(&entry.group_ids);
        restore::<FeedTree>(&mut self.app, &mut self.gui, lib_idx, &keys);
    }
}

/// The `folder:`-prefixed form of the keys one saved feed entry holds (design
/// D6, D2), migrating the entry an older build wrote: the dropdown this tree
/// replaced saved the library's checked root folders, so exactly one key is a
/// raw root folder id — or this build's saved key — and both name that folder's
/// band. Nothing when the set was the old `All` or a several-folder check, and
/// nothing for an entry naming `incoming` or `favourites`, the bands the summary
/// panel paints now (change `library-summary-panel` design D6).
fn migrated_feed_keys(keys: &[String]) -> Vec<String> {
    let [key] = keys else {
        return Vec::new();
    };
    match key.as_str() {
        SAVED_INCOMING | SAVED_FAVOURITES => Vec::new(),
        saved if saved.starts_with(SAVED_FOLDER_PREFIX) => vec![saved.to_owned()],
        // An entry written before this tree holds the raw root folder id.
        saved => vec![format!("{SAVED_FOLDER_PREFIX}{saved}")],
    }
}
