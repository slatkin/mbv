//! The Library summary panel's per-destination state (change
//! `library-summary-panel` design D6): the active tab, the presentation mode,
//! whether played rows are hidden, and the rolling window its `Recent` tab
//! covers. Every store keys by the destination's stable identity, never a tab or
//! a library position, so two libraries of one kind keep their own panel and a
//! destination the session does not present keeps what the launch file saved.
//!
//! Each write is one intent's whole effect, so the core's summary-intent handler
//! calls a method here instead of reaching a store: the default a destination
//! with no entry paints, and which stores a change touches, stay in this file.

use crate::bridge::frame::summary::{GuiSummaryMode, GuiSummaryTab};
use crate::gui_core::GuiClientState;
use crate::gui_core::gui_library::{install_by_identity, stored_by_identity};
use mbv_config::TabIdentity;
use mbv_ui_model::feed::IncomingWindow;

impl GuiClientState {
    /// The summary tab `destination` shows: `Recent` while the session opened
    /// none ([`GuiSummaryTab::Recent`]).
    #[must_use]
    pub fn summary_tab(&self, destination: &TabIdentity) -> GuiSummaryTab {
        stored_by_identity(&self.summary_tabs, destination).unwrap_or(GuiSummaryTab::Recent)
    }

    /// Open `tab` on `destination`'s summary panel, as its tab bar's press does.
    pub fn set_summary_tab(&mut self, destination: TabIdentity, tab: GuiSummaryTab) {
        install_by_identity(&mut self.summary_tabs, destination, tab);
    }

    /// The mode `destination`'s summary panel paints: the carousel while the
    /// session chose neither mode nor a saved one ([`GuiSummaryMode::Carousel`]).
    #[must_use]
    pub fn summary_mode(&self, destination: &TabIdentity) -> GuiSummaryMode {
        stored_by_identity(&self.summary_modes, destination).unwrap_or_default()
    }

    /// Set `destination`'s summary mode, as its mode control does.
    pub fn set_summary_mode(&mut self, destination: TabIdentity, mode: GuiSummaryMode) {
        install_by_identity(&mut self.summary_modes, destination, mode);
    }

    /// Whether `destination`'s summary panel hides its played rows: `false`
    /// while the session chose nothing, so the rows paint.
    #[must_use]
    pub fn summary_hide_played(&self, destination: &TabIdentity) -> bool {
        stored_by_identity(&self.summary_hide_played, destination).unwrap_or(false)
    }

    /// Set whether `destination`'s summary panel hides its played rows, as its
    /// Hide played toggle does.
    pub fn set_summary_hide_played(&mut self, destination: TabIdentity, hide_played: bool) {
        install_by_identity(&mut self.summary_hide_played, destination, hide_played);
    }

    /// The rolling window `destination`'s summary `Recent` covers: the seven-day
    /// window while the session chose none ([`IncomingWindow::default`]).
    #[must_use]
    pub fn incoming_window(&self, destination: &TabIdentity) -> IncomingWindow {
        stored_by_identity(&self.incoming_windows, destination).unwrap_or_default()
    }

    /// Set the rolling window `destination`'s summary `Recent` covers, as its
    /// `7d`/`14d`/`30d` switch does. Homevideos and Podcasts share the store, so
    /// a destination's window never lands on another's.
    pub fn set_incoming_window(&mut self, destination: TabIdentity, window: IncomingWindow) {
        install_by_identity(&mut self.incoming_windows, destination, window);
    }
}
