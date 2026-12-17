//! A feed-view Emby library's launch entries (change
//! `homevideos-grouped-tree-view` design D6): the one category band its tree
//! has open, saved under the launch file's `EmbyFeed` collection target. The
//! rolling window its summary panel's `Recent` tab covers saves in the file's
//! shared `incoming_windows` through the summary entries ([`super::summary`]),
//! the one table a Podcasts library's summary panel writes too.
//!
//! The tree replaced the library's folder dropdown, so the saved entry keeps the
//! dropdown entry's shape: its one `group_ids` key names the open band
//! (`GuiEmbyFeedGroup::saved_key`) and no key means every band is closed. A
//! restore is a user's open, so it runs the tree's own open
//! ([`open_emby_feed_group`]) and the band's content loads lazily from there
//! (design D5) rather than in this module.

use mbv_config::{GuiDestinationCollections, GuiLaunchCollectionTarget, TabIdentity};

use super::GuiCore;
use super::summary::names_moved_summary_band;
use crate::gui_core::gui_library::emby_feed::{open_emby_feed_group, open_group, saved_group};

impl GuiCore {
    /// One feed-view library's saved entry: the band its tree has open, and no
    /// entry while every band is closed, which is how the library opens
    /// (design D6).
    pub(super) fn gui_launch_feed_entry(
        &self,
        lib_idx: usize,
        destination: TabIdentity,
    ) -> Option<GuiDestinationCollections> {
        let group = open_group(&self.gui, lib_idx)?;
        Some(GuiDestinationCollections {
            destination,
            target: GuiLaunchCollectionTarget::EmbyFeed,
            group_ids: vec![group.saved_key()],
            order: None,
            picks: Vec::new(),
        })
    }

    /// Apply one saved feed-view entry to the library it resolved to: the band
    /// it names opens, and a saved set that names no band leaves every band
    /// closed (design D6). The user's own open wins, as it does for every
    /// dropdown, and a library that presents no feed-view tree installs nothing.
    pub(super) fn restore_gui_launch_feed_entry(
        &mut self,
        lib_idx: usize,
        entry: &GuiDestinationCollections,
    ) {
        if !self.app.is_feed_home_video_library(lib_idx) {
            return;
        }
        if self.gui.emby_feed_open_groups.contains_key(&lib_idx) {
            // The session already opened or closed this tree's bands: the
            // restore never clobbers a choice the user made.
            return;
        }
        if names_moved_summary_band(entry) {
            // The entry names a band the summary panel paints now (change
            // `library-summary-panel` design D6), so no tree band opens.
            return;
        }
        let Some(group) = saved_group(&self.app, lib_idx, &entry.group_ids) else {
            // A saved set that opens no band leaves every band closed, which a
            // library with no entry also shows.
            return;
        };
        // The restore is a user's open, so it runs the tree's own open and the
        // band's content loads lazily from there (design D5).
        open_emby_feed_group(&mut self.app, &mut self.gui, lib_idx, Some(group));
    }
}
