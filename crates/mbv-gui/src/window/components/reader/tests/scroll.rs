//! Headless tests of where the reading pane sits (design D5, D8 of
//! `add-opds-ebook-reader`): a chapter the reader lands on opens at its first
//! line, and the fraction a scroll measured belongs to the chapter it measured.
//!
//! The pane has a scroll range only in a bounded pane over the window's
//! stylesheet, so these tests frame the reader in one. No test opens a window,
//! sleeps, or reaches the core.

use std::fmt::Write as _;
use std::sync::Arc;

use mbv_config::ReaderSettings;

use super::super::{OpdsReadingPosition, ReaderBook, ReaderProps};
use super::{CHAPTER_THREE, chapter_idx, click, document, epub, framed, props_over, text};
use crate::window::test_fixture::MountedBoxes;

/// A chapter of `lines` one-line paragraphs — long enough to scroll — closing
/// with `tail`.
fn long_chapter(lines: usize, tail: &str) -> String {
    let mut chapter = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Long</title></head>
<body><h1>Long</h1>"#,
    );
    for line in 0..lines {
        let _ = write!(chapter, "<p>Line {line} of the fixture.</p>");
    }
    chapter.push_str(tail);
    chapter.push_str("</body></html>");
    chapter
}

/// Contract (design D5, D8; change `add-opds-ebook-reader`, review fix for PR
/// #1166): the chapter a turn lands on starts at its first line — the reading
/// pane keeps painting across a turn, so nothing but its own reset moves it —
/// and the fraction the chapter it left was measured at never paints as its own.
#[test]
fn a_turned_to_chapter_starts_at_the_top_with_no_fraction_of_the_last_one() {
    let first = long_chapter(
        200,
        r#"<p><a href="chapter2.xhtml">On to the second</a></p>"#,
    );
    let second = long_chapter(200, "");
    let book = Arc::new(document(epub([
        first.as_str(),
        second.as_str(),
        CHAPTER_THREE,
    ])));
    let settings = ReaderSettings::default();
    let mut doc = framed(props_over(ReaderBook::Epub(Arc::clone(&book)), settings));
    doc.wheel_over("data-reader-scroll", -1000.0);
    assert!(
        doc.box_scroll_offset("data-reader-scroll") > 0.0,
        "the fixture chapter did not scroll"
    );
    click(&mut doc, "[data-reader-prose] a[data-reader-link]");
    assert_eq!(chapter_idx(&doc), "1", "the link did not turn the chapter");
    assert_eq!(
        doc.box_scroll_offset("data-reader-scroll"),
        0.0,
        "the chapter the turn landed on opened at the offset the one before it sat at"
    );
    let opened_there = framed(ReaderProps {
        position: OpdsReadingPosition::chapter(1),
        ..props_over(ReaderBook::Epub(book), settings)
    });
    assert_eq!(
        text(&doc, "[data-reader-place]"),
        text(&opened_there, "[data-reader-place]"),
        "the turn painted a place or a percentage the chapter it landed on does not name"
    );
}

/// A chapter that carries `#footnote` between two runs of `lines` paragraphs, with
/// the link to it at the top and the note's own line naming an `id` no node of
/// the chapter carries.
fn footnoted(lines: usize) -> String {
    let mut chapter = String::from(
        r##"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Notes</title></head>
<body><h1>Notes</h1><p><a id="to-note" href="#footnote">To the note</a></p>"##,
    );
    for line in 0..lines {
        let _ = write!(chapter, "<p>Before the note {line}.</p>");
    }
    chapter.push_str(
        r##"<p id="footnote">The note. <a id="to-nowhere" href="#nowhere">To no note</a></p>"##,
    );
    for line in 0..lines {
        let _ = write!(chapter, "<p>After the note {line}.</p>");
    }
    chapter.push_str("</body></html>");
    chapter
}

/// Contract (design D5, D9; change `add-opds-ebook-reader`, review fix for PR
/// #1166): a jump naming an `id` inside the chapter the reader shows scrolls the
/// reading pane onto the node that carries it — again for the same `id` after the
/// reader moved the pane away — and a jump naming an `id` the chapter does not
/// paint lands at the chapter's first line.
#[test]
fn a_jump_lands_on_the_node_its_id_names() {
    let chapter = footnoted(60);
    let book = Arc::new(document(epub([
        chapter.as_str(),
        CHAPTER_THREE,
        CHAPTER_THREE,
    ])));
    let settings = ReaderSettings::default();
    let mut doc = framed(props_over(ReaderBook::Epub(book), settings));
    let (_, pane_top, _, _) = doc.box_rect("data-reader-scroll");
    click(&mut doc, "#to-note");
    doc.lay_out();
    assert!(
        doc.box_scroll_offset("data-reader-scroll") > 0.0,
        "the jump to the chapter's own note did not scroll the pane"
    );
    let (_, note_top, _, _) = doc.box_rect("id=\"footnote\"");
    assert!(
        (note_top - pane_top).abs() <= 1.0,
        "the pane landed the note at {note_top} rather than at its own top {pane_top}"
    );
    // The pane's own box moves with the offset a scroller holds, so a wheel
    // cannot reach it: the reader's scroll is written the way the reader writes it.
    let pane = doc.boxed("data-reader-scroll");
    doc.inner
        .borrow_mut()
        .scroll_to(pane, 0.0, 0.0, blitz_dom::ScrollBehavior::Instant);
    click(&mut doc, "#to-note");
    doc.lay_out();
    let (_, again_top, _, _) = doc.box_rect("id=\"footnote\"");
    assert!(
        (again_top - pane_top).abs() <= 1.0,
        "the pane landed the note at {again_top} rather than at its own top {pane_top}"
    );
    click(&mut doc, "#to-nowhere");
    doc.lay_out();
    assert_eq!(
        doc.box_scroll_offset("data-reader-scroll"),
        0.0,
        "a jump naming no node of the chapter did not land at its first line"
    );
}
