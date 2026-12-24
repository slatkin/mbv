//! The in-window ebook reader (design D5, D7 of `add-opds-ebook-reader`): an
//! EPUB's documents turned one at a time and scrolled vertically in the
//! Library panel's slot, at the reading font size and theme the `[reader]`
//! table names.
//!
//! The chapter a reader is on is the reader's own state ([`turned_chapter`]
//! maps a turn to the index it lands on), and an internal link jumps to the
//! chapter it names. The fraction of a chapter's scroll range the reader sits
//! at moves on every scroll event and paints nothing, so a scroll never
//! re-renders the chapter: task 8.2b reports it as reading progress.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use dioxus_native::prelude::*;
use mbv_config::{MAX_EPUB_FONT_SIZE_PX, MIN_EPUB_FONT_SIZE_PX, ReaderSettings, ReaderTheme};

mod chapter;
mod document;
mod epub_view;

#[cfg(test)]
mod tests;

pub use document::EpubDocument;

use chapter::ChapterCache;
use epub_view::EpubJump;

/// The book the window has open and the settings the reader reads it with
/// (design D5, D7 of `add-opds-ebook-reader`): the mount the Library panel's
/// slot paints the reader for, and `None` while the window has opened no book.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReaderMount {
    /// The open book.
    pub book: Option<Arc<EpubDocument>>,
    /// The `mbv-book://` session the open book answers on.
    pub session_id: u64,
    /// The `[reader]` settings the reader paints with.
    pub settings: ReaderSettings,
    /// The chapter the reader opens at.
    pub spine_idx: usize,
}

impl ReaderMount {
    /// The mount for an open book, opened at the first document of the
    /// reading order.
    #[must_use]
    pub fn open(book: Arc<EpubDocument>, session_id: u64, settings: ReaderSettings) -> Self {
        Self {
            book: Some(book),
            session_id,
            settings,
            spine_idx: 0,
        }
    }
}

/// The reader's props: the book it shows and the settings it paints with.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct ReaderProps {
    /// The open book.
    pub book: Arc<EpubDocument>,
    /// The `mbv-book://` session the book's images load through.
    pub session_id: u64,
    /// The `[reader]` settings: the reading font size and the theme.
    pub settings: ReaderSettings,
    /// The chapter the reader opens at.
    #[props(default)]
    pub spine_idx: usize,
}

/// The reader: one chapter of an open EPUB, scrolled vertically (design D5).
#[component]
pub fn Reader(props: ReaderProps) -> Element {
    let spine_len = props.book.spine_len();
    let spine_index = use_signal(|| turned_chapter(props.spine_idx, spine_len, ChapterTurn::Jump));
    let cache = use_hook(ChapterCache::default);
    // The scroll fraction the chapter is at, kept off the signal graph: a
    // scroll moves it without re-rendering the chapter (task 8.2b reports it).
    let fraction = use_hook(|| Rc::new(Cell::new(0.0_f64)));
    let chapter_index = spine_index();
    let chapter = cache.chapter(&props.book, chapter_index);
    let on_jump = EventHandler::new({
        let jumped = Rc::clone(&fraction);
        let mut spine_index = spine_index;
        move |jump: EpubJump| {
            spine_index.set(turned_chapter(jump.spine_idx, spine_len, ChapterTurn::Jump));
            jumped.set(0.0);
        }
    });
    let on_scroll = {
        let scrolled = Rc::clone(&fraction);
        move |event: ScrollEvent| {
            scrolled.set(scroll_fraction(
                event.scroll_top(),
                event.scroll_height(),
                event.client_height(),
            ));
        }
    };
    let font_px = font_size_px(props.settings.epub_font_size_px);
    let theme = theme_class(props.settings.epub_theme);
    let body = match &*chapter {
        Ok(nodes) => epub_view::chapter(props.session_id, nodes, on_jump),
        Err(detail) => rsx! {
            p {
                class: "reader-chapter-error",
                "data-reader-error": "",
                "{detail}"
            }
        },
    };
    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            div {
                class: "reader-scroll",
                "data-reader-scroll": "",
                onscroll: on_scroll,
                div {
                    class: "reader-prose {theme}",
                    "data-reader-prose": "",
                    "data-reader-chapter": "{chapter_index}",
                    style: "font-size: {font_px}px;",
                    {body}
                }
            }
        }
    }
}

/// Which way a chapter turn goes (design D9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChapterTurn {
    /// The chapter before the one that shows.
    Previous,
    /// The chapter after the one that shows.
    Next,
    /// The chapter a link names, which the turn itself carries.
    Jump,
}

/// The chapter a turn lands on (design D9): one forward or one back from
/// `spine_idx`, and never past the ends of the reading order.
///
/// [`ChapterTurn::Jump`] names its target itself, so it answers that target,
/// held inside the reading order.
#[must_use]
pub fn turned_chapter(spine_idx: usize, spine_len: usize, turn: ChapterTurn) -> usize {
    let last = spine_len.saturating_sub(1);
    match turn {
        ChapterTurn::Previous => spine_idx.saturating_sub(1),
        ChapterTurn::Next => spine_idx.saturating_add(1).min(last),
        ChapterTurn::Jump => spine_idx.min(last),
    }
}

/// The fraction of a chapter's scroll range `scroll_top` sits at (design D5):
/// `0.0` at the top, `1.0` at the end, and `0.0` while the chapter fits its box,
/// so a chapter that never scrolls reports no progress through it.
#[must_use]
pub fn scroll_fraction(scroll_top: f64, scroll_height: i32, client_height: i32) -> f64 {
    let range = f64::from(scroll_height) - f64::from(client_height);
    if range <= 0.0 {
        return 0.0;
    }
    (scroll_top / range).clamp(0.0, 1.0)
}

/// The reading font size the reader paints, in CSS pixels (design D5): the
/// `[reader]` value, held inside the range the renderer accepts.
#[must_use]
pub fn font_size_px(px: u16) -> u16 {
    px.clamp(MIN_EPUB_FONT_SIZE_PX, MAX_EPUB_FONT_SIZE_PX)
}

/// The container class a `[reader]` theme paints (design D5).
#[must_use]
pub fn theme_class(theme: ReaderTheme) -> &'static str {
    match theme {
        ReaderTheme::Default => "reader-theme-default",
        ReaderTheme::Sepia => "reader-theme-sepia",
        ReaderTheme::Light => "reader-theme-light",
    }
}
