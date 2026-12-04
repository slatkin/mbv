use std::sync::{Mutex, PoisonError};

/// What the Tray's Snapclient item reads: whether a Snapcast setup exists (the
/// item shows only then) and whether the saved play-here setting is on (the
/// item offers the opposite action).
///
/// The Owner's Snapclient supervisor outlives every Client, so the Tray is the
/// one place to stop it while no window is open. The value is the saved
/// play-here setting, not the child process: a missing `snapclient` program
/// still reads as enabled until the user turns play-here off.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SnapclientTrayState {
    /// A `[snapcast]` setup is saved, so the item has something to toggle.
    pub configured: bool,
    /// The saved play-here setting: the Owner runs this machine's Snapclient.
    pub enabled: bool,
}

/// Shared [`SnapclientTrayState`], read by the Tray and written by the daemon
/// when a setup is applied or the Tray's own toggle lands.
#[derive(Debug, Default)]
pub struct SnapclientTrayCell {
    state: Mutex<SnapclientTrayState>,
}

impl SnapclientTrayCell {
    #[must_use]
    pub fn new(state: SnapclientTrayState) -> Self {
        Self {
            state: Mutex::new(state),
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> SnapclientTrayState {
        // The guarded value is `Copy` and every write replaces it whole, so a
        // poisoned lock still holds a complete value.
        *self.lock()
    }

    /// Replaces the state in one step.
    pub fn publish(&self, state: SnapclientTrayState) {
        *self.lock() = state;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SnapclientTrayState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contract: the cell round-trips the state the daemon publishes, so the
    /// Tray sees the latest saved play-here setting.
    #[test]
    fn cell_loads_the_published_state() {
        let cell = SnapclientTrayCell::default();
        assert_eq!(cell.snapshot(), SnapclientTrayState::default());

        cell.publish(SnapclientTrayState {
            configured: true,
            enabled: true,
        });

        assert_eq!(
            cell.snapshot(),
            SnapclientTrayState {
                configured: true,
                enabled: true,
            }
        );
    }
}
