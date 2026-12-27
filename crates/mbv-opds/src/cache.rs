//! The bounded local book cache: downloaded book files under
//! `<cache_dir>/opds/books/`, evicted least-recently-used first once the budget
//! is exceeded.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::UNIX_EPOCH;

use md5::{Digest, Md5};

use crate::atomic::{TEMPORARY_SUFFIX, temporary_path, write_atomically};
use crate::hex::hex;
use crate::{BookFormat, OpdsError};

/// The budget a caller naming none gets: 512 MiB.
pub const DEFAULT_BOOK_CACHE_BYTES: u64 = 512 * 1024 * 1024;

/// The most key characters a cache file name keeps, leaving room for the key
/// digest and the format suffix inside a filesystem's 255-byte name limit.
const MAX_KEY_CHARS: usize = 128;

/// How many characters the key digest contributes to a cache file name: an MD5
/// in lowercase hexadecimal.
const DIGEST_CHARS: usize = 32;

/// Downloaded book files under one directory, holding at most `budget_bytes`
/// of them.
///
/// A file is named after its sanitized key and its format, so the same book in
/// two formats is two entries. The cache remembers the order readers asked for
/// entries in memory, seeded from file modification times when it is built, and
/// evicts the least recently used entry whenever a write takes the directory
/// over its budget.
#[derive(Debug)]
pub struct BookCache {
    /// The directory every cached book lives in.
    root: PathBuf,
    /// The most bytes the directory may hold.
    budget_bytes: u64,
    /// The order entries were last asked for, for eviction. Held only for the
    /// in-memory index: a reader that marks an access never waits for a write's
    /// directory scan or its deletions (review fix for PR #1166, finding 6).
    usage: Mutex<Usage>,
    /// The one write at a time that scans the directory and evicts. It is held
    /// across that scan and its deletions, so two writes over the budget cannot
    /// each delete the file the other just published, and no reader takes it.
    publishing: Mutex<()>,
}

impl BookCache {
    /// Opens the book cache under `<cache_dir>/opds/books/`, creating the
    /// directory when it does not exist.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::Io`] when the cache directory cannot be read or
    /// created.
    pub fn new(cache_dir: &Path, budget_bytes: u64) -> Result<Self, OpdsError> {
        let root = cache_dir.join("opds").join("books");
        std::fs::create_dir_all(&root)?;
        let cache = Self {
            root,
            budget_bytes,
            usage: Mutex::new(Usage::default()),
            publishing: Mutex::new(()),
        };
        cache.seed_usage()?;
        Ok(cache)
    }

    /// The directory every cached book lives in.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Writes `data` to the cache and returns the file it landed in, evicting
    /// least recently used entries until the directory fits the budget.
    ///
    /// The book just written is never evicted by its own write, even when it
    /// alone is larger than the budget: the caller gets the file it asked for.
    ///
    /// The bytes are written beside the real path and renamed over it, so a
    /// short write never leaves a truncated book the cache counts as a hit.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::Io`] when the cache directory or the file cannot be
    /// written, or when an entry cannot be evicted.
    pub fn put(&self, key: &str, format: BookFormat, data: &[u8]) -> Result<PathBuf, OpdsError> {
        let path = self.path(key, format);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        write_atomically(&path, data)?;
        self.record_write(path, &file_name(key, format))
    }

    /// Moves a file already on disk into the cache and returns the file it
    /// landed in, evicting least recently used entries until the directory fits
    /// the budget.
    ///
    /// The source is renamed into place when it shares a filesystem with the
    /// cache, and copied beside the real path and renamed over it when it does
    /// not, so a download of any size never passes through memory and a short
    /// copy never leaves a truncated book the cache counts as a hit. The source
    /// file is gone once this returns `Ok`.
    ///
    /// The book just moved in is never evicted by its own write, even when it
    /// alone is larger than the budget: the caller gets the file it asked for.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::Io`] when the cache directory or the file cannot be
    /// written, when the source cannot be moved or copied, or when an entry
    /// cannot be evicted.
    pub fn put_file(
        &self,
        key: &str,
        format: BookFormat,
        source: &Path,
    ) -> Result<PathBuf, OpdsError> {
        let path = self.path(key, format);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        move_into_place(source, &path)?;
        self.record_write(path, &file_name(key, format))
    }

