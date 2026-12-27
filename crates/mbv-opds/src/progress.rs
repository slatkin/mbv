//! The local reading-progress store: every book's last position in one JSON
//! document under `<state_dir>/opds/progress.json`, replaced atomically on every
//! write, and the reconciliation rule that settles it against `KOSync`.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::atomic::write_atomically;
use crate::{BookFormat, KosyncPlace, KosyncProgress, OpdsError, kosync_place};

/// The document layout this build writes.
const DOCUMENT_VERSION: u32 = 1;

/// One book's reading position as this device recorded it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalProgress {
    /// The book file's `KOReader` partial MD5: the identity `KOSync` syncs by.
    pub partial_md5: String,
    /// How far through the book the position is, `0.0` to `1.0`.
    pub percentage: f64,
    /// The EPUB spine chapter the position is in.
    pub epub_spine_idx: Option<u64>,
    /// How far through that chapter the position is, `0.0` to `1.0`.
    pub epub_scroll_fraction: Option<f64>,
    /// The PDF or CBZ page the position is on.
    pub page_index: Option<u64>,
    /// When this device recorded the position, in Unix seconds.
    pub updated_at_unix: i64,
}

/// Which reading position a book opens at, and which side still has to be told
/// about it.
#[derive(Debug, Clone, PartialEq)]
pub enum ReconcileResult {
    /// Both sides hold the same instant of the record, so the local position
    /// already matches the server's: open there and push nothing.
    UseLocal(LocalProgress),
    /// The server's position is newer: save it locally and open there.
    UseRemote(LocalProgress),
    /// The local position is newer, or the server holds none: keep it and push
    /// it to the server.
    PushLocal(LocalProgress),
    /// Neither side holds a position: open at the start of the book.
    Default,
}

/// Every book's local reading position, persisted as one JSON document.
///
/// The records live in memory and every write replaces the whole document, so a
/// reader that crashes mid-write keeps the position it held before.
#[derive(Debug)]
pub struct ReadingProgressStore {
    /// The document every write replaces.
    path: PathBuf,
    /// The records the document holds.
    books: Mutex<BTreeMap<String, LocalProgress>>,
}

impl ReadingProgressStore {
    /// Opens the store under `<state_dir>/opds/progress.json`, reading the
    /// records it holds.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::Io`] when the document exists but cannot be read,
    /// and [`OpdsError::Json`] when it is not the document this build writes.
    pub fn new(state_dir: &Path) -> Result<Self, OpdsError> {
        let path = state_dir.join("opds").join("progress.json");
        let books = load(&path)?;
        Ok(Self {
            path,
            books: Mutex::new(books),
        })
    }

    /// The document this store reads and writes.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// This book's recorded position, when the store holds one.
    #[must_use]
    pub fn get(&self, book_id: &str, format: BookFormat) -> Option<LocalProgress> {
        self.books().get(&key(book_id, format)).cloned()
    }

    /// Records this book's position and writes the whole document, replacing it
    /// atomically: a crash leaves the previous document, never half of a new
    /// one.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::Io`] when the document cannot be written, and
    /// [`OpdsError::Json`] when it cannot be serialized. A failed write leaves
    /// the store holding the position it held before.
    pub fn put(
        &self,
        book_id: &str,
        format: BookFormat,
        progress: &LocalProgress,
    ) -> Result<(), OpdsError> {
        let key = key(book_id, format);
        let mut books = self.books();
        let previous = books.insert(key.clone(), progress.clone());
        if let Err(error) = self.save(&books) {
            match previous {
                Some(previous) => {
                    books.insert(key, previous);
                }
                None => {
                    books.remove(&key);
                }
            }
            return Err(error);
        }
        Ok(())
    }

    /// Forgets this book's recorded position and writes the document back.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::Io`] when the document cannot be written, and
    /// [`OpdsError::Json`] when it cannot be serialized.
    pub fn remove(&self, book_id: &str, format: BookFormat) -> Result<(), OpdsError> {
        let mut books = self.books();
        if books.remove(&key(book_id, format)).is_none() {
            return Ok(());
        }
        self.save(&books)
    }

