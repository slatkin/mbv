//! The window's section facts that the section ledger builds (design D1 of
//! `gui-change-driven-sections`): the attach state the window shows before the
//! attach succeeds and the panel toggles.
//!
//! The full-frame snapshot (`GuiFrame`, `GuiWindowFrame`, `GuiFrame::build`)
//! is gone: each section is built and sent on its own (`crate::sections`).

use mbv_config::PanelConfig;

pub mod chrome;
pub mod hero;
pub mod library;
pub mod list;
pub mod overlay;
pub mod playback;
pub mod playlists;
pub mod queue;
pub mod settings;
pub mod snapcast;
pub mod theme;

/// Why the window has no slice yet (design D9): one variant per Owner attach
/// outcome, with the text `startup::run_local_instance` gives the TUI Client.
/// The mismatch state's window paints Restart and Quit buttons and answers
/// key R and key Q; every other state answers nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiAttachState {
    /// The Owner holds the lock but does not accept connections
    /// (`OwnerState::Refuse`).
    Refusal(String),
    /// Stay-alive is off and another Client holds the Owner exclusively.
    ExclusiveRefusal(String),
    /// An Owner is shutting down; the window waits while the core thread
    /// polls for its exit, then starts an Owner and attaches.
    Waiting,
    /// A build mismatch. The text names the mismatch and the restart's cost;
    /// the window paints the Restart and Quit buttons.
    Mismatch(String),
    /// The attach failed with no recovery path; the text says why.
    Failed(String),
}

/// The canvas panel's collapse and queue-fold facts (design D10), mirroring
/// `PanelTogglesProjection`, with the UI-reset counter the window resets its
/// interaction stores and panel widths on (docs/architecture/gui-client.md).
/// The counter rides this section so a reset moves the section's revision.
/// The user-play counter and the `[panel]` config ride it too (design D7 of
/// `add-gui-pin-window`), so one section carries every panel fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiPanelToggles {
    /// The `z` toggle: the panel collapsed to the rail.
    pub collapsed: bool,
    /// The `q` toggle: the expanded panel's queue folded to its one-line
    /// summary.
    pub queue_folded: bool,
    /// The UI-reset counter (design D10): it rises on each reset, so the front
    /// end resets its interaction stores when the value changes.
    pub ui_reset_epoch: u64,
    /// The user-play counter (design D7 of `add-gui-pin-window`): it rises on
    /// each accepted user play, whatever the pinned width.
    pub user_play_epoch: u64,
    /// The `[panel]` configuration, a clone of the core's config.
    pub config: PanelConfig,
}

impl GuiPanelToggles {
    /// The panel section's value: the projection's toggles, play counter, and
    /// config, and the App's UI-reset counter, read in the same tick.
    #[must_use]
    pub fn new(toggles: &crate::gui_core::PanelTogglesProjection, ui_reset_epoch: u64) -> Self {
        Self {
            collapsed: toggles.collapsed,
            queue_folded: toggles.queue_folded,
            ui_reset_epoch,
            user_play_epoch: toggles.user_play_epoch,
            config: toggles.config.clone(),
        }
    }
}