    /// The file holding this book, when the cache has it, counted as an access
    /// so eviction keeps it longer.
    #[must_use]
    pub fn get(&self, key: &str, format: BookFormat) -> Option<PathBuf> {
        let path = self.file(key, format)?;
        self.usage().touch(&file_name(key, format));
        Some(path)
    }

    /// The file holding this book, when the cache has it, without counting an
    /// access: a caller that only needs the path for the file's own identity
    /// takes no lock, so it never waits for a write's eviction.
    #[must_use]
    pub fn file(&self, key: &str, format: BookFormat) -> Option<PathBuf> {
        let path = self.path(key, format);
        path.is_file().then_some(path)
    }

    /// Whether the cache holds this book, without counting an access.
    #[must_use]
    pub fn contains(&self, key: &str, format: BookFormat) -> bool {
        self.path(key, format).is_file()
    }

    /// How many bytes the cache holds: `0` when the directory cannot be read,
    /// since the count only sizes eviction.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.entries()
            .map_or(0, |entries| entries.iter().map(|entry| entry.len).sum())
    }

    /// Deletes the whole cache directory, cached books and all.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::Io`] when the directory exists but cannot be
    /// removed.
    pub fn purge(&self) -> Result<(), OpdsError> {
        let _publishing = self.publish();
        self.usage().stamps.clear();
        match std::fs::remove_dir_all(&self.root) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(OpdsError::Io(error)),
        }
    }

    /// The file this book and format name inside the cache root.
    fn path(&self, key: &str, format: BookFormat) -> PathBuf {
        self.root.join(file_name(key, format))
    }

    /// Records a write that landed in `path` under the cache file `name` and
    /// evicts down to the budget, never removing the file it just published.
    ///
    /// The write holds the publishing lock across the scan and the deletions it
    /// rules, so two writes over the budget cannot each delete the file the
    /// other just returned. The usage index is taken for the stamp alone and
    /// handed on as a copy, so a reader marking its own access never waits for
    /// the filesystem work (review fix for PR #1166, finding 6).
    fn record_write(&self, path: PathBuf, name: &str) -> Result<PathBuf, OpdsError> {
        let _publishing = self.publish();
        let stamps = {
            let mut usage = self.usage();
            usage.touch(name);
            usage.stamps.clone()
        };
        self.evict(&stamps, name)?;
        Ok(path)
    }

    /// Dates every file already in the directory by its modification time, so a
    /// cache left by an earlier run evicts its oldest files first.
    fn seed_usage(&self) -> Result<(), OpdsError> {
        let entries = self.entries()?;
        let mut usage = self.usage();
        usage.stamps.clear();
        usage.clock = 0;
        for entry in entries {
            let stamp = entry.written_millis;
            usage.clock = usage.clock.max(stamp);
            usage.stamps.insert(entry.name, stamp);
        }
        Ok(())
    }

    /// Removes least recently used entries until the directory fits the budget,
    /// never removing `keep`.
    ///
    /// `stamps` is the usage index as the caller's write left it, and the
    /// caller holds the publishing lock: choosing the entries and removing them
    /// has to be one step, or two writes over the budget would each delete the
    /// file the other just committed.
    fn evict(&self, stamps: &HashMap<String, u64>, keep: &str) -> Result<(), OpdsError> {
        let mut entries: Vec<(u64, CachedFile)> = self
            .entries()?
            .into_iter()
            .map(|entry| {
                // A file the index holds no stamp for is one a write published
                // a moment ago and has not dated yet: it is the newest thing in
                // the directory, and reading it as the oldest would delete the
                // very file another write is about to return.
                let stamp = stamps.get(&entry.name).copied().unwrap_or(u64::MAX);
                (stamp, entry)
            })
            .collect();
        let mut total: u64 = entries.iter().map(|(_, entry)| entry.len).sum();
        if total <= self.budget_bytes {
            return Ok(());
        }
        entries.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| left.1.name.cmp(&right.1.name))
        });
        for (_, entry) in entries {
            if total <= self.budget_bytes {
                break;
            }
            if entry.name == keep {
                continue;
            }
            match std::fs::remove_file(self.root.join(&entry.name)) {
                Ok(()) => total = total.saturating_sub(entry.len),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    total = total.saturating_sub(entry.len);
                }
                Err(error) => return Err(OpdsError::Io(error)),
            }
        }
        Ok(())
    }

    /// Every cached book file the directory holds, dated by its modification
    /// time. A write still on its way in is not one: evicting another writer's
    /// temp file would fail the very write the cache exists to serve.
    fn entries(&self) -> Result<Vec<CachedFile>, OpdsError> {
        let listing = match std::fs::read_dir(&self.root) {
            Ok(listing) => listing,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(OpdsError::Io(error)),
        };
        let mut files = Vec::new();
        for entry in listing {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.ends_with(TEMPORARY_SUFFIX) {
                continue;
            }
            let metadata = entry.metadata()?;
            if metadata.is_file() {
                files.push(CachedFile {
                    name,
                    len: metadata.len(),
                    written_millis: written_millis(&metadata),
                });
            }
        }
        Ok(files)
    }

    /// The usage index, taken back from a panic that poisoned it: an access
    /// stamp is an ordering hint, never a correctness invariant.
    fn usage(&self) -> MutexGuard<'_, Usage> {
        self.usage.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The publishing lock, taken back from a panic that poisoned it for the
    /// same reason: it orders one write's eviction against another's.
    fn publish(&self) -> MutexGuard<'_, ()> {
        self.publishing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// The order cache files were last asked for.
