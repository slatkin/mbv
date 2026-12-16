//! A feed-view Emby library's launch entries (change
//! `homevideos-grouped-tree-view` design D6): the one category band its tree
//! has open, saved under the launch file's `EmbyFeed` collection target, and the
//! rolling window its `Incoming` band covers, saved in the file's
//! `feed_incoming_windows` beside the destinations' collection entries.
//!
//! The tree replaced the library's folder dropdown, so the saved entry keeps the
//! dropdown entry's shape: its one `group_ids` key names the open band
//! (`GuiEmbyFeedGroup::saved_key`) and no key means every band is closed. A
//! restore is a user's open, so it runs the tree's own open
//! ([`open_emby_feed_group`]) and the band's content loads lazily from there
//! (design D5) rather than in this module.

use mbv_config::{
    GuiDestinationCollections, GuiLaunchCollectionTarget, GuiLaunchIncomingDays,
    GuiLaunchIncomingWindow, GuiLaunchState, TabIdentity,
};
use mbv_ui_model::feed::IncomingWindow;

use super::GuiCore;
use crate::gui_core::gui_library::emby_feed::{open_emby_feed_group, open_group, saved_group};
use crate::gui_core::gui_library::list_sort::{install_by_identity, stored_by_identity};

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

    /// The saved `Incoming` windows (design D6), in the store's order. A
    /// window of a destination this session does not present stays in the
    /// store, so an early save keeps it.
    pub(super) fn gui_launch_incoming_windows(&self) -> Vec<GuiLaunchIncomingWindow> {
        self.gui
            .emby_feed_windows
            .iter()
            .map(|(destination, window)| GuiLaunchIncomingWindow {
                destination: destination.clone(),
                days: launch_incoming_days(*window),
            })
            .collect()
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
        let Some(group) = saved_group(&self.app, lib_idx, &entry.group_ids) else {
            // A saved set that opens no band leaves every band closed, which a
            // library with no entry also shows.
            return;
        };
        // The restore is a user's open, so it runs the tree's own open and the
        // band's content loads lazily from there (design D5).
        open_emby_feed_group(&mut self.app, &mut self.gui, lib_idx, Some(group));
    }

    /// Apply the saved `Incoming` windows by destination identity (design D6),
    /// before any catalog lands. The session's own window wins, as every other
    /// restore's choice does.
    pub(super) fn restore_gui_launch_windows(&mut self, state: &GuiLaunchState) {
        for saved in &state.feed_incoming_windows {
            if stored_by_identity(&self.gui.emby_feed_windows, &saved.destination).is_none() {
                install_by_identity(
                    &mut self.gui.emby_feed_windows,
                    saved.destination.clone(),
                    incoming_window(saved.days),
                );
            }
        }
    }
}

/// The launch file's form of one `Incoming` window (design D6).
fn launch_incoming_days(window: IncomingWindow) -> GuiLaunchIncomingDays {
    match window {
        IncomingWindow::Days7 => GuiLaunchIncomingDays::Days7,
        IncomingWindow::Days14 => GuiLaunchIncomingDays::Days14,
        IncomingWindow::Days30 => GuiLaunchIncomingDays::Days30,
    }
}

/// The core form of one saved window (design D6): a value this build does not
/// know has already read as the seven-day window, so a saved window never costs
/// the file.
fn incoming_window(days: GuiLaunchIncomingDays) -> IncomingWindow {
    match days {
        GuiLaunchIncomingDays::Days7 => IncomingWindow::Days7,
        GuiLaunchIncomingDays::Days14 => IncomingWindow::Days14,
        GuiLaunchIncomingDays::Days30 => IncomingWindow::Days30,
    }
}
