//! The OPDS Service's local reading state (change `add-opds-ebook-reader`,
//! design D4 and D8): the cache the catalog's downloads live in, the reading
//! positions this device recorded, and the progress updates waiting to be
//! pushed to the server's `KOSync` endpoint.
//!
//! Neither store is built at launch. Both open on first use from the configured
//! cache and state directories, so a Client that never opens a book touches no
//! file, and a Service replacement or removal purges the directories themselves
//! and clears this state. The book cache opens on the worker that first needs it
//! (review fix for PR #1166, findings 6 and 7), never on the core thread.

use mbv_opds::{
    BookCache, BookFormat, KosyncProgress, LocalProgress, OpdsError, ReadingProgressStore,
};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How long one reading-progress update waits for the next before it is
/// uploaded (design D8): scrolling and page turns inside the window coalesce
/// into one `KOSync` write, and a chapter change, a page jump, or a close
/// flushes the pending update at once.
pub(in crate::app) const KOSYNC_UPLOAD_IDLE: Duration = Duration::from_secs(3);

/// The device name every progress record this Client writes carries.
pub(in crate::app) const KOSYNC_DEVICE: &str = "mbv";

/// The OPDS Service's local reading state: the downloaded books, the recorded
/// positions, and the uploads waiting on the idle timer.
#[derive(Debug, Default)]
pub(in crate::app) struct OpdsLibraryState {
    /// The bounded book cache under `<cache_dir>/opds/books/`, one handle every
    /// worker shares (change `add-opds-ebook-reader`, review fix for PR #1166,
    /// findings 6 and 7): the worker that first needs it opens it, so no core
    /// thread step creates, scans, or locks the directory.
    pub(in crate::app) books: BookCacheHandle,
    /// The reading-progress document under `<state_dir>/opds/progress.json`, one
    /// shared handle for the same reason.
    pub(in crate::app) progress: Option<Arc<ReadingProgressStore>>,
    /// The gate the downloads of the Service generation this state belongs to
    /// publish through (change `add-opds-ebook-reader`, review fix for PR #1166,
    /// finding 9): the purge of a replacement or a removal cancels it first, and
    /// the next setup gets a fresh one.
    pub(in crate::app) publish: Arc<OpdsPublishGate>,
    /// The progress updates one reading has produced and not yet uploaded.
    pub(in crate::app) uploads: OpdsKosyncUploads,
    /// The book the reader has open, `None` while the window has opened none
    /// (design D4).
    pub(in crate::app) reader: Option<OpdsReaderBook>,
    /// The position the open book's reading starts at (design D8): the record
    /// the open settled, carried to the reader's mount. The top of the book
    /// while no record was settled yet.
    pub(in crate::app) reader_position: OpdsReadingPosition,
    /// Whether the open reading has moved since it opened (design D8, fix for
    /// PR #1166): a position the reader reports that names another place than
    /// [`OpdsLibraryState::reader_position`] sets it, and a `KOSync` answer
    /// that lands after it moves nothing — the reader already left the place
    /// the answer would settle.
    pub(in crate::app) reader_moved: bool,
    /// The serial of the Read that opened the book now on display (design D4,
    /// fix for PR #1166): bumped by every Read that opens a book, so the window
    /// shows the reader again for a Read it has not shown yet and a settled
    /// position alone never lifts the reader over a screen that took its slot.
    pub(in crate::app) reader_serial: u64,
    /// The book a worker is settling the reading position of, with the serial
    /// its answer must still carry: a later open takes over, so a late answer
    /// never moves the reader it no longer shows.
    pub(in crate::app) reconciling: Option<OpdsOpening>,
    /// The book a worker is opening for the reader, with the serial its answer
    /// must still carry: a second press on the same book starts no second
    /// download, and a press on another book takes over.
    pub(in crate::app) opening: Option<OpdsOpening>,
    /// The serial the next read-path request takes. It never resets, so a
    /// completion a Service clear outlived can never name a later request.
    pub(in crate::app) next_read_request: u64,
}

