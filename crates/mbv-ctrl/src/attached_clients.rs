use std::sync::{Mutex, PoisonError};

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

/// Both shared facts from one ctrl registry refresh. The writer publishes the
/// pair whole, so a reader never combines a fact from one refresh with a fact
/// from another.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AttachedSnapshot {
    /// The attached-Clients kind the Tray's Pin swap label reads.
    pub attached: AttachedClients,
    /// The pinned surface the Tray's Show/Hide item reads. A pinned TUI panel
    /// counts here but not in `attached`, so the Pin label never changes for it.
    pub pinned_surface: PinnedSurfaceState,
}

impl AttachedSnapshot {
    #[must_use]
    pub fn new(attached: AttachedClients, pinned_surface: PinnedSurfaceState) -> Self {
        Self {
            attached,
            pinned_surface,
        }
    }
}

/// Shared [`AttachedSnapshot`], read by the Tray and written by the ctrl
/// registry. Readers take the whole pair with [`AttachedClientsCell::snapshot`];
/// the single-fact readers below exist for callers that need one fact only.
#[derive(Debug)]
pub struct AttachedClientsCell {
    snapshot: Mutex<AttachedSnapshot>,
}

impl AttachedClientsCell {
    #[must_use]
    pub fn new(value: AttachedClients) -> Self {
        Self {
            snapshot: Mutex::new(AttachedSnapshot::new(value, PinnedSurfaceState::None)),
        }
    }

    /// The consistent pair a single [`publish`](Self::publish) wrote.
    #[must_use]
    pub fn snapshot(&self) -> AttachedSnapshot {
        // The guarded value is `Copy` and every write replaces it whole, so a
        // poisoned lock still holds a complete pair.
        *self.lock()
    }

    #[must_use]
    pub fn load(&self) -> AttachedClients {
        self.snapshot().attached
    }

    /// The pinned surface the Tray's Show/Hide item reads.
    #[must_use]
    pub fn pinned_surface(&self) -> PinnedSurfaceState {
        self.snapshot().pinned_surface
    }

    /// Replaces both facts in one step.
    pub fn publish(&self, snapshot: AttachedSnapshot) {
        *self.lock() = snapshot;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, AttachedSnapshot> {
        self.snapshot.lock().unwrap_or_else(PoisonError::into_inner)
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

    /// Contract: the cell round-trips a published pair, and `load` and
    /// `pinned_surface` return the two facts of the latest publish.
    #[test]
    fn cell_loads_the_published_pair() {
        let cell = AttachedClientsCell::new(AttachedClients::None);
        assert_eq!(cell.load(), AttachedClients::None);

        cell.publish(AttachedSnapshot::new(
            AttachedClients::Pinned,
            PinnedSurfaceState::WindowShown,
        ));
        assert_eq!(cell.load(), AttachedClients::Pinned);
        assert_eq!(cell.pinned_surface(), PinnedSurfaceState::WindowShown);
    }

    /// Contract: a reader never sees a pair that no single `publish` wrote.
    /// The Tray reads both facts through `snapshot`, so its Pin label and its
    /// Show/Hide item always come from one refresh (the torn-pair fix).
    #[test]
    fn a_reader_never_sees_a_pair_no_single_publish_wrote() {
        let pinned = AttachedSnapshot::new(AttachedClients::Pinned, PinnedSurfaceState::None);
        let unpinned = AttachedSnapshot::new(AttachedClients::Unpinned, PinnedSurfaceState::Panel);
        let cell = AttachedClientsCell::default();
        cell.publish(unpinned);

        std::thread::scope(|scope| {
            scope.spawn(|| flip_between(&cell, pinned, unpinned));
            read_only_published_pairs(&cell, &[pinned, unpinned]);
        });
    }

    /// Writer side of the contract test: alternates the two published pairs.
    fn flip_between(cell: &AttachedClientsCell, first: AttachedSnapshot, second: AttachedSnapshot) {
        for _ in 0..10_000 {
            cell.publish(first);
            cell.publish(second);
        }
    }

    /// Reader side: every snapshot must equal one of the published pairs.
    fn read_only_published_pairs(cell: &AttachedClientsCell, published: &[AttachedSnapshot]) {
        for _ in 0..10_000 {
            assert!(published.contains(&cell.snapshot()));
        }
    }
}
