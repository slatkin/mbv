//! The in-window ebook reader (design D5, D6, D7 of `add-opds-ebook-reader`):
//! an EPUB's documents turned one at a time and scrolled vertically, or a PDF's
//! or CBZ's pages turned one at a time, in the Library panel's slot, at the
//! reading size and theme the `[reader]` table names.
//!
//! The chapter a reader is on is the reader's own state ([`turned_chapter`]
//! maps a turn to the index it lands on), and an internal link jumps to the
//! chapter it names. The fraction of a chapter's scroll range the reader sits
//! at moves on every scroll event and paints nothing, so a scroll never
//! re-renders the chapter: the reader reports it as reading progress instead
//! (design D8), and a page book turns pages that paint a new image.
//!
//! The toolbar ([`toolbar`]) holds every control the reader's keys reach, and
//! the contents drawer ([`toc_drawer`]) opens beside the page, inside the
//! reader's own box, so it never overlaps the Queue column (design D7).

use std::cell::Cell;
use std::cmp::Ordering;
use std::rc::Rc;
use std::sync::Arc;

use dioxus_native::prelude::*;
use mbv_config::{
    MAX_EPUB_FONT_SIZE_PX, MAX_PAGE_ZOOM_PERCENT, MIN_EPUB_FONT_SIZE_PX, MIN_PAGE_ZOOM_PERCENT,
    PageFitMode, ReaderSettings, ReaderTheme,
};
use mbv_ebook::EpubTocEntry;
use num_traits::ToPrimitive as _;

use crate::window::input::f32_from_f64;

mod chapter;
mod document;
mod epub_view;
mod page_view;
mod progress;
mod toc_drawer;
mod toolbar;

#[cfg(test)]
mod tests;

pub use document::EpubDocument;
pub use page_view::{PageBlock, PageDocument, PageSize};
pub use progress::{
    PROGRESS_IDLE, ProgressDebounce, ProgressKind, ProgressReport, ReadingPosition, ReadingProgress,
};
pub use toc_drawer::{TocEntry, TocTarget};

use chapter::ChapterCache;
use epub_view::EpubJump;
use progress::{epub_percentage, page_percentage};
use toolbar::{FormatControls, ToolbarPresses, ToolbarView};

/// How far one press of the reading size's control moves it, in CSS pixels.
const FONT_STEP_PX: u16 = 2;

/// The whole percent `fraction` names, held inside `0` to `100`.
#[must_use]
pub fn whole_percent(fraction: f64) -> u16 {
    let percent = (fraction.clamp(0.0, 1.0) * 100.0).round();
    percent.to_u16().unwrap_or(0).min(100)
}

/// The book a reader shows (design D5, D6): an EPUB's documents, or a PDF's or
/// CBZ's pages.
#[derive(Debug, Clone, PartialEq)]
pub enum ReaderBook {
    /// An EPUB, read one document at a time.
    Epub(Arc<EpubDocument>),
    /// A PDF or CBZ, read one page at a time.
    Pages(Arc<PageDocument>),
}

impl ReaderBook {
    /// The title the toolbar paints.
    #[must_use]
    pub fn title(&self) -> &str {
        match self {
            Self::Epub(book) => book.title(),
            Self::Pages(book) => book.title(),
        }
    }

    /// How many steps the book's reading order holds: its spine's documents, or
    /// its pages.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Epub(book) => book.spine_len(),
            Self::Pages(book) => book.page_count(),
        }
    }

    /// Whether the book holds nothing to read.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The book's contents, flattened from the tree its format declares and
    /// indented by depth (design D7).
    #[must_use]
    pub fn toc(&self) -> Vec<TocEntry> {
        match self {
            Self::Epub(book) => epub_toc(book.toc()),
            Self::Pages(book) => book.toc(),
        }
    }

    /// How far through the book `position` is (design D8): a chapter's share of
    /// the spine's bytes plus its scroll fraction, or a page's share of the
    /// pages behind it. A position of the other format names nothing this book
    /// holds, so it reports the start.
    #[must_use]
    pub fn percentage(&self, position: ReadingPosition) -> f64 {
        match (self, position) {
            (
                Self::Epub(book),
                ReadingPosition::Chapter {
                    spine_idx,
                    scroll_fraction,
                },
            ) => epub_percentage(book.spine_bytes(), spine_idx, scroll_fraction),
            (Self::Pages(book), ReadingPosition::Page { page_idx }) => {
                page_percentage(page_idx, book.page_count())
            }
            _ => 0.0,
        }
    }
}

