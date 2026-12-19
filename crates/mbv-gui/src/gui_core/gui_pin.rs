//! The GUI pin window's command vocabulary (design D10 of `add-gui-pin-window`).
//!
//! The pin is a GUI-side concern: `mbv-client-core` never learns of it. The
//! window sends these commands through the core thread's channel after it
//! asks the panel host to pin or unpin its window.

use mbv_client_core::dispatch::notify::ToastSeverity;

use crate::gui_core::GuiCore;

/// The neutral toast an accent step flashes while the window is pinned (design
/// D9). The text lives in mbv-gui, not in the core.
const ACCENT_DEFERRED_TOAST: &str = "Accent changes apply on the next pin";

/// One pin request the window reports to the core (design D10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiPinCommand {
    /// The actual pin state: the window's startup fact, or the state an
    /// accepted re-dock committed. The core holds it for the orderly-exit
    /// launch-state save and reports it to the local Owner.
    Pinned(bool),
    /// The panel host refused the pin, and the window stays as it was. The
    /// reason is the host's own text, shown to the user as a warning toast.
    Refused { reason: String },
    /// An accent step saved while pinned. The window keeps its accent until
    /// the next pin, so the core flashes a neutral toast that says so.
    AccentDeferred,
    /// The panel's hidden state after the window's own show or hide (design D12).
    /// The core holds it and reports it with the pinned fact while pinned.
    PanelHidden(bool),
}

impl GuiCore {
    /// Apply one pin command (design D10). A pinned fact is held for the
    /// launch-state save and reported to the local Owner; a refusal flashes the
    /// host's reason as a warning toast.
    pub fn apply_gui_pin_command(&mut self, command: GuiPinCommand) {
        match command {
            GuiPinCommand::Pinned(pinned) => {
                self.gui.pin.pinned = pinned;
                self.gui.pin.window_reported = true;
                self.gui.pin.reported_connections = self.app.local_owner_connections();
                self.report_held_pin();
            }
            GuiPinCommand::PanelHidden(hidden) => {
                self.gui.pin.panel_hidden = hidden;
                // An unpinned window has no pinned fact for the Owner to read, so the
                // next Pin reports the held hidden state. Before the window's pin
                // fact arrives, the saved seed is not a reportable window fact.
                if self.gui.pin.pinned && self.gui.pin.window_reported {
                    self.report_held_pin();
                }
            }
            GuiPinCommand::Refused { reason } => {
                self.app.flash(reason, ToastSeverity::Warning);
            }
            GuiPinCommand::AccentDeferred => {
                self.app
                    .flash(ACCENT_DEFERRED_TOAST.to_owned(), ToastSeverity::Neutral);
            }
        }
    }

    /// Seed the held pin state from the saved GUI launch location (design D10),
    /// until the window's startup pinned fact lands. The seed is kept for the
    /// launch-state save, not reported to the Owner as a window fact.
    pub(crate) fn seed_saved_pin(&mut self, pinned: bool) {
        self.gui.pin.pinned = pinned;
        self.gui.pin.window_reported = false;
    }

    /// Re-report the held pinned fact on a local Owner connection opened since
    /// the last report (`gui-pin-window` D12). The Owner keeps the fact with one
    /// connection, so a Client that re-attaches after an Owner loss or a route
    /// change would otherwise leave the Owner unaware of the pin. Run after each
    /// tick, so a re-attach made by the tick's input is re-reported in the same
    /// step.
    pub(crate) fn resync_pinned_report(&mut self) {
        let connections = self.app.local_owner_connections();
        if !pinned_report_due(
            self.gui.pin.pinned,
            self.gui.pin.window_reported,
            self.gui.pin.reported_connections,
            connections,
        ) {
            return;
        }
        self.gui.pin.reported_connections = connections;
        self.report_held_pin();
    }

    /// Report the held pinned and hidden facts on the local Owner link. No local
    /// Owner link takes the report: not a user-visible error.
    fn report_held_pin(&mut self) {
        let pinned = self.gui.pin.pinned;
        let hidden = self.gui.pin.panel_hidden;
        if !self.app.report_pinned_window(pinned, hidden) {
            tracing::trace!(
                target: "gui_pin",
                pinned,
                "no local Owner link took the pinned-window report"
            );
        }
    }
}

/// Whether the held pinned fact needs a report: only a pinned window that has
/// sent its pin fact reports again, and only once a local connection opened
/// since the last report. An unpinned fact needs none, because the Owner's
/// default for a connection is unpinned.
fn pinned_report_due(
    pinned: bool,
    window_reported: bool,
    reported_connections: u64,
    connections: u64,
) -> bool {
    pinned && window_reported && reported_connections != connections
}

#[cfg(test)]
mod tests;
