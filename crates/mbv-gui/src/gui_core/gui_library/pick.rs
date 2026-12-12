//! One destination's stored pick (design D5 of `one-owner-for-marks-picks`):
//! the value a select command stores and the list decides whether to show.
//!
//! The stored value outlives the list that names it. A row hidden by a filter
//! hides the pick until its row is listed again, and no prune clears it, so
//! the one rule a destination applies is [`Pick::resolve`] against the list it
//! paints. [`Pick::saved`] is the store's own read: persistence and restore,
//! never a Hero, a row mark, or a load.

/// A destination's pick: one stored value that resolves only while the list
/// the destination paints still carries it.
///
/// The stored value is private, so a destination can name a pick
/// ([`set`](Pick::set)), ask whether the active list still carries it
/// ([`resolve`](Pick::resolve)), and hand it to persistence
/// ([`saved`](Pick::saved)) — but it cannot read the raw value and apply a
/// rule of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pick<K> {
    /// The stored value.
    picked: Option<K>,
}

impl<K> Default for Pick<K> {
    /// No pick. Written by hand so the default needs no `K: Default` bound: a
    /// pick starts empty whatever its value type can be built from.
    fn default() -> Self {
        Self { picked: None }
    }
}

impl<K> Pick<K> {
    /// Store `picked` as the pick, replacing the one before it.
    pub(crate) fn set(&mut self, picked: K) {
        self.picked = Some(picked);
    }

    /// The stored pick while `listed` accepts it, else none — the only rule a
    /// destination reads a pick through.
    #[must_use]
    pub(crate) fn resolve(&self, listed: impl Fn(&K) -> bool) -> Option<&K> {
        self.picked.as_ref().filter(|picked| listed(picked))
    }

    /// The stored pick, whatever the painted list holds: for persistence and
    /// restore alone.
    #[must_use]
    pub(crate) fn saved(&self) -> Option<&K> {
        self.picked.as_ref()
    }

    /// Discard the pick: the UI reset's own write, never a filter's — a row a
    /// list hides leaves the pick stored.
    pub(crate) fn clear(&mut self) {
        self.picked = None;
    }
}

#[cfg(test)]
mod tests;