impl From<Arc<EpubDocument>> for ReaderBook {
    fn from(book: Arc<EpubDocument>) -> Self {
        Self::Epub(book)
    }
}

impl From<Arc<PageDocument>> for ReaderBook {
    fn from(book: Arc<PageDocument>) -> Self {
        Self::Pages(book)
    }
}

/// The book the window has open and the settings the reader reads it with
/// (design D5, D7 of `add-opds-ebook-reader`): the mount the Library panel's
/// slot paints the reader for, and `None` while the window has opened no book.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReaderMount {
    /// The open book.
    pub book: Option<ReaderBook>,
    /// The `mbv-book://` session the open book answers on.
    pub session_id: u64,
    /// The `[reader]` settings the reader paints with.
    pub settings: ReaderSettings,
    /// The position the reader opens at, once the core has settled this
    /// device's record against `KOSync` (design D8).
    pub position: ReadingPosition,
}

impl ReaderMount {
    /// The mount for an open book, opened where the core reconciled the book's
    /// position (design D8).
    #[must_use]
    pub fn open(
        book: ReaderBook,
        session_id: u64,
        settings: ReaderSettings,
        position: ReadingPosition,
    ) -> Self {
        Self {
            book: Some(book),
            session_id,
            settings,
            position,
        }
    }
}

/// The reader's props: the book it shows, the settings it paints with, and the
/// presses it reports.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct ReaderProps {
    /// The open book.
    pub book: ReaderBook,
    /// The `mbv-book://` session the book's images and pages load through.
    pub session_id: u64,
    /// The `[reader]` settings: the reading size, the theme, the fit, and the
    /// zoom.
    pub settings: ReaderSettings,
    /// The position the reader opens at (design D8).
    #[props(default)]
    pub position: ReadingPosition,
    /// Whether focus mode is on (design D7).
    #[props(default)]
    pub focus_mode: bool,
    /// Every position the reader reaches, and why it moved (design D8). The
    /// window's own reporter debounces it onto a `KOSync` upload.
    #[props(default)]
    pub on_progress: Option<EventHandler<ProgressReport>>,
    /// The way back to the Books destination (design D7).
    #[props(default)]
    pub on_close: Option<EventHandler<()>>,
    /// The focus toggle's new state, which the window's reader slot owns
    /// (design D7).
    #[props(default)]
    pub on_focus: Option<EventHandler<bool>>,
}

/// The flattened contents of an EPUB's declared tree, indented by depth.
#[must_use]
fn epub_toc(entries: &[EpubTocEntry]) -> Vec<TocEntry> {
    let mut flat = Vec::new();
    push_toc(entries, 0, &mut flat);
    flat
}

/// Appends `entries` to `flat`, `depth` levels deep, and their children one
/// level deeper.
fn push_toc(entries: &[EpubTocEntry], depth: u8, flat: &mut Vec<TocEntry>) {
    for entry in entries {
        flat.push(TocEntry {
            title: entry.title.clone(),
            depth,
            target: toc_target(&entry.href),
        });
        push_toc(&entry.children, depth.saturating_add(1), flat);
    }
}

