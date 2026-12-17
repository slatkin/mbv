//! The launch file's `incoming_windows` table (change
//! `homevideos-grouped-tree-view` design D6; change `podcasts-grouped-tree-view`
//! design D5): the rolling window each destination's `Incoming` band covers,
//! saved by destination identity so a feed-view Emby library and an
//! Audiobookshelf Podcasts library share the one table.
//!
//! A window installs before any catalog lands, so a saved window costs the file
//! nothing while its Service is still connecting, and the store keeps an entry
//! for a destination this session does not present: an early save writes it
//! back rather than dropping it.

use mbv_config::{GuiLaunchIncomingDays, GuiLaunchIncomingWindow, GuiLaunchState, TabIdentity};
use mbv_queue::ServiceKind;
use mbv_ui_model::feed::IncomingWindow;

use super::GuiCore;
use crate::gui_core::gui_library::list_sort::{install_by_identity, stored_by_identity};

impl GuiCore {
    /// The saved `Incoming` windows (design D6, D5), in the stores' order: a
    /// window of a destination this session does not present stays in its
    /// store, so an early save keeps it.
    pub(super) fn gui_launch_incoming_windows(&self) -> Vec<GuiLaunchIncomingWindow> {
        saved_windows(&self.gui.emby_feed_windows)
            .chain(saved_windows(&self.gui.podcast_windows))
            .collect()
    }

    /// Apply the saved `Incoming` windows by destination identity (design D6,
    /// D5), before any catalog lands. The session's own window wins, as every
    /// other restore's choice does.
    pub(super) fn restore_gui_launch_windows(&mut self, state: &GuiLaunchState) {
        for saved in &state.incoming_windows {
            // Only a feed-view Emby library and a Podcasts library paint an
            // `Incoming` band, and Home and Feeds name no Service library.
            let TabIdentity::ServiceLibrary { kind, .. } = &saved.destination else {
                continue;
            };
            match kind {
                ServiceKind::Emby => restore_window(&mut self.gui.emby_feed_windows, saved),
                ServiceKind::Audiobookshelf => restore_window(&mut self.gui.podcast_windows, saved),
                ServiceKind::Subsonic => {}
            }
        }
    }
}

/// One destination store's windows in the launch file's form (design D6, D5),
/// in the store's own order.
fn saved_windows(
    store: &[(TabIdentity, IncomingWindow)],
) -> impl Iterator<Item = GuiLaunchIncomingWindow> + '_ {
    store
        .iter()
        .map(|(destination, window)| GuiLaunchIncomingWindow {
            destination: destination.clone(),
            days: launch_incoming_days(*window),
        })
}

/// Install one saved window in a destination store (design D6, D5), unless the
/// session already stores a window for that destination.
fn restore_window(store: &mut Vec<(TabIdentity, IncomingWindow)>, saved: &GuiLaunchIncomingWindow) {
    if stored_by_identity(store, &saved.destination).is_none() {
        install_by_identity(
            store,
            saved.destination.clone(),
            incoming_window(saved.days),
        );
    }
}

/// The launch file's form of one `Incoming` window (design D6, D5).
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
