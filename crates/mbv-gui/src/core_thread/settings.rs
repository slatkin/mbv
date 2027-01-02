//! The sidebar requests' GUI drain (`add-gui-settings-screen` design D2):
//! the core thread takes `App::pending_overlay` after each routed input
//! and after the owner phase of each step, and matches it exhaustively — one
//! documented arm per variant, no wildcard. The open actions drive the Settings screen's core state; every
//! TUI overlay request the GUI does not present logs
//! `gui.overlay_request.undelivered` at debug level and drops.
//!
//! The Settings screen's UI reset lives here too (design D10): its steps span
//! the App and this thread's own state, so the command runs them in one place.

use mbv_ui_model::overlay::{OverlayRequest, SidebarId};
use mbv_ui_msg::{ComponentId, OverlayId};

use super::launch_restore::GuiLaunchRestore;
use super::{CoreThread, StepOutcome};

/// The debug log the dropped variants share (design D2): the request names a
/// TUI overlay the GUI does not present.
fn log_undelivered(request: &OverlayRequest) {
    tracing::debug!(
        name: "gui.overlay_request.undelivered",
        target: "gui_core",
        request = ?request,
        "the GUI presents no overlay for the shell request"
    );
}

impl CoreThread {
    /// The GUI's UI reset (`add-gui-settings-screen` design D10). The steps run
    /// in the design's order: the pending saved-launch restore is abandoned and
    /// Home is selected with the Library store's selections cleared, the Queue
    /// Surface state's cursor, marks, and viewport reset, the overlays and the
    /// Settings screen close, the saved launch location is deleted after every
    /// live write, and the reset counter rises last so the window content
    /// resets its stores after the core has.
    pub(super) fn reset_gui_ui_state(&mut self) {
        // Step 1: abandon the saved launch restore, then Home.
        self.launch_restore = GuiLaunchRestore::Done;
        self.core.reset_gui_ui_state();
        // Step 3's core half: the Queue Surface's cursor, marks, and viewport.
        // The queue's contents and the viewed link stay.
        self.queue.reset_presentation();
        // Steps 4 to 6: the overlays and the Settings screen already closed
        // with the App's steps; the saved launch location goes, then the
        // counter rises.
        self.core.clear_gui_launch_state();
        self.last_saved_launch_state = self.core.gui_launch_state();
        self.core.bump_gui_ui_reset_epoch();
    }
    /// Present the overlays the core handed off for this step (design D8 of
    /// `gui-named-queues`): a new queue the local Owner made opens the Queue
    /// chooser on its name. The core sets the one-shot hand-off, because the
    /// overlay is this Client's presentation, so the step takes it here and
    /// its frame paints the open draft — whether the step routed an input or
    /// only drained the Owner's answer.
    pub(super) fn present_pending_overlay(&mut self, state_changed: &mut bool) {
        if self.core.present_pending_gui_overlay() {
            *state_changed = true;
        }
    }

    /// Drain the App's pending shell request once per step (design D2), then
    /// mirror the Settings screen's state onto the core `FocusStack`: opening
    /// pushes `ComponentId::Overlay(OverlayId::Settings)`, closing pops it, so
    /// keys route with no leaf while the screen shows and the Panel focus
    /// returns on the pop. The GUI adds no `GuiSurfaceLeaf` for the id.
    pub(super) fn drain_pending_overlay(&mut self, outcome: &mut StepOutcome) {
        self.apply_pending_overlay_request(&mut outcome.state_changed);
        self.mirror_settings_focus();
    }

    /// Apply the App's pending shell request, if any. The input phase runs it
    /// after every routed input, so a later input's request cannot replace an
    /// earlier one in the App's single slot; the player-event drain runs it
    /// too, because a restart ends the step before the input phase and a
    /// daemon-lost request would otherwise wait for the next step.
    pub(super) fn apply_pending_overlay_request(&mut self, state_changed: &mut bool) {
        if let Some(request) = self.core.app_mut().take_pending_overlay() {
            *state_changed = true;
            match &request {
                OverlayRequest::ToggleSidebar(sidebar) => match sidebar {
                    // F2 toggles the Settings screen (design D2, the spec's
                    // open-action rule). F3's Sessions group is removed
                    // (revision 2026-12-05): the core logs the toggle.
                    SidebarId::Settings | SidebarId::Sessions => {
                        self.core.apply_gui_settings_overlay(&request);
                    }
                    // F4 toggles the Playlists screen.
                    SidebarId::Playlists => self.core.toggle_gui_playlists(),
                    // Search has no toggle request path: its open raises
                    // `OpenSidebar(Search)` below, which the GUI drops too.
                    SidebarId::Search => log_undelivered(&request),
                },
                OverlayRequest::OpenSidebar(sidebar) => match sidebar {
                    // The first-start open and the Services and Keys rows
                    // reach the GUI here: the section the App's
                    // `settings_destination` names opens (design D2).
                    SidebarId::Settings => {
                        self.core.apply_gui_settings_overlay(&request);
                    }
                    // The GUI presents no Search sidebar, and the two other
                    // ids never raise an open request.
                    SidebarId::Sessions | SidebarId::Playlists | SidebarId::Search => {
                        log_undelivered(&request);
                    }
                },
                OverlayRequest::DismissSidebar(sidebar) => match sidebar {
                    // The playlist play's `ReplacementExecutor` raises this
                    // after the queue replaces (design D2): the screen closes,
                    // so the replaced queue shows.
                    SidebarId::Playlists => self.core.close_gui_playlists(),
                    // The GUI's Settings closes through the screen's own
                    // command, and no Search dismissal exists.
                    SidebarId::Settings | SidebarId::Sessions | SidebarId::Search => {
                        log_undelivered(&request);
                    }
                },
                // The confirmation, the rename dialog, and the daemon-lost
                // dialog present as the canvas's own blocking overlays, and
                // their dismissals clear them; the GUI mounts no TUI modal
                // component for any of them.
                OverlayRequest::Confirm(modal) => {
                    self.core.present_gui_confirm(modal.clone());
                }
                OverlayRequest::RenameFilesystem(target) => {
                    self.core.open_gui_rename_filesystem(target.clone());
                }
                OverlayRequest::DaemonLost(modal) => {
                    self.core.present_gui_daemon_lost(modal.clone());
                }
                OverlayRequest::DismissConfirm => self.core.dismiss_gui_confirm(),
                OverlayRequest::DismissDaemonLost => self.core.dismiss_gui_daemon_lost(),
                // A TUI overlay the GUI does not present (design D2): the
                // save-playlist and confirm-family modals, the context menu
                // and its dismissal, and the nested Settings popups (the
                // multiselect, the library routes, and the feed management).
                OverlayRequest::SavePlaylist(_)
                | OverlayRequest::ContextMenu(_)
                | OverlayRequest::DismissContextMenu
                | OverlayRequest::OpenMultiselect(_)
                | OverlayRequest::OpenLibraryRoutes
                | OverlayRequest::OpenFeedsManage
                | OverlayRequest::DismissSavePlaylist => log_undelivered(&request),
            }
        }
    }

    /// Mirror the Settings screen's state onto the core `FocusStack`.
    fn mirror_settings_focus(&mut self) {
        // The Settings id's stack membership follows the App's state (design
        // D2): the push and the pop are idempotent, so a step that changed
        // nothing re-records the same membership.
        if self.core.gui_settings_is_open() {
            self.focus
                .push_overlay(ComponentId::Overlay(OverlayId::Settings));
        } else {
            self.focus
                .dismiss(&ComponentId::Overlay(OverlayId::Settings));
        }
    }
}
