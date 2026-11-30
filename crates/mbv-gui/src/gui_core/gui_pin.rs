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
}

impl GuiCore {
    /// Apply one pin command (design D10). A pinned fact is held for the
    /// launch-state save and reported to the local Owner; a refusal flashes the
    /// host's reason as a warning toast.
    pub fn apply_gui_pin_command(&mut self, command: GuiPinCommand) {
        match command {
            GuiPinCommand::Pinned(pinned) => {
                self.gui.pinned = pinned;
                // No local Owner link takes the report: not a user-visible error.
                if !self.app.report_pinned_window(pinned) {
                    tracing::trace!(
                        target: "gui_pin",
                        pinned,
                        "no local Owner link took the pinned-window report"
                    );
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
    /// until the window's startup pinned fact lands.
    pub(crate) fn seed_saved_pin(&mut self, pinned: bool) {
        self.gui.pinned = pinned;
    }
}
