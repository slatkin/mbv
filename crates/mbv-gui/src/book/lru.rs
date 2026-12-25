//! The bounded cache the book host keeps its extracted resources and rendered
//! pages in (design D6 of `add-opds-ebook-reader`).

/// A cache of at most `capacity` entries that drops the least recently used
/// one first.
///
/// The bounds are small — sixteen resources and twelve pages — so the entries
/// are a plain vector in use order and a lookup compares at most sixteen keys.
/// That costs far less than the ZIP read or the rasterize the hit replaces.
#[derive(Debug)]
pub(super) struct Lru<K, V> {
    /// How many entries the cache holds before the oldest one goes.
    capacity: usize,
    /// The entries, least recently used first.
    entries: Vec<(K, V)>,
}

impl<K: PartialEq, V> Lru<K, V> {
    /// An empty cache holding at most `capacity` entries.
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: Vec::new(),
        }
    }

    /// The value `key` names, now the most recently used, or `None` when the
    /// cache holds no such entry.
    pub(super) fn get(&mut self, key: &K) -> Option<&V> {
        let index = self.entries.iter().position(|(held, _)| held == key)?;
        let entry = self.entries.remove(index);
        self.entries.push(entry);
        self.entries.last().map(|(_, value)| value)
    }

    /// Stores `value` under `key` as the most recently used entry, dropping
    /// the least recently used one when the cache is full.
    pub(super) fn insert(&mut self, key: K, value: V) {
        let replaced = self.entries.iter().position(|(held, _)| held == &key);
        match replaced {
            Some(index) => {
                self.entries.remove(index);
            }
            None if self.entries.len() >= self.capacity => {
                self.entries.remove(0);
            }
            None => {}
        }
        self.entries.push((key, value));
    }

    /// Forgets every entry.
    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }
}
