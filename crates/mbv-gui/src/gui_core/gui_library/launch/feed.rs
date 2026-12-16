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

use super::destinations::{destination_identity, presented_destinations};
use super::{GuiCore, LaunchDestination};
use crate::gui_core::gui_library::emby_feed::{open_emby_feed_group, open_group, saved_group};
use crate::gui_core::gui_library::tabs::GuiDestinationKind;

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

    /// The saved `Incoming` window of every presented feed-view library, in the
    /// catalog's order, then the saved window of every destination this session
    /// does not present (design D6): a start that saves before Emby connects
    /// never drops another destination's window.
    pub(super) fn gui_launch_incoming_windows(&self) -> Vec<GuiLaunchIncomingWindow> {
        let mut presented_ids: Vec<TabIdentity> = Vec::new();
        let mut windows: Vec<GuiLaunchIncomingWindow> = Vec::new();
        for kind in presented_destinations(&self.app) {
            let Some(destination) = destination_identity(&self.app, kind) else {
                continue;
            };
            presented_ids.push(destination.clone());
            let GuiDestinationKind::Library { lib_idx } = kind else {
                continue;
            };
            if !self.app.is_feed_home_video_library(lib_idx) {
                continue;
            }
            let Some(window) = self.gui.emby_feed_windows.get(&lib_idx).copied() else {
                continue;
            };
            windows.push(GuiLaunchIncomingWindow {
                destination,
                days: launch_incoming_days(window),
            });
        }
        for retained in &self.gui.retained_launch_incoming_windows {
            if !presented_ids.contains(&retained.destination) {
                windows.push(retained.clone());
            }
        }
        windows
    }

    /// Carry the saved windows forward for the destinations this session does
    /// not present, so an early save before Emby connects keeps them (design
    /// D6), as the saved collections and picks are kept.
    pub(super) fn retain_launch_windows(&mut self, state: &GuiLaunchState) {
        if self.gui.retained_launch_incoming_windows.is_empty()
            && !state.feed_incoming_windows.is_empty()
        {
            self.gui
                .retained_launch_incoming_windows
                .clone_from(&state.feed_incoming_windows);
        }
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

    /// Apply one saved `Incoming` window (design D6): the window the entry names
    /// installs on the feed-view destination it names, and a destination this
    /// build does not present as one installs nothing, so it opens on the
    /// seven-day window. The session's own window wins, as every other restore's
    /// choice does. Returns `false` while the entry's destination catalog can
    /// still land, so the caller retries.
    pub(super) fn restore_gui_launch_window(&mut self, saved: &GuiLaunchIncomingWindow) -> bool {
        let kind = match &saved.destination {
            TabIdentity::Home | TabIdentity::Feeds => return true,
            destination @ TabIdentity::ServiceLibrary { .. } => {
                match self.launch_destination(destination) {
                    LaunchDestination::Open(kind) => kind,
                    LaunchDestination::Pending => return false,
                    LaunchDestination::Unmatched => return true,
                }
            }
        };
        let GuiDestinationKind::Library { lib_idx } = kind else {
            return true;
        };
        if !self.app.is_feed_home_video_library(lib_idx) {
            return true;
        }
        self.gui
            .emby_feed_windows
            .entry(lib_idx)
            .or_insert(incoming_window(saved.days));
        true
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