/// The book cache the Service's workers share (change `add-opds-ebook-reader`,
/// review fix for PR #1166, findings 6 and 7): the first worker that needs it
/// opens it, and every later worker and the reading state share that one
/// instance, so the usage order eviction reads stays one order.
#[derive(Debug, Clone, Default)]
pub(in crate::app) struct BookCacheHandle {
    /// The cache once a worker opened it.
    cache: Arc<OnceLock<Arc<BookCache>>>,
}

impl BookCacheHandle {
    /// The cache, opened here when no worker opened one yet.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::Io`] when the cache directory cannot be read or
    /// created.
    pub(in crate::app) fn open(&self) -> Result<Arc<BookCache>, OpdsError> {
        if let Some(cache) = self.cache.get() {
            return Ok(Arc::clone(cache));
        }
        let opened = BookCache::new(&mbv_config::cache_dir(), mbv_opds::DEFAULT_BOOK_CACHE_BYTES)?;
        // Two workers can open one at once: both name one directory and one
        // budget, so either instance is the cache, and the first one shared is
        // the one every later caller reads.
        Ok(Arc::clone(self.cache.get_or_init(|| Arc::new(opened))))
    }
}

/// The gate one Service generation's book downloads publish through (change
/// `add-opds-ebook-reader`, review fix for PR #1166, finding 9): a worker claims
/// it to move a download into the cache, and a replacement or a removal cancels
/// it under the same lock, so the purge that follows never races a publish and a
/// book of the removed server can never land after it.
#[derive(Debug, Default)]
pub(in crate::app) struct OpdsPublishGate {
    /// Whether the Service generation this gate belongs to was replaced or
    /// removed, held by whichever step is publishing or cancelling.
    cancelled: Mutex<bool>,
}

impl OpdsPublishGate {
    /// The right to publish one file, `None` once this generation was replaced
    /// or removed. The claim holds the gate until it is dropped, so the cancel
    /// that follows waits for the publish in flight instead of running beside
    /// it.
    pub(in crate::app) fn claim(&self) -> Option<MutexGuard<'_, bool>> {
        let cancelled = self.lock();
        (!*cancelled).then_some(cancelled)
    }

    /// Refuse every later claim, waiting for a publish already claimed to
    /// finish: the purge that follows this runs with nothing of the generation
    /// on its way into the cache.
    pub(in crate::app) fn cancel(&self) {
        *self.lock() = true;
    }

    /// The gate, taken back from a panic that poisoned it: it orders one publish
    /// against one purge, and a panic leaves it as it was.
    fn lock(&self) -> MutexGuard<'_, bool> {
        self.cancelled
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// One read-path request in flight and the book it names: the open a worker is
/// running, and the reading position a worker is settling (design D4, D8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct OpdsOpening {
    /// The serial the request was issued under.
    pub(in crate::app) request: u64,
    /// The book's stable catalog id.
    pub(in crate::app) book_id: String,
    /// The format the book opens.
    pub(in crate::app) format: BookFormat,
}

/// The book the reader has open (design D4): the identity its reading progress
/// is recorded under, the title the toolbar paints, the format its bytes open
/// as, and the bytes themselves.
#[derive(Debug, Clone)]
pub struct OpdsReaderBook {
    /// The book's stable catalog id.
    pub book_id: String,
    /// The title the reader's toolbar paints.
    pub title: String,
    /// The format the bytes open as.
    pub format: BookFormat,
    /// The container's bytes, one shared handle so a projection clones a
    /// pointer and never a book.
    pub bytes: Arc<Vec<u8>>,
    /// The `KOReader` partial MD5 of the bytes: the document identity the
    /// progress record and its `KOSync` upload carry (design D8).
    pub partial_md5: String,
}

