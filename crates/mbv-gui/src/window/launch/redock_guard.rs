//! The re-dock guard (`gui-pin-window` design D5) and the focus-loss event it
//! marks.

use crate::window::channel::WindowEvent;

/// The re-dock guard (`gui-pin-window` design D5): armed when a re-dock starts,
/// cleared by the new window's first presented frame. A focus loss while it is
/// armed is a focus change the GUI's own re-dock caused.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct RedockGuard {
    armed: bool,
}

impl RedockGuard {
    pub(super) fn arm(&mut self) {
        self.armed = true;
    }

    pub(super) fn clear(&mut self) {
        self.armed = false;
    }

    pub(super) fn is_armed(self) -> bool {
        self.armed
    }
}

/// The event a focus loss sends (`gui-pin-window` design D5), carrying the
/// guard's state at the loss.
pub(super) fn focus_lost(guard: RedockGuard) -> WindowEvent {
    WindowEvent::FocusLost {
        guarded: guard.is_armed(),
    }
}
