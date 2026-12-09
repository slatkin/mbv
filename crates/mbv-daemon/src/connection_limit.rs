//! A cap on the ctrl connections one listener serves at once.
//!
//! Each accepted ctrl connection holds two threads and a file descriptor until
//! it closes, so a peer that opens connections without limit could exhaust
//! both. The TCP listener is reachable from the network, so it takes a slot
//! per connection and refuses a connection when no slot is free.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The most TCP ctrl connections the Owner serves at once.
pub(crate) const MAX_TCP_CTRL_CONNECTIONS: usize = 32;

/// Counts the live connections of one listener against a maximum.
#[derive(Clone, Debug)]
pub(crate) struct ConnectionLimit {
    live: Arc<AtomicUsize>,
    max: usize,
}

impl ConnectionLimit {
    pub(crate) fn new(max: usize) -> Self {
        Self {
            live: Arc::new(AtomicUsize::new(0)),
            max,
        }
    }

    /// Takes a slot, or returns `None` when all slots are held.
    pub(crate) fn try_acquire(&self) -> Option<ConnectionSlot> {
        self.live
            .try_update(Ordering::AcqRel, Ordering::Acquire, |live| {
                (live < self.max).then_some(live + 1)
            })
            .ok()
            .map(|_| ConnectionSlot(Arc::clone(&self.live)))
    }
}

/// One held connection slot. Dropping it frees the slot.
#[derive(Debug)]
pub(crate) struct ConnectionSlot(Arc<AtomicUsize>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests;
