//! Headless tests of the reading progress the reader reports (design D8 of
//! `add-opds-ebook-reader`): how far through a book a position is, the idle
//! debounce that keeps a scroll from reporting every frame, and the reports a
//! page turn and a close hand the window.
//!
//! The clock is `RecordingClock`, so no test waits: every deadline the debounce
//! arms is fired by hand.

use std::time::{Duration, Instant};

use mbv_config::ReaderSettings;

use super::super::{
    OpdsReadingPosition, PROGRESS_IDLE, ProgressDebounce, ProgressKind, ProgressReport,
    ReadingProgress, epub_percentage, page_percentage, whole_percent,
};
use super::{Record, click, comic_props, harnessed, text};
use crate::window::clock::RecordingClock;

/// One report of `position` at `percentage`, for the reasons `kind` names.
fn report(page_idx: usize, percentage: f64, kind: ProgressKind) -> ProgressReport {
    ProgressReport {
        progress: ReadingProgress {
            position: OpdsReadingPosition::page(page_idx),
            percentage,
        },
        kind,
    }
}

/// Contract (design D8): a page's share of the book is the pages behind it out
/// of the pages it could turn to, and a book of one page reports nothing read.
#[test]
fn a_pages_share_counts_the_pages_behind_it() {
    assert_eq!(page_percentage(0, 10), 0.0);
    assert!(
        (page_percentage(5, 10) - 5.0 / 9.0).abs() < 1e-9,
        "page 5 of 10"
    );
    assert_eq!(page_percentage(9, 10), 1.0);
    assert_eq!(page_percentage(1, 1), 0.0, "a book of one page");
    assert_eq!(page_percentage(0, 0), 0.0, "a book of no pages");
    assert_eq!(page_percentage(40, 10), 1.0, "a page past the last one");
}

/// Contract (design D8): a chapter's share of the book is its share of the
/// spine's bytes, and its own scroll fraction fills the rest.
#[test]
fn a_chapters_share_weighs_the_spines_bytes() {
    let spine = [100, 300];
    assert_eq!(epub_percentage(&spine, 0, 0.0), 0.0);
    assert!((epub_percentage(&spine, 0, 1.0) - 0.25).abs() < 1e-9);
    assert!((epub_percentage(&spine, 1, 0.0) - 0.25).abs() < 1e-9);
    assert!((epub_percentage(&spine, 1, 0.5) - 0.625).abs() < 1e-9);
    assert_eq!(
        epub_percentage(&spine, 1, -1.0),
        0.25,
        "a fraction below zero"
    );
    assert_eq!(epub_percentage(&spine, 1, 4.0), 1.0, "a fraction above one");
    assert_eq!(epub_percentage(&[], 0, 1.0), 0.0, "a spine of no bytes");
    assert_eq!(whole_percent(0.625), 63, "the whole percent of a chapter");
}

/// Contract (design D8): a scroll parks its position and arms the idle timer
/// afresh, and a chapter change, a page jump, or a close takes it at once.
#[test]
fn the_debounce_waits_for_the_reader_to_stop() {
    let clock = RecordingClock::new();
    let mut debounce = ProgressDebounce::new();
    assert_eq!(
        debounce.record(report(1, 0.1, ProgressKind::Scroll), &clock),
        None,
        "a scroll reported before the reader stopped"
    );
    assert_eq!(clock.pending(), 1, "a scroll armed no idle timer");
    assert_eq!(
        debounce.record(report(2, 0.2, ProgressKind::Scroll), &clock),
        None
    );
    let fired = clock.fire_due(Instant::now() + PROGRESS_IDLE + Duration::from_millis(1));
    assert_eq!(
        fired.len(),
        1,
        "a second scroll left the first scroll's timer armed"
    );
    assert_eq!(
        debounce.due(fired[0]),
        Some(ReadingProgress {
            position: OpdsReadingPosition::page(2),
            percentage: 0.2,
        }),
        "the idle timer did not flush the position the reader stopped at"
    );
    assert!(
        !debounce.waiting(),
        "the debounce kept the flushed position"
    );
    assert_eq!(debounce.due(fired[0]), None, "the timer reported twice");
}

