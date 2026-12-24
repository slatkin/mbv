//! The OPDS Service's local reading state (change `add-opds-ebook-reader`,
//! design D4 and D8): the cache the catalog's downloads live in, the reading
//! positions this device recorded, and the progress updates waiting to be
//! pushed to the server's `KOSync` endpoint.
//!
//! Neither store is built at launch. Both open on first use from the configured
//! cache and state directories, so a Client that never opens a book touches no
//! file, and a Service replacement or removal purges the directories themselves
//! and clears this state.

use mbv_opds::{BookCache, KosyncProgress, LocalProgress, ReadingProgressStore};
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
    /// The bounded book cache under `<cache_dir>/opds/books/`.
    pub(in crate::app) books: Option<BookCache>,
    /// The reading-progress document under `<state_dir>/opds/progress.json`.
    pub(in crate::app) progress: Option<ReadingProgressStore>,
    /// The progress updates one reading has produced and not yet uploaded.
    pub(in crate::app) uploads: OpdsKosyncUploads,
}

impl OpdsLibraryState {
    /// Open the book cache when it is not open yet. A directory that cannot be
    /// created leaves it closed, so a download reports the failure instead of
    /// writing somewhere else.
    pub(in crate::app) fn ensure_books(&mut self) {
        if self.books.is_some() {
            return;
        }
        if let Ok(cache) =
            BookCache::new(&mbv_config::cache_dir(), mbv_opds::DEFAULT_BOOK_CACHE_BYTES)
        {
            self.books = Some(cache);
        }
    }

    /// Open the reading-progress store when it is not open yet. A document this
    /// build cannot read leaves the store closed rather than starting an empty
    /// one over the reader's positions.
    pub(in crate::app) fn ensure_progress(&mut self) {
        if self.progress.is_some() {
            return;
        }
        if let Ok(store) = ReadingProgressStore::new(&mbv_config::state_dir()) {
            self.progress = Some(store);
        }
    }

    /// Forget both stores and the pending uploads: a Service replacement or a
    /// removal purges the directories, so the handles must not outlive them.
    pub(in crate::app) fn clear(&mut self) {
        self.books = None;
        self.progress = None;
        self.uploads.clear();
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
    let state_dir = mbv_config::state_dir();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in state_dir.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{KOSYNC_DEVICE}-{hash:016x}")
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
