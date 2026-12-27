//! Where the reader is in its book and how far through it that is (design D8
//! of `add-opds-ebook-reader`): the position a chapter scroll or a page turn
//! names, the percentage the toolbar paints and the core stores, and the idle
//! debounce that keeps a scroll from reporting every frame.
//!
//! Nothing here reads a clock of its own: [`ProgressDebounce`] takes the
//! window's [`Clock`], so a test injects `RecordingClock` and no test waits.

use std::time::Duration;

use mbv_client_core::OpdsReadingPosition;
use num_traits::ToPrimitive as _;

use crate::window::clock::{Clock, TimerId};

use super::{ChapterTurn, ReaderBook, turned_chapter, turned_page};

/// The idle time a scroll waits before its position is reported (design D8):
/// a reader that keeps scrolling reports once it stops. A chapter change, a
/// page jump, and a close report at once instead.
pub const PROGRESS_IDLE: Duration = Duration::from_secs(3);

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

/// The position a reader opens at, resolved against the book it shows: an
/// unread EPUB (`Start`) opens at its first content chapter (keeping `Prev` and
/// the table of contents able to visit cover and front matter), a share of the
/// whole book opens at the chapter or page its weight in the book falls in
/// (design D8), and a position of the other format names nothing this book
/// holds, so the reader opens at the book's own starting step.
#[must_use]
pub(crate) fn open_position(
    book: &ReaderBook,
    position: OpdsReadingPosition,
) -> OpdsReadingPosition {
    match position {
        OpdsReadingPosition::Start => match book {
            ReaderBook::Epub(book) => OpdsReadingPosition::chapter(book.content_start()),
            ReaderBook::Pages(_) => OpdsReadingPosition::page(0),
        },
        OpdsReadingPosition::Fraction { fraction } => match book {
            ReaderBook::Epub(book) => epub_position(book.spine_bytes(), fraction),
            ReaderBook::Pages(book) => {
                OpdsReadingPosition::page(page_position(fraction, book.page_count()))
            }
        },
        OpdsReadingPosition::Chapter { spine_idx, .. } => match book {
            ReaderBook::Epub(book) => OpdsReadingPosition::chapter(turned_chapter(
                spine_idx,
                book.spine_len(),
                ChapterTurn::Jump,
            )),
            ReaderBook::Pages(_) => OpdsReadingPosition::page(0),
        },
        OpdsReadingPosition::Page { page_idx } => match book {
            ReaderBook::Epub(book) => OpdsReadingPosition::chapter(book.content_start()),
            ReaderBook::Pages(book) => {
                OpdsReadingPosition::page(turned_page(page_idx, book.page_count(), 0))
            }
        },
    }
}

/// The report the reader hands its sink for `position` (design D8).
#[must_use]
pub(super) fn progress_of(
    book: &ReaderBook,
    position: OpdsReadingPosition,
    kind: ProgressKind,
) -> ProgressReport {
    ProgressReport {
        progress: ReadingProgress {
            position,
            percentage: book.percentage(position),
        },
        kind,
    }
}