/// The target an EPUB contents entry names: a chapter, and never a link out of
/// the window (design D9).
fn toc_target(href: &mbv_ebook::EpubHref) -> TocTarget {
    match href {
        mbv_ebook::EpubHref::Internal {
            spine_idx,
            fragment,
        } => TocTarget::Chapter {
            spine_idx: *spine_idx,
            fragment: fragment.clone(),
        },
        mbv_ebook::EpubHref::External(_) => TocTarget::None,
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

/// The page a turn lands on (design D7): one page in the direction `step`'s
/// sign names, and never past either end of the document.
#[must_use]
pub fn turned_page(page_idx: usize, page_count: usize, step: i8) -> usize {
    let last = page_count.saturating_sub(1);
    let turned = match step.cmp(&0) {
        Ordering::Less => page_idx.saturating_sub(1),
        Ordering::Greater => page_idx.saturating_add(1),
        Ordering::Equal => page_idx,
    };
    turned.min(last)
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

/// The reading size `step` presses of the size control give, held inside the
/// range the renderer accepts (design D7).
#[must_use]
pub fn stepped_font(px: u16, step: i8) -> u16 {
    let stepped = if step < 0 {
        px.saturating_sub(FONT_STEP_PX)
    } else {
        px.saturating_add(FONT_STEP_PX)
    };
    font_size_px(stepped)
}

/// The theme a press of the theme control cycles to (design D7).
#[must_use]
pub fn next_theme(theme: ReaderTheme) -> ReaderTheme {
    match theme {
        ReaderTheme::Default => ReaderTheme::Sepia,
        ReaderTheme::Sepia => ReaderTheme::Light,
        ReaderTheme::Light => ReaderTheme::Default,
    }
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

/// Where the reader is, in the words the toolbar paints (design D7): `Ch 4/18`
/// for an EPUB and `Page 42/310` for a PDF or CBZ.
#[must_use]
pub fn place_label(book: &ReaderBook, position: ReadingPosition) -> String {
    let count = book.len();
    let last = count.saturating_sub(1);
    match book {
        ReaderBook::Epub(_) => {
            let chapter = position.spine_idx().unwrap_or(0).min(last);
            format!("Ch {}/{count}", chapter + 1)
        }
        ReaderBook::Pages(_) => {
            let page = position.page_index().unwrap_or(0).min(last);
            format!("Page {}/{count}", page + 1)
        }
    }
}

/// The position a reader opens at, resolved against the book it shows: a
/// position of the other format names nothing this book holds, so the reader
/// opens at the book's own first step (design D8).
#[must_use]
fn open_position(book: &ReaderBook, position: ReadingPosition) -> ReadingPosition {
    match book {
        ReaderBook::Epub(book) => ReadingPosition::chapter(turned_chapter(
            position.spine_idx().unwrap_or(0),
            book.spine_len(),
            ChapterTurn::Jump,
        )),
        ReaderBook::Pages(book) => ReadingPosition::page(turned_page(
            position.page_index().unwrap_or(0),
            book.page_count(),
            0,
        )),
    }
}

/// The position with the live scroll fraction folded in: a chapter position
/// carries the fraction a scroll moved, which paints nothing.
#[must_use]
fn live_position(position: ReadingPosition, scroll_fraction: f64) -> ReadingPosition {
    match position {
        ReadingPosition::Chapter { spine_idx, .. } => ReadingPosition::Chapter {
            spine_idx,
            scroll_fraction,
        },
        page @ ReadingPosition::Page { .. } => page,
    }
}

/// The report the reader hands its sink for `position` (design D8).
fn progress_of(book: &ReaderBook, position: ReadingPosition, kind: ProgressKind) -> ProgressReport {
    ProgressReport {
        progress: ReadingProgress {
            position,
            percentage: book.percentage(position),
        },
        kind,
    }
}

/// The zoom a `[reader]` value names, held inside the range the rasterizer and
/// the settings accept.
#[must_use]
pub fn clamped_zoom(percent: u16) -> u16 {
    percent.clamp(MIN_PAGE_ZOOM_PERCENT, MAX_PAGE_ZOOM_PERCENT)
}

/// The reader: an EPUB's chapter scrolled vertically, or a PDF's or CBZ's page
/// turned one at a time, under a toolbar (design D5, D6, D7).
#[component]
pub fn Reader(props: ReaderProps) -> Element {
    let book = props.book.clone();
    let mut position = use_signal(|| open_position(&book, props.position));
    let mut contents_open = use_signal(|| false);
    let mut focus = use_signal(|| props.focus_mode);
    let mut font = use_signal(|| font_size_px(props.settings.epub_font_size_px));
    let mut theme = use_signal(|| props.settings.epub_theme);
    let mut fit = use_signal(|| props.settings.page_fit_mode);
    let mut zoom = use_signal(|| clamped_zoom(props.settings.page_zoom_percent));
    let mut viewport = use_signal(|| (0.0_f32, 0.0_f32));
    let cache = use_hook(ChapterCache::default);
    // The fraction of the chapter's scroll range the reader sits at, kept off
    // the signal graph: a scroll moves it without re-rendering the chapter
    // (design D8), and the toolbar paints the value as of its last render.
    let fraction = use_hook(|| Rc::new(Cell::new(0.0_f64)));
    // The props re-seed the reader when the book they name changes (design D5,
    // D8): the position the core settled after the mount — a `KOSync`
    // reconciliation — or a second book opened without a close replaces where
    // the reader opens, and the `[reader]` settings it paints with. The
    // reader's own moves never reach the props, so a scroll or a page turn
    // keeps the state it moved to.
    let mut seeded = use_signal(|| (props.session_id, props.position, props.settings));
    let reseeded_fraction = Rc::clone(&fraction);
    use_effect(move || {
        let now = (props.session_id, props.position, props.settings);
        if *seeded.peek() == now {
            return;
        }
        seeded.set(now);
        position.set(open_position(&props.book, props.position));
        font.set(font_size_px(props.settings.epub_font_size_px));
        theme.set(props.settings.epub_theme);
        fit.set(props.settings.page_fit_mode);
        zoom.set(clamped_zoom(props.settings.page_zoom_percent));
        reseeded_fraction.set(0.0);
    });
    let on_progress = props.on_progress;
    let on_close = props.on_close;
    let on_focus = props.on_focus;
    let session_id = props.session_id;
    // The report a press or a scroll owes the window (design D8): the position
    // and how far through the book it is.
    let report = {
        let book = book.clone();
        move |position: ReadingPosition, kind: ProgressKind| {
            if let Some(sink) = on_progress {
                sink.call(progress_of(&book, position, kind));
            }
        }
    };
    let scrolled_report = report.clone();
    let on_scroll = {
        let scrolled = Rc::clone(&fraction);
        move |event: ScrollEvent| {
            let at = scroll_fraction(
                event.scroll_top(),
                event.scroll_height(),
                event.client_height(),
            );
            scrolled.set(at);
            let Some(spine_idx) = position.peek().spine_idx() else {
                return;
            };
            scrolled_report(
                ReadingPosition::Chapter {
                    spine_idx,
                    scroll_fraction: at,
                },
                ProgressKind::Scroll,
            );
        }
    };
    let jumped_report = report.clone();
    let on_jump = EventHandler::new({
        let jumped = Rc::clone(&fraction);
        let spine_len = book.len();
        move |jump: EpubJump| {
            let spine_idx = turned_chapter(jump.spine_idx, spine_len, ChapterTurn::Jump);
            position.set(ReadingPosition::chapter(spine_idx));
            jumped.set(0.0);
            jumped_report(ReadingPosition::chapter(spine_idx), ProgressKind::Jump);
        }
    });
    let turned_report = report.clone();
    let on_page = EventHandler::new({
        let page_count = book.len();
        move |step: i8| {
            let Some(page_idx) = position.peek().page_index() else {
                return;
            };
            let next = turned_page(page_idx, page_count, step);
            position.set(ReadingPosition::page(next));
            turned_report(ReadingPosition::page(next), ProgressKind::Jump);
        }
    });
    let toc_report = report.clone();
    let on_toc_jump = EventHandler::new({
        let book = book.clone();
        let jumped = Rc::clone(&fraction);
        move |target: TocTarget| {
            let next =
                match target {
                    TocTarget::Chapter { spine_idx, .. } => ReadingPosition::chapter(
                        turned_chapter(spine_idx, book.len(), ChapterTurn::Jump),
                    ),
                    TocTarget::Page(page_idx) => {
                        ReadingPosition::page(turned_page(page_idx, book.len(), 0))
                    }
                    TocTarget::None => return,
                };
            position.set(next);
            jumped.set(0.0);
            toc_report(next, ProgressKind::Jump);
        }
    });
    let close = EventHandler::new({
        let book = book.clone();
        let stopped = Rc::clone(&fraction);
        move |()| {
            let at = live_position(*position.peek(), stopped.get());
            if let Some(sink) = on_progress {
                sink.call(progress_of(&book, at, ProgressKind::Close));
            }
            if let Some(close) = on_close {
                close.call(());
            }
        }
    });
    let presses = ToolbarPresses {
        close,
        contents: EventHandler::new(move |()| {
            let open = *contents_open.peek();
            contents_open.set(!open);
        }),
        focus: EventHandler::new(move |()| {
            let next = !*focus.peek();
            focus.set(next);
            if let Some(sink) = on_focus {
                sink.call(next);
            }
        }),
        font: EventHandler::new(move |step: i8| {
            let current = *font.peek();
            font.set(stepped_font(current, step));
        }),
        theme: EventHandler::new(move |()| {
            let current = *theme.peek();
            theme.set(next_theme(current));
        }),
        page: on_page,
        fit: EventHandler::new(move |mode: PageFitMode| fit.set(mode)),
        zoom: EventHandler::new(move |step: i8| {
            let current = *zoom.peek();
            zoom.set(page_view::stepped_zoom(current, step));
            fit.set(PageFitMode::Custom);
        }),
    };
    let on_resize = move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let next = (f32_from_f64(border.width), f32_from_f64(border.height));
        if next == *viewport.peek() {
            return;
        }
        viewport.set(next);
    };
    let reading = live_position(position(), fraction.get());
    let percent = whole_percent(book.percentage(reading));
    let contents = book.toc();
    let open_contents = contents_open();
    let focus_on = focus();
    let font_px = font();
    let theme = theme();
    let view = ToolbarView {
        title: book.title().to_owned(),
        place: place_label(&book, reading),
        percent,
        contents: contents.len(),
        contents_open: open_contents,
        focus: focus_on,
        controls: match &book {
            ReaderBook::Epub(_) => FormatControls::EpubMedia { font_px, theme },
            ReaderBook::Pages(document) => FormatControls::Pages {
                page_idx: reading.page_index().unwrap_or(0),
                page_count: document.page_count(),
                fit: fit(),
                zoom_percent: zoom(),
            },
        },
    };
    let media = match &book {
        ReaderBook::Epub(document) => {
            let chapter_index = turned_chapter(
                reading.spine_idx().unwrap_or(0),
                document.spine_len(),
                ChapterTurn::Jump,
            );
            let chapter = cache.chapter(document, chapter_index);
            let body = match &*chapter {
                Ok(nodes) => epub_view::chapter(session_id, nodes, on_jump),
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
                    class: "reader-scroll",
                    "data-reader-scroll": "",
                    onscroll: on_scroll,
                    div {
                        class: "reader-prose",
                        "data-reader-prose": "",
                        "data-reader-chapter": "{chapter_index}",
                        style: "font-size: {font_px}px;",
                        {body}
                    }
                }
            }
        }
        ReaderBook::Pages(document) => {
            if let Some(block) = document.block() {
                rsx! {
                    p {
                        class: "reader-chapter-error",
                        "data-reader-error": "",
                        "{block.detail()}"
                    }
                }
            } else {
                let page_idx = reading
                    .page_index()
                    .unwrap_or(0)
                    .min(document.page_count().saturating_sub(1));
                let scale_bp =
                    page_view::scale_bp(fit(), zoom(), document.page_size(page_idx), viewport());
                page_view::page(session_id, page_idx, scale_bp, on_resize)
            }
        }
    };
    let drawer =
        (open_contents && !contents.is_empty()).then(|| toc_drawer::drawer(&contents, on_toc_jump));
    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col {theme_class(theme)}",
            "data-reader": "",
            "data-reader-focus": "{focus_on}",
            {toolbar::toolbar(&view, &presses)}
            div {
                class: "flex min-h-0 min-w-0 flex-1 flex-row",
                "data-reader-body": "",
                div {
                    class: "flex min-h-0 min-w-0 flex-1 flex-col",
                    {media}
                }
                {drawer}
            }
        }
    }
}
