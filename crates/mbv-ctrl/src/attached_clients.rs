use std::sync::atomic::{AtomicU8, Ordering};

/// Which kinds of local Client are attached to the Owner process, computed
/// by the ctrl registry on every connect and disconnect
/// (spec pin-swap "The Tray offers Open while no Client is attached").
/// Owner-action and admin roles, and connections over TCP, never count as
/// attached Clients.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AttachedClients {
    /// No local Client is attached.
    None,
    /// At least one local Client is attached and none of them runs the
    /// pinned surface.
    Unpinned,
    /// A local Client runs the pinned surface.
    Pinned,
}

impl AttachedClients {
    fn to_u8(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Unpinned => 1,
            Self::Pinned => 2,
        }
    }

    /// Inverse of [`AttachedClients::to_u8`]. Only [`AttachedClientsCell::
    /// store`] writes the shared value, and it writes only the three tags
    /// above, so any other tag is a programming bug (M-PANIC-ON-BUG).
    fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::None,
            1 => Self::Unpinned,
            2 => Self::Pinned,
            _ => unreachable!(
                "AttachedClientsCell holds {value}, which no AttachedClients variant writes"
            ),
        }
    }
}

/// The pinned surface the Tray's Show/Hide item reads (spec local-daemon-tray
/// "The Tray offers a Show/Hide item"). The Owner derives it from the newest
/// attached pinned surface on every registry change.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PinnedSurfaceState {
    /// No pinned surface is attached: the Tray offers no Show/Hide item.
    #[default]
    None,
    /// A pinned TUI panel is attached. The Owner keeps no hidden fact for it,
    /// so the item reads Show/Hide.
    Panel,
    /// A pinned GUI window is attached and shown: the item reads Hide.
    WindowShown,
    /// A pinned GUI window is attached and hidden: the item reads Show.
    WindowHidden,
}

impl PinnedSurfaceState {
    fn to_u8(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Panel => 1,
            Self::WindowShown => 2,
            Self::WindowHidden => 3,
        }
    }

    /// Inverse of [`PinnedSurfaceState::to_u8`]; only [`AttachedClientsCell::
    /// store_pinned_surface`] writes the shared value (M-PANIC-ON-BUG).
    fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::None,
            1 => Self::Panel,
            2 => Self::WindowShown,
            3 => Self::WindowHidden,
            _ => unreachable!(
                "AttachedClientsCell holds {value}, which no PinnedSurfaceState variant writes"
            ),
        }
    }
}

/// Shared [`AttachedClients`] value, read by the Tray and written by the
/// ctrl registry. The `u8` representation never leaks: `load` returns the
/// enum and `store` takes it, so no invalid raw value is observable by
/// callers.
///
/// It also holds one separate fact: the [`PinnedSurfaceState`] the Tray's Show/Hide
/// item reads. The Pin swap label reads only the enum, so a pinned TUI panel
/// never changes the label.
#[derive(Debug)]
pub struct AttachedClientsCell {
    state: AtomicU8,
    pinned_surface: AtomicU8,
}

impl AttachedClientsCell {
    #[must_use]
    pub fn new(value: AttachedClients) -> Self {
        Self {
            state: AtomicU8::new(value.to_u8()),
            pinned_surface: AtomicU8::new(PinnedSurfaceState::None.to_u8()),
        }
    }

    #[must_use]
    pub fn load(&self) -> AttachedClients {
        AttachedClients::from_u8(self.state.load(Ordering::SeqCst))
    }

    pub fn store(&self, value: AttachedClients) {
        self.state.store(value.to_u8(), Ordering::SeqCst);
    }

    /// The pinned surface the Tray's Show/Hide item reads.
    #[must_use]
    pub fn pinned_surface(&self) -> PinnedSurfaceState {
        PinnedSurfaceState::from_u8(self.pinned_surface.load(Ordering::SeqCst))
    }

    pub fn store_pinned_surface(&self, surface: PinnedSurfaceState) {
        self.pinned_surface.store(surface.to_u8(), Ordering::SeqCst);
    }
}

impl Default for AttachedClientsCell {
    fn default() -> Self {
        Self::new(AttachedClients::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contract: the cell round-trips every state, and `load` on a fresh
    /// cell returns exactly what `new` stored — the enum is the only form
    /// callers ever see.
    #[test]
    fn cell_loads_the_stored_state() {
        let cell = AttachedClientsCell::new(AttachedClients::None);
        assert_eq!(cell.load(), AttachedClients::None);

        cell.store(AttachedClients::Pinned);
        assert_eq!(cell.load(), AttachedClients::Pinned);

        cell.store(AttachedClients::Unpinned);
        assert_eq!(cell.load(), AttachedClients::Unpinned);
    }
}
