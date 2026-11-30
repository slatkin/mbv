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
    /// The pin state the window holds after an accepted re-create. Holding it
    /// for launch-state persistence is a later slice's work, so for now the
    /// core takes it as a no-op.
    Pinned(bool),
    /// The panel host refused the pin, and the window stays as it was. The
    /// reason is the host's own text, shown to the user as a warning toast.
    Refused { reason: String },
    /// An accent step saved while pinned. The window keeps its accent until
    /// the next pin, so the core flashes a neutral toast that says so.
    AccentDeferred,
}

impl GuiCore {
    /// Apply one pin command (design D10). A refusal flashes the host's reason
    /// as a warning toast; an accepted pin changes no core state yet.
    pub fn apply_gui_pin_command(&mut self, command: GuiPinCommand) {
        match command {
            GuiPinCommand::Pinned(_) => {}
            GuiPinCommand::Refused { reason } => {
                self.app.flash(reason, ToastSeverity::Warning);
            }
            GuiPinCommand::AccentDeferred => {
                self.app
                    .flash(ACCENT_DEFERRED_TOAST.to_owned(), ToastSeverity::Neutral);
            }
        }
    }
}
