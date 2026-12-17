//! The Library summary panel's launch entries (change `library-summary-panel`
//! design D6): each destination's summary preference — its view mode and
//! whether played rows are hidden — in the launch file's `summary_prefs`, and
//! the rolling window its `Recent` tab covers in the file's shared
//! `incoming_windows`. Both key by the destination's stable identity, never a
//! tab or a library position, so they install before any catalog lands and a
//! destination this session does not present keeps its entry for the next save;
//! Homevideos and Podcasts read the one window table.
//!
//! The module also names the summary bands a destination's tree used to hold
//! (`recent`, `upcoming`, `favourites`, `incoming`): the panel paints them now,
//! so a saved open-section entry naming one opens no tree group.

use mbv_config::{
    GuiDestinationCollections, GuiLaunchIncomingDays, GuiLaunchIncomingWindow, GuiLaunchState,
    GuiLaunchSummaryMode, GuiLaunchSummaryPrefs, TabIdentity,
};
use mbv_ui_model::feed::IncomingWindow;

use super::GuiCore;
use crate::bridge::frame::summary::GuiSummaryMode;
use crate::gui_core::gui_library::stored_by_identity;

impl GuiCore {
    /// The saved summary preferences (design D6), one entry per destination the
    /// store holds a mode or a Hide played choice for, in the mode store's
    /// order. A destination this session does not present still writes its entry
    /// back, so an early save never drops another Service's saved panel.
    pub(super) fn gui_launch_summary_prefs(&self) -> Vec<GuiLaunchSummaryPrefs> {
        let mut destinations: Vec<TabIdentity> = self
            .gui
            .summary_modes
            .iter()
            .map(|(destination, _)| destination.clone())
            .collect();
        for (destination, _) in &self.gui.summary_hide_played {
            if !destinations.contains(destination) {
                destinations.push(destination.clone());
            }
        }
        destinations
            .into_iter()
            .map(|destination| GuiLaunchSummaryPrefs {
                mode: launch_summary_mode(self.gui.summary_mode(&destination)),
                hide_played: self.gui.summary_hide_played(&destination),
                destination,
            })
            .collect()
    }

    /// Apply the saved summary preferences by destination identity (design D6),
    /// before any catalog lands. The session's own choice wins in each store, as
    /// every other restore's choice does, so a restore never clobbers a press
    /// made before it ran.
    pub(super) fn restore_gui_launch_summary_prefs(&mut self, state: &GuiLaunchState) {
        for saved in &state.summary_prefs {
            if stored_by_identity(&self.gui.summary_modes, &saved.destination).is_none() {
                self.gui
                    .set_summary_mode(saved.destination.clone(), summary_mode(saved.mode));
            }
            if stored_by_identity(&self.gui.summary_hide_played, &saved.destination).is_none() {
                self.gui
                    .set_summary_hide_played(saved.destination.clone(), saved.hide_played);
            }
        }
    }

    /// The saved rolling windows (design D6), in the store's order. A window of
    /// a destination this session does not present stays in the store, so an
    /// early save keeps it.
    pub(super) fn gui_launch_incoming_windows(&self) -> Vec<GuiLaunchIncomingWindow> {
        self.gui
            .incoming_windows
            .iter()
            .map(|(destination, window)| GuiLaunchIncomingWindow {
                destination: destination.clone(),
                days: launch_incoming_days(*window),
            })
            .collect()
    }

    /// Apply the saved rolling windows by destination identity (design D6),
    /// before any catalog lands. The session's own window wins, as every other
    /// restore's choice does.
    pub(super) fn restore_gui_launch_windows(&mut self, state: &GuiLaunchState) {
        for saved in &state.incoming_windows {
            if stored_by_identity(&self.gui.incoming_windows, &saved.destination).is_none() {
                self.gui
                    .set_incoming_window(saved.destination.clone(), incoming_window(saved.days));
            }
        }
    }
}

/// Whether a saved tree entry names one of the summary bands this change moved
/// out of the destination's tree into the summary panel (design D6): such an
/// entry matches no remaining tree group, so it restores every group closed.
#[must_use]
pub(super) fn names_moved_summary_band(entry: &GuiDestinationCollections) -> bool {
    entry.group_ids.iter().any(|key| is_moved_summary_band(key))
}

/// Whether `key` names a summary band a destination's tree used to hold. The
/// keys are the bands' own saved keys, and a folder band's key carries a
/// prefix, so a root folder of one of these names never reads as a band.
fn is_moved_summary_band(key: &str) -> bool {
    matches!(key, "recent" | "upcoming" | "favourites" | "incoming")
}

/// The launch file's form of one summary mode.
fn launch_summary_mode(mode: GuiSummaryMode) -> GuiLaunchSummaryMode {
    match mode {
        GuiSummaryMode::Carousel => GuiLaunchSummaryMode::Carousel,
        GuiSummaryMode::List => GuiLaunchSummaryMode::List,
    }
}

/// The core form of one saved summary mode.
fn summary_mode(saved: GuiLaunchSummaryMode) -> GuiSummaryMode {
    match saved {
        GuiLaunchSummaryMode::Carousel => GuiSummaryMode::Carousel,
        GuiLaunchSummaryMode::List => GuiSummaryMode::List,
    }
}

/// The launch file's form of one rolling window (design D6).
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