#[derive(Debug, Default)]
struct Usage {
    /// The stamp of the most recent access handed out.
    clock: u64,
    /// The most recent access stamp of each cache file name.
    stamps: HashMap<String, u64>,
}

impl Usage {
    /// Records one access of a cache file, so eviction sees it as the newest.
    fn touch(&mut self, name: &str) {
        self.clock += 1;
        let stamp = self.clock;
        self.stamps.insert(name.to_owned(), stamp);
    }
}

/// One file the cache directory holds.
#[derive(Debug)]
struct CachedFile {
    /// The file name inside the cache root.
    name: String,
    /// Its length in bytes.
    len: u64,
    /// When it was written, in Unix milliseconds; `0` when the filesystem does
    /// not say.
    written_millis: u64,
}

/// `metadata`'s modification time in Unix milliseconds, `0` when the platform
/// or the filesystem does not report one.
fn written_millis(metadata: &std::fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Moves `source` onto `path`: by rename when the two share a filesystem, and by
/// a copy through a sibling temp file when they do not, so a reader sees the
/// previous book or the whole new one, never half a download.
fn move_into_place(source: &Path, path: &Path) -> Result<(), OpdsError> {
    if std::fs::rename(source, path).is_ok() {
        return Ok(());
    }
    let temporary = temporary_path(path);
    let copied = std::fs::copy(source, &temporary).and_then(|_| std::fs::rename(&temporary, path));
    match copied {
        Ok(()) => {
            let _ = std::fs::remove_file(source);
            Ok(())
        }
        Err(error) => {
            let _ = std::fs::remove_file(&temporary);
            Err(OpdsError::Io(error))
        }
    }
}

/// The cache file name a book key and format resolve to: the sanitized key, the
/// digest of the whole key, and the format.
///
/// Every character that is not alphanumeric, `-`, or `_` becomes `_`, so a
/// hostile key can neither leave the cache directory nor name a hidden file,
/// and a key of nothing at all still names one file.
///
/// The sanitized prefix is lossy, so it does not identify a book on its own: it
/// maps every other character to one `_` and stops at `MAX_KEY_CHARS`. The
/// digest of the whole key is what keeps two such keys in two files, so a book
/// the cache reports as present is the one its key names.
fn file_name(key: &str, format: BookFormat) -> String {
    let mut name = String::with_capacity(MAX_KEY_CHARS + DIGEST_CHARS + 5);
    for character in key.chars().take(MAX_KEY_CHARS) {
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            name.push(character);
        } else {
            name.push('_');
        }
    }
    if name.is_empty() {
        name.push('_');
    }
    name.push('-');
    name.push_str(&hex(&Md5::digest(key.as_bytes())));
    name.push('.');
    name.push_str(format.slug());
    name
}
