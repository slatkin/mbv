//! A cap on the ctrl connections one listener serves at once.
//!
//! Each accepted ctrl connection holds two threads and a file descriptor until
//! it closes, so a peer that opens connections without limit could exhaust
//! both. The TCP listener is reachable from the network, so it takes a slot
//! per connection and refuses a connection when no slot is free. It also
//! bounds the slots one peer address may hold, so one LAN address cannot take
//! the whole cap while its sessions are still opening.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The most TCP ctrl connections the Owner serves at once.
pub(crate) const MAX_TCP_CTRL_CONNECTIONS: usize = 32;

/// The most TCP ctrl connections one peer address holds at once.
///
/// 8 is this change's choice, not a measured value: it leaves one address room
/// for several Clients and its retries while the other 24 slots stay open to
/// the rest of the LAN.
pub(crate) const MAX_TCP_CTRL_CONNECTIONS_PER_PEER: usize = 8;

/// Counts the live connections of one listener against a maximum, in total and
/// per peer address.
#[derive(Clone, Debug)]
pub(crate) struct ConnectionLimit {
    live: Arc<AtomicUsize>,
    max: usize,
    per_peer_max: usize,
    peers: Arc<Mutex<HashMap<IpAddr, usize>>>,
}

impl ConnectionLimit {
    pub(crate) fn new(max: usize, per_peer_max: usize) -> Self {
        Self {
            live: Arc::new(AtomicUsize::new(0)),
            max,
            per_peer_max,
            peers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Takes a slot for `peer`, or returns `None` when all slots are held or
    /// `peer` already holds its share of them.
    pub(crate) fn try_acquire(&self, peer: IpAddr) -> Option<ConnectionSlot> {
        let taken = self
            .live
            .try_update(Ordering::AcqRel, Ordering::Acquire, |live| {
                (live < self.max).then_some(live + 1)
            });
        if taken.is_err() {
            return None;
        }
        if !self.hold_peer(peer) {
            self.live.fetch_sub(1, Ordering::AcqRel);
            return None;
        }
        Some(ConnectionSlot {
            live: Arc::clone(&self.live),
            peers: Arc::clone(&self.peers),
            peer,
        })
    }

    /// Counts one more held slot against `peer`, or reports that it holds its
    /// share already.
    fn hold_peer(&self, peer: IpAddr) -> bool {
        let mut peers = self.peers.lock().unwrap();
        match peers.get_mut(&peer) {
            Some(held) if *held >= self.per_peer_max => false,
            Some(held) => {
                *held += 1;
                true
            }
            None => {
                peers.insert(peer, 1);
                true
            }
        }
    }
}

/// One held connection slot. Dropping it frees the slot, in total and for its
/// peer address.
#[derive(Debug)]
pub(crate) struct ConnectionSlot {
    live: Arc<AtomicUsize>,
    peers: Arc<Mutex<HashMap<IpAddr, usize>>>,
    peer: IpAddr,
}

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.live.fetch_sub(1, Ordering::AcqRel);
        let mut peers = self.peers.lock().unwrap();
        if let Some(held) = peers.get_mut(&self.peer) {
            *held -= 1;
            if *held == 0 {
                peers.remove(&self.peer);
            }
        }
    }
}

#[cfg(test)]
mod tests;
