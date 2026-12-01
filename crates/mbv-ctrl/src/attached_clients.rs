use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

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

/// Shared [`AttachedClients`] value, read by the Tray and written by the
/// ctrl registry. The `u8` representation never leaks: `load` returns the
/// enum and `store` takes it, so no invalid raw value is observable by
/// callers.
///
/// It also holds one separate fact: whether a pinned surface of either kind
/// is attached (a pinned GUI window or a pinned TUI panel). The Tray's
/// Show/Hide item reads that fact, while the Pin swap label reads only the
/// enum, so a pinned TUI panel never changes the label.
#[derive(Debug)]
pub struct AttachedClientsCell {
    state: AtomicU8,
    pinned_surface: AtomicBool,
}

impl AttachedClientsCell {
    #[must_use]
    pub fn new(value: AttachedClients) -> Self {
        Self {
            state: AtomicU8::new(value.to_u8()),
            pinned_surface: AtomicBool::new(false),
        }
    }

    #[must_use]
    pub fn load(&self) -> AttachedClients {
        AttachedClients::from_u8(self.state.load(Ordering::SeqCst))
    }

    pub fn store(&self, value: AttachedClients) {
        self.state.store(value.to_u8(), Ordering::SeqCst);
    }

    /// Whether a pinned surface of either kind is attached.
    #[must_use]
    pub fn pinned_surface_attached(&self) -> bool {
        self.pinned_surface.load(Ordering::SeqCst)
    }

    pub fn store_pinned_surface_attached(&self, attached: bool) {
        self.pinned_surface.store(attached, Ordering::SeqCst);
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