/// Where a reader is, as its progress record stores it (design D8): no saved
/// position yet (`Start`), the EPUB spine document and its scroll fraction, the
/// PDF or CBZ page, or — for a record that names neither — how far through the
/// whole book the reading is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum OpdsReadingPosition {
    /// No reading position recorded yet: open at the book's natural starting
    /// point (the first content chapter of an EPUB, or page 0 of a PDF or CBZ).
    #[default]
    Start,
    /// An EPUB: the document in the reading order, and how far through its
    /// scroll range the reader sits.
    Chapter {
        /// The index of the chapter in the spine.
        spine_idx: usize,
        /// How far through the chapter's scroll range, `0.0` to `1.0`.
        scroll_fraction: f64,
    },
    /// A PDF or CBZ: the page in the document's order.
    Page {
        /// The index of the page in the document's order.
        page_idx: usize,
    },
    /// A record that names no chapter and no page: how far through the whole
    /// book the reading is, which the reader resolves into a place once it has
    /// measured the book (design D8).
    Fraction {
        /// How far through the book, `0.0` to `1.0`.
        fraction: f64,
    },
}

impl OpdsReadingPosition {
    /// The position at the top of the chapter `spine_idx`.
    #[must_use]
    pub const fn chapter(spine_idx: usize) -> Self {
        Self::Chapter {
            spine_idx,
            scroll_fraction: 0.0,
        }
    }

    /// The position on the page `page_idx`.
    #[must_use]
    pub const fn page(page_idx: usize) -> Self {
        Self::Page { page_idx }
    }

    /// The spine document this position names, `None` for a page or unresolved
    /// position.
    #[must_use]
    pub const fn spine_idx(self) -> Option<usize> {
        match self {
            Self::Chapter { spine_idx, .. } => Some(spine_idx),
            Self::Start | Self::Page { .. } | Self::Fraction { .. } => None,
        }
    }

    /// How far through the spine document this position sits, `None` for a
    /// page or unresolved position.
    #[must_use]
    pub fn scroll_fraction(self) -> Option<f64> {
        match self {
            Self::Chapter {
                scroll_fraction, ..
            } => Some(scroll_fraction),
            Self::Start | Self::Page { .. } | Self::Fraction { .. } => None,
        }
    }

    /// The page this position names, `None` for a chapter or unresolved
    /// position.
    #[must_use]
    pub const fn page_index(self) -> Option<usize> {
        match self {
            Self::Start | Self::Chapter { .. } | Self::Fraction { .. } => None,
            Self::Page { page_idx } => Some(page_idx),
        }
    }

    /// The position the share `fraction` of the whole book falls in, before a
    /// reader has measured the book (design D8).
    #[must_use]
    pub const fn fraction(fraction: f64) -> Self {
        Self::Fraction { fraction }
    }
}

impl OpdsLibraryState {
    /// Open the reading-progress store when it is not open yet. A document this
    /// build cannot read leaves the store closed rather than starting an empty
    /// one over the reader's positions.
    pub(in crate::app) fn ensure_progress(&mut self) {
        if self.progress.is_some() {
            return;
        }
        if let Ok(store) = ReadingProgressStore::new(&mbv_config::state_dir()) {
            self.progress = Some(Arc::new(store));
        }
    }

    /// Forget both stores, the pending uploads, and the book on display: a
    /// Service replacement or a removal purges the directories, so the handles
    /// on them must not outlive them. The read serial keeps counting, so a
    /// completion the clear outlived can never name a later request.
    ///
    /// The publish gate is cancelled before the handles go (change
    /// `add-opds-ebook-reader`, review fix for PR #1166, finding 9): a download
    /// of this generation either published already or finds the gate shut, so
    /// the purge that follows removes every book this setup owned. A fresh gate
    /// takes the next setup's downloads.
    pub(in crate::app) fn clear(&mut self) {
        self.publish.cancel();
        self.publish = Arc::new(OpdsPublishGate::default());
        self.books = BookCacheHandle::default();
        self.progress = None;
        self.uploads.clear();
        self.reader = None;
        self.reader_position = OpdsReadingPosition::default();
        self.reader_moved = false;
        self.reconciling = None;
        self.opening = None;
    }
}

/// The `KOSync` upload queue (design D8): the newest position of the reading in
/// progress, waiting out [`KOSYNC_UPLOAD_IDLE`] before it is pushed. Only the
/// latest position is kept, so a burst of scrolling uploads once, and the
/// server never receives a position the reader already left.
#[derive(Debug, Default)]
pub(in crate::app) struct OpdsKosyncUploads {
    /// The body the next upload sends, replaced by every newer position.
    pending: Option<KosyncProgress>,
    /// When the pending body may be sent; `None` while nothing waits.
    due_at: Option<Instant>,
}

