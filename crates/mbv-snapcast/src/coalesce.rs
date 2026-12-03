//! The slider coalescing machine: per key — one Snapclient-or-group and one
//! property — at most one request is in flight and at most one value waits
//! pending. A new value while in flight replaces the pending value, so a
//! drag never queues a backlog; when the response arrives the pending value
//! goes out only if it differs from the in-flight value, so the drag's last
//! value always lands and no answer repeats a value already sent. The machine
//! is pure: it answers what to send and never touches the wire.

use std::collections::HashMap;
use std::hash::Hash;

/// Per-key slider coalescing. `K` keys one slider (a Snapclient-or-group id
/// plus the property it sets); `V` is the value the slider carries.
#[derive(Debug, Default)]
pub struct Coalesced<K, V> {
    slots: HashMap<K, Slot<V>>,
}

#[derive(Debug)]
struct Slot<V> {
    inflight: V,
    pending: Option<V>,
}

impl<K: Clone + Eq + Hash, V: Clone + PartialEq> Coalesced<K, V> {
    /// An empty machine: nothing in flight, nothing pending.
    #[must_use]
    pub fn new() -> Self {
        Self {
            slots: HashMap::new(),
        }
    }

    /// A new value for one key. The answer is what to send now: the value
    /// itself when nothing is in flight for the key, or nothing when a
    /// request is in flight — then the value waits as the pending one,
    /// replacing any value already pending.
    pub fn submit(&mut self, key: K, value: V) -> Option<V> {
        match self.slots.entry(key) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                entry.get_mut().pending = Some(value);
                None
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(Slot {
                    inflight: value.clone(),
                    pending: None,
                });
                Some(value)
            }
        }
    }

    /// The response to the in-flight request arrived. The answer is what to
    /// send now: the pending value when it differs from the in-flight one
    /// (it becomes the new in-flight value), or nothing when no value is
    /// pending or the drag ended on the value already sent.
    pub fn responded(&mut self, key: &K) -> Option<V> {
        let slot = self.slots.remove(key)?;
        let pending = slot.pending?;
        if pending == slot.inflight {
            return None;
        }
        self.slots.insert(
            key.clone(),
            Slot {
                inflight: pending.clone(),
                pending: None,
            },
        );
        Some(pending)
    }

    /// The in-flight request for one key failed, so no response will ever
    /// answer it: the slot drops and the next value for that key goes out at
    /// once instead of waiting behind a request that has ended.
    pub fn abandon(&mut self, key: &K) {
        self.slots.remove(key);
    }

    /// The value the machine will leave the server at for one key: the
    /// pending one when a value waits, else the in-flight one. `None` — no
    /// slot, so the machine holds nothing for the key. A one-shot command
    /// that must carry the key's freshest value (a mute toggle riding a
    /// drag) reads this instead of the last value painted from the held
    /// state.
    #[must_use]
    pub fn effective(&self, key: &K) -> Option<V> {
        let slot = self.slots.get(key)?;
        Some(slot.pending.as_ref().unwrap_or(&slot.inflight).clone())
    }
}