/// Contract (design D8): a jump or a close flushes the waiting position at
/// once, and cancels the idle timer a scroll armed.
#[test]
fn a_jump_or_a_close_flushes_at_once() {
    let clock = RecordingClock::new();
    let mut debounce = ProgressDebounce::new();
    debounce.record(report(1, 0.1, ProgressKind::Scroll), &clock);
    assert_eq!(
        debounce.record(report(4, 0.4, ProgressKind::Jump), &clock),
        Some(ReadingProgress {
            position: OpdsReadingPosition::page(4),
            percentage: 0.4,
        })
    );
    assert_eq!(clock.pending(), 1, "the jump left the scroll's timer armed");
    assert_eq!(
        clock.fire_due(Instant::now() + PROGRESS_IDLE + Duration::from_millis(1)),
        Vec::new(),
        "the cancelled idle timer still fired"
    );
    assert!(!debounce.waiting());
    assert_eq!(
        debounce.record(report(5, 0.5, ProgressKind::Close), &clock),
        Some(ReadingProgress {
            position: OpdsReadingPosition::page(5),
            percentage: 0.5,
        })
    );
}

/// Contract (design D8): a page turn reports the position it landed on, and the
/// report is a jump, so the window flushes it instead of waiting.
#[test]
fn a_page_turn_reports_the_position_it_landed_on() {
    let record = Record::new();
    let mut doc = harnessed(comic_props(10, ReaderSettings::default()), &record);
    click(&mut doc, "[data-reader-page-next]");
    let report = record.last_report().expect("the turn reported a position");
    assert_eq!(report.kind, ProgressKind::Jump);
    assert_eq!(report.progress.position, OpdsReadingPosition::page(1));
    assert!((report.progress.percentage - 1.0 / 9.0).abs() < 1e-9);
    assert_eq!(text(&doc, "[data-reader-place]"), "Page 2/10 · 11%");
}

/// Contract (design D8): the reader reports where it is as it closes, so the
/// window flushes the position the reader left.
#[test]
fn a_close_reports_the_position_the_reader_left() {
    let record = Record::new();
    let mut doc = harnessed(comic_props(10, ReaderSettings::default()), &record);
    click(&mut doc, "[data-reader-page-next]");
    click(&mut doc, "[data-reader-close]");
    assert_eq!(record.closes(), 1, "the close control asked for no close");
    assert_eq!(record.reports().len(), 2, "the reader dropped a report");
    let report = record.last_report().expect("the close reported a position");
    assert_eq!(report.kind, ProgressKind::Close);
    assert_eq!(report.progress.position, OpdsReadingPosition::page(1));
}

/// Contract (design D8): an EPUB position reports the chapter's share of the
/// spine's bytes, weighted as the book's own spine measures it.
#[test]
fn a_chapter_position_reports_its_share_of_the_spine() {
    let record = Record::new();
    let epub = super::book();
    let doc = harnessed(
        super::ReaderProps {
            position: OpdsReadingPosition::chapter(1),
            ..super::props(ReaderSettings::default())
        },
        &record,
    );
    click(&mut { doc }, "[data-reader-close]");
    let report = record.last_report().expect("the close reported a position");
    assert_eq!(report.progress.position, OpdsReadingPosition::chapter(1));
    assert_eq!(report.kind, ProgressKind::Close);
    let expected = epub_percentage(epub.spine_bytes(), 1, 0.0);
    assert!(
        (report.progress.percentage - expected).abs() < 1e-9,
        "the report weighed {} where the spine weighs {expected}",
        report.progress.percentage
    );
    assert!(
        expected > 0.0 && expected < 1.0,
        "the fixture's second chapter fills none of the book"
    );
}
