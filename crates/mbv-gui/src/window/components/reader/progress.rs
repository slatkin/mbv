//! Where the reader is in its book and how far through it that is (design D8
//! of `add-opds-ebook-reader`): the position a chapter scroll or a page turn
//! names, the percentage the toolbar paints and the core stores, and the idle
//! debounce that keeps a scroll from reporting every frame.
//!
//! Nothing here reads a clock of its own: [`ProgressDebounce`] takes the
//! window's [`Clock`], so a test injects `RecordingClock` and no test waits.

use std::time::Duration;

use num_traits::ToPrimitive as _;

use crate::window::clock::{Clock, TimerId};

/// The idle time a scroll waits before its position is reported (design D8):
/// a reader that keeps scrolling reports once it stops. A chapter change, a
/// page jump, and a close report at once instead.
pub const PROGRESS_IDLE: Duration = Duration::from_secs(3);

/// Where the reader shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReadingPosition {
    /// An EPUB: the document in the reading order, and the fraction of that
    /// document's scroll range the reader sits at.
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
}

impl Default for ReadingPosition {
    /// The top of the book.
    fn default() -> Self {
        Self::chapter(0)
    }
}

impl ReadingPosition {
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

    /// The chapter this position names, `None` for a page position.
    #[must_use]
    pub const fn spine_idx(self) -> Option<usize> {
        match self {
            Self::Chapter { spine_idx, .. } => Some(spine_idx),
            Self::Page { .. } => None,
        }
    }

    /// The page this position names, `None` for a chapter position.
    #[must_use]
    pub const fn page_index(self) -> Option<usize> {
        match self {
            Self::Page { page_idx } => Some(page_idx),
            Self::Chapter { .. } => None,
        }
    }
}

/// How far through a book a chapter position is (design D8): each document's
/// share of the book is its share of the spine's bytes, and the document's own
/// scroll fraction fills the rest.
///
/// A spine this build cannot measure — every document empty, or an index past
/// the last one — reports the top of the book.
#[must_use]
pub fn epub_percentage(spine_bytes: &[u64], spine_idx: usize, scroll_fraction: f64) -> f64 {
    let total: u64 = spine_bytes.iter().sum();
    if total == 0 {
        return 0.0;
    }
    let behind: u64 = spine_bytes.iter().take(spine_idx).sum();
    let inside = spine_bytes.get(spine_idx).copied().unwrap_or(0);
    let fraction = scroll_fraction.clamp(0.0, 1.0);
    let read = behind.to_f64().unwrap_or(0.0) + inside.to_f64().unwrap_or(0.0) * fraction;
    (read / total.to_f64().unwrap_or(1.0)).clamp(0.0, 1.0)
}

/// How far through a page book `page_idx` is (design D8): the pages before it
/// out of the pages it could turn to. A book of one page, or of none, reports
/// nothing read.
#[must_use]
pub fn page_percentage(page_idx: usize, page_count: usize) -> f64 {
    let last = page_count.saturating_sub(1);
    if last == 0 {
        return 0.0;
    }
    let page = page_idx.min(last);
    (page.to_f64().unwrap_or(0.0) / last.to_f64().unwrap_or(1.0)).clamp(0.0, 1.0)
}

/// One reading position and how far through the book it is (design D8): what
/// the toolbar paints and what the core records for `KOSync`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadingProgress {
    /// Where the reader shows.
    pub position: ReadingPosition,
    /// How far through the book, `0.0` to `1.0`.
    pub percentage: f64,
}

/// Why the reader reports a position (design D8): a scroll waits for the
/// reader to stop, and a chapter change, a page jump, or a close reports at
/// once so the core's own upload reads the position the reader left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressKind {
    /// A step through a chapter's scroll range.
    Scroll,
    /// A chapter change, a page turn, or a jump from the table of contents.
    Jump,
    /// The reader closing, which flushes what waited.
    Close,
}

/// What the reader reports: where it is, and why it moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProgressReport {
    /// The position and its percentage.
    pub progress: ReadingProgress,
    /// Why the reader is reporting it.
    pub kind: ProgressKind,
}

/// The idle debounce over the window's [`Clock`] (design D8): a scroll parks
/// the position and arms the idle timer afresh, and a jump or a close takes
/// it at once.
///
/// A timer whose report has already been taken answers nothing, so a cancelled
/// or superseded timer never reports a position twice.
#[derive(Debug, Default)]
pub struct ProgressDebounce {
    /// The position waiting for the idle timer.
    pending: Option<ReadingProgress>,
    /// The idle timer the wait rides, `None` while nothing waits.
    armed: Option<TimerId>,
}

impl ProgressDebounce {
    /// A debounce with nothing waiting.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes one report and answers what it owes now: a scroll answers
    /// nothing until the reader stops, and a jump or a close answers the
    /// position that waited, so its caller reports it at once (design D8).
    pub fn record(&mut self, report: ProgressReport, clock: &dyn Clock) -> Option<ReadingProgress> {
        self.cancel(clock);
        self.pending = Some(report.progress);
        match report.kind {
            ProgressKind::Scroll => {
                self.armed = Some(clock.after(PROGRESS_IDLE));
                None
            }
            ProgressKind::Jump | ProgressKind::Close => self.pending.take(),
        }
    }

    /// What the idle timer `timer` flushed: the position that waited, when
    /// `timer` is the one armed. Any other timer answers nothing.
    pub fn due(&mut self, timer: TimerId) -> Option<ReadingProgress> {
        if self.armed != Some(timer) {
            return None;
        }
        self.armed = None;
        self.pending.take()
    }

    /// Whether a position waits for its report.
    #[must_use]
    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    /// The idle timer the waiting position rides, `None` while nothing waits:
    /// the window consumes the timer's id when it lands and takes what the wait
    /// owed through [`ProgressDebounce::due`].
    #[must_use]
    pub fn armed(&self) -> Option<TimerId> {
        self.armed
    }

    /// Cancels the idle timer a wait rode, so a superseded wait reports
    /// nothing.
    fn cancel(&mut self, clock: &dyn Clock) {
        if let Some(armed) = self.armed.take() {
            clock.cancel(armed);
        }
    }
}