/// The chapter the share `fraction` of the whole book falls in (design D8): the
/// inverse of [`epub_percentage`], so a record that names no chapter opens at
/// the document whose share of the spine's bytes holds the percentage, and at
/// the scroll fraction the rest of that share fills.
///
/// A spine this build cannot measure — every document empty — opens the book at
/// its top.
#[must_use]
pub fn epub_position(spine_bytes: &[u64], fraction: f64) -> OpdsReadingPosition {
    let total: u64 = spine_bytes.iter().sum();
    if total == 0 {
        return OpdsReadingPosition::chapter(0);
    }
    let read = clamped_fraction(fraction) * total.to_f64().unwrap_or(0.0);
    let mut behind = 0_u64;
    for (spine_idx, bytes) in spine_bytes.iter().enumerate() {
        let start = behind.to_f64().unwrap_or(0.0);
        let inside = bytes.to_f64().unwrap_or(0.0);
        if read < start + inside {
            let scroll_fraction = if inside > 0.0 {
                ((read - start) / inside).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return OpdsReadingPosition::Chapter {
                spine_idx,
                scroll_fraction,
            };
        }
        behind += bytes;
    }
    OpdsReadingPosition::Chapter {
        spine_idx: spine_bytes.len().saturating_sub(1),
        scroll_fraction: 1.0,
    }
}

/// The fraction of its chapter the reader sits at (design D8; change
/// `add-opds-ebook-reader`, review fix for PR #1166): the one a scroll measured,
/// while it measured the chapter the reader shows, and the position's own
/// otherwise.
///
/// A measurement belongs to the chapter it was taken in, so the fraction a
/// chapter turn leaves behind never reports for the chapter it lands on, and the
/// fraction a settled record names still holds until a scroll moves it. A
/// position of another format carries no fraction of its own.
#[must_use]
fn measured_fraction(position: OpdsReadingPosition, measured: Option<(usize, f64)>) -> f64 {
    let OpdsReadingPosition::Chapter {
        spine_idx,
        scroll_fraction,
    } = position
    else {
        return 0.0;
    };
    match measured {
        Some((at, fraction)) if at == spine_idx => fraction,
        _ => scroll_fraction,
    }
}

/// The position with the reader's own scroll fraction folded in (design D8): a
/// chapter position carries the fraction the reader sits at, which paints
/// nothing, and every other position already says where it is.
///
/// `measured` is the chapter a scroll last measured and the fraction it found
/// there, so a turn never carries a fraction the chapter it left was at.
#[must_use]
pub fn live_position(
    position: OpdsReadingPosition,
    measured: Option<(usize, f64)>,
) -> OpdsReadingPosition {
    match position {
        OpdsReadingPosition::Chapter { spine_idx, .. } => OpdsReadingPosition::Chapter {
            spine_idx,
            scroll_fraction: measured_fraction(position, measured),
        },
        page @ OpdsReadingPosition::Page { .. } => page,
        share @ OpdsReadingPosition::Fraction { .. } => share,
        OpdsReadingPosition::Start => OpdsReadingPosition::Start,
    }
}

/// The page the share `fraction` of the whole book falls on (design D8): the
/// inverse of [`page_percentage`], rounded to the nearest page the document
/// holds. A book of one page, or of none, is its first page.
#[must_use]
pub fn page_position(fraction: f64, page_count: usize) -> usize {
    let last = page_count.saturating_sub(1);
    let page = clamped_fraction(fraction) * last.to_f64().unwrap_or(0.0);
    page.round().to_usize().unwrap_or(0).min(last)
}

/// `fraction` held inside `0.0` to `1.0`: a share that is not a number opens
/// the book at its start rather than nowhere.
fn clamped_fraction(fraction: f64) -> f64 {
    if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    }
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
    pub position: OpdsReadingPosition,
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
/// The reader's first movement is the exception (fix for PR #1166): a scroll
/// that leaves the place the book opened at reports at once, so the core knows
/// the reading moved before a slow `KOSync` read can settle it. A report of
/// that place itself is the pane painting where it already was, not a
/// movement, and every scroll after the first movement waits out the idle
/// window.
///
/// A timer whose report has already been taken answers nothing, so a cancelled
/// or superseded timer never reports a position twice.
#[derive(Debug, Default)]
pub struct ProgressDebounce {
    /// The place the book opened at: a report of it is the reader painting
    /// where it already was, not a movement.
    opened_at: OpdsReadingPosition,
    /// The position waiting for the idle timer.
    pending: Option<ReadingProgress>,
    /// The idle timer the wait rides, `None` while nothing waits.
    armed: Option<TimerId>,
    /// Whether the core has heard where the reading moved: while it has not,
    /// the first place the reader leaves [`ProgressDebounce::opened_at`] at
    /// reports at once.
    moved: bool,
}

impl ProgressDebounce {
    /// A debounce for a book that opened at `opened_at`, with nothing waiting.
    #[must_use]
    pub fn new(opened_at: OpdsReadingPosition) -> Self {
        Self {
            opened_at,
            ..Self::default()
        }
    }

    /// Takes one report and answers what it owes now: a scroll answers
    /// nothing until the reader stops, and a jump or a close answers the
    /// position that waited, so its caller reports it at once (design D8). The
    /// reader's first movement after the book opened answers at once too, so a
    /// `KOSync` answer that lands late settles a reading the reader already
    /// left (fix for PR #1166).
    pub fn record(&mut self, report: ProgressReport, clock: &dyn Clock) -> Option<ReadingProgress> {
        self.cancel(clock);
        self.pending = Some(report.progress);
        let left_opened_at = report.progress.position != self.opened_at;
        let reports_now = match report.kind {
            ProgressKind::Scroll => !self.moved && left_opened_at,
            ProgressKind::Jump | ProgressKind::Close => true,
        };
        if !reports_now {
            self.armed = Some(clock.after(PROGRESS_IDLE));
            return None;
        }
        self.moved = true;
        self.pending.take()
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

    /// What a wait owes when the reader goes, cancelling the timer it rode: the
    /// position a scroll parked, so a reader a screen replaces still reports
    /// the place it left.
    ///
    /// A reader that did not move owes nothing, because only a scroll parks a
    /// position: a jump and a close are taken as they are recorded.
    pub fn leave(&mut self, clock: &dyn Clock) -> Option<ReadingProgress> {
        self.cancel(clock);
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