    /// Forgets every recorded position and deletes the document.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::Io`] when the document exists but cannot be removed.
    pub fn purge(&self) -> Result<(), OpdsError> {
        self.books().clear();
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(OpdsError::Io(error)),
        }
    }

    /// Settles this device's position for one book against the one the server
    /// holds.
    ///
    /// The newer record wins: a `KOSync` record written after the local one
    /// opens the book where the server says, and a local record the server has
    /// not seen is kept and pushed. A record the server wrote at the same
    /// instant already describes the local position, so nothing is pushed, and
    /// a book neither side holds a position for opens at its start.
    ///
    /// A position taken from the server carries the chapter or page its token
    /// names, or its percentage alone when the token names neither: the reader
    /// resolves that percentage once it has measured the book.
    #[must_use]
    pub fn reconcile(
        local: Option<&LocalProgress>,
        remote: Option<&KosyncProgress>,
    ) -> ReconcileResult {
        match (local, remote) {
            (Some(local), Some(remote)) => match remote.timestamp.cmp(&local.updated_at_unix) {
                std::cmp::Ordering::Greater => ReconcileResult::UseRemote(from_remote(remote)),
                std::cmp::Ordering::Less => ReconcileResult::PushLocal(local.clone()),
                std::cmp::Ordering::Equal => ReconcileResult::UseLocal(local.clone()),
            },
            (Some(local), None) => ReconcileResult::PushLocal(local.clone()),
            (None, Some(remote)) => ReconcileResult::UseRemote(from_remote(remote)),
            (None, None) => ReconcileResult::Default,
        }
    }

    /// Writes every record to the document, replacing any document there.
    fn save(&self, books: &BTreeMap<String, LocalProgress>) -> Result<(), OpdsError> {
        let document = ProgressDocument {
            version: DOCUMENT_VERSION,
            books: books.clone(),
        };
        let body = serde_json::to_string_pretty(&document).map_err(|error| OpdsError::Json {
            detail: error.to_string(),
        })?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        write_atomically(&self.path, body.as_bytes())
    }

    /// The records, taken back from a panic that poisoned them: the document on
    /// disk is the truth either way.
    fn books(&self) -> MutexGuard<'_, BTreeMap<String, LocalProgress>> {
        self.books.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The document every record is stored in.
#[derive(Debug, Serialize, Deserialize)]
struct ProgressDocument {
    /// The layout this document was written in.
    #[serde(default = "document_version")]
    version: u32,
    /// Every book's position, keyed by [`key`].
    #[serde(default)]
    books: BTreeMap<String, LocalProgress>,
}

/// The layout a document without one is read as.
fn document_version() -> u32 {
    DOCUMENT_VERSION
}

/// Reads the document at `path`, or no records when it does not exist.
fn load(path: &Path) -> Result<BTreeMap<String, LocalProgress>, OpdsError> {
    let body = match std::fs::read_to_string(path) {
        Ok(body) => body,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(OpdsError::Io(error)),
    };
    let document: ProgressDocument =
        serde_json::from_str(&body).map_err(|error| OpdsError::Json {
            detail: error.to_string(),
        })?;
    if document.version != DOCUMENT_VERSION {
        tracing::warn!(
            version = document.version,
            "reading a progress document this build does not write"
        );
    }
    Ok(document.books)
}

/// The document key of one book in one format.
fn key(book_id: &str, format: BookFormat) -> String {
    format!("{book_id}::{}", format.slug())
}

/// The local record a `KOSync` record maps to: the same percentage, dated by the
/// server's write, and the chapter or page its token names when it names one
/// (change `add-opds-ebook-reader`, fix for PR #1166, design D8).
///
/// A token this build reads no place from leaves the percentage alone, which the
/// reader resolves once it has measured the book: the record still says how far
/// through the book the reading is, so it never opens at the start.
fn from_remote(remote: &KosyncProgress) -> LocalProgress {
    let (epub_spine_idx, epub_scroll_fraction, page_index) = match kosync_place(&remote.progress) {
        KosyncPlace::Chapter {
            spine_idx,
            scroll_fraction,
        } => (Some(spine_idx), Some(scroll_fraction), None),
        KosyncPlace::Page(page) => (None, None, Some(page)),
        KosyncPlace::Unnamed => (None, None, None),
    };
    LocalProgress {
        partial_md5: remote.document.clone(),
        percentage: remote.percentage,
        epub_spine_idx,
        epub_scroll_fraction,
        page_index,
        updated_at_unix: remote.timestamp,
    }
}