impl OpdsKosyncUploads {
    /// Record the position `body` carries, due [`KOSYNC_UPLOAD_IDLE`] after
    /// `now`. A body already waiting is replaced and its deadline restarted,
    /// which is what makes the timer an idle one.
    pub(in crate::app) fn enqueue(&mut self, body: KosyncProgress, now: Instant) {
        self.pending = Some(body);
        self.due_at = Some(now + KOSYNC_UPLOAD_IDLE);
    }

    /// The instant the pending body is due, while one waits. A passed instant
    /// stays armed until the flush takes the body.
    pub(in crate::app) fn next_due(&self) -> Option<Instant> {
        self.due_at
    }

    /// Take the pending body once its idle window has passed at `now`.
    pub(in crate::app) fn take_due(&mut self, now: Instant) -> Option<KosyncProgress> {
        if self.due_at.is_some_and(|due_at| now >= due_at) {
            self.take()
        } else {
            None
        }
    }

    /// Take the pending body now, whatever the deadline: the flush a chapter
    /// change, a page jump, or a close asks for.
    pub(in crate::app) fn take(&mut self) -> Option<KosyncProgress> {
        self.due_at = None;
        self.pending.take()
    }

    /// Put a body back after an upload it could not start, keeping its place
    /// in the queue and leaving it due at once.
    pub(in crate::app) fn requeue(&mut self, body: KosyncProgress) {
        self.pending = Some(body);
        self.due_at = Some(Instant::now());
    }

    /// Forget the pending upload: the reading it belonged to is gone.
    pub(in crate::app) fn clear(&mut self) {
        self.pending = None;
        self.due_at = None;
    }
}

/// The `progress` token one recorded position uploads (design D8): `mbv:page:{idx}`
/// for a PDF or CBZ, and `mbv:epub:{spine}:{scroll_bp}` for an EPUB, whose
/// scroll offset prints in basis points.
#[must_use]
pub(in crate::app) fn kosync_position_token(position: &LocalProgress) -> String {
    if let Some(page) = position.page_index {
        return format!("mbv:page:{page}");
    }
    let spine = position.epub_spine_idx.unwrap_or(0);
    let fraction = position.epub_scroll_fraction.unwrap_or(0.0);
    // A chapter measured as zero bytes leaves the fraction undefined; the
    // chapter's own start is the position it then reports.
    let fraction = if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    };
    let basis_points = fraction * 10_000.0;
    format!("mbv:epub:{spine}:{basis_points:.0}")
}

/// The stable identity of this installation, as a `KOSync` record's
/// `device_id`: the device name and a hash of the state directory the Client
/// reads and writes, so two installations syncing one server stay distinct
/// while each reports one id across runs.
#[must_use]
pub(in crate::app) fn kosync_device_id() -> String {
    let hash = fnv1a(&mbv_config::state_dir().to_string_lossy());
    format!("{KOSYNC_DEVICE}-{hash:016x}")
}

/// 64-bit FNV-1a over `value`: the short, path-safe identity a book id or a
/// state directory names itself by, without carrying the string's own
/// characters into a file name or a wire field.
#[must_use]
pub(in crate::app) fn fnv1a(value: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

impl crate::app::App {
    /// The reading progress this device recorded for the book `id` in
    /// `format`, as a rounded percentage, `None` while it recorded none (change
    /// `add-opds-ebook-reader`, design D8). The store opens when a book is read,
    /// so a paint never touches a file: a store that is closed holds no record.
    #[must_use]
    pub fn opds_progress_percent(&self, id: &str, format: mbv_opds::BookFormat) -> Option<u8> {
        let percentage = self
            .opds_library
            .progress
            .as_ref()?
            .get(id, format)?
            .percentage
            .clamp(0.0, 1.0);
        // The rounded percentage, searched rather than cast: a position under
        // half a percent paints no indicator, because "0%" says nothing.
        (1..=100_u8)
            .rev()
            .find(|step| f64::from(*step) / 100.0 <= percentage + 0.005)
    }
}
