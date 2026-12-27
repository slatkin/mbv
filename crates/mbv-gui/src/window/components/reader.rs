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

use dioxus_html::geometry::PixelsVector2D;
use dioxus_native::prelude::*;
use mbv_config::{
    MAX_EPUB_FONT_SIZE_PX, MAX_PAGE_ZOOM_PERCENT, MIN_EPUB_FONT_SIZE_PX, MIN_PAGE_ZOOM_PERCENT,
    PageFitMode, ReaderSettings, ReaderTheme,
};
use num_traits::ToPrimitive as _;

use crate::window::input::f32_from_f64;
use crate::window::resize::LIBRARY_HERO_RANGE;

mod chapter;
mod document;
mod epub_view;
mod keys;
mod landing;
mod page_view;
mod progress;
mod settings;
mod toc_drawer;
mod toolbar;

#[cfg(test)]
mod tests;

pub use document::EpubDocument;
pub use keys::{ReaderKeys, ReaderLayout, ReaderRequest, ScrollStep, route_reader_key};
pub use mbv_client_core::OpdsReadingPosition;
pub use page_view::{PageBlock, PageDocument, PageSize};
pub(crate) use progress::open_position;
pub use progress::{
    PROGRESS_IDLE, ProgressDebounce, ProgressKind, ProgressReport, ReadingProgress,
};
pub use toc_drawer::{TocEntry, TocTarget};
pub(crate) use toolbar::parked_book_bar;

use chapter::ChapterCache;
use epub_view::EpubJump;
use keys::{ShownStep, shown_step};
use landing::{scroll_to_top, use_landing};
use progress::{live_position, progress_of};
use settings::use_settings_sink;
use toc_drawer::epub_toc;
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

    /// The authors the book declares, empty for formats without package
    /// metadata.
    #[must_use]
    pub fn authors(&self) -> &[String] {
        match self {
            Self::Epub(book) => book.authors(),
            Self::Pages(_) => &[],
        }
    }

    /// The `mbv-book://` URL of the book's cover image, when available.
    #[must_use]
    pub fn cover_url(&self, session_id: u64) -> Option<String> {
        if session_id == 0 {
            return None;
        }
        match self {
            Self::Epub(book) => book
                .cover_path()
                .map(|path| crate::book::resource_url(session_id, path)),
            Self::Pages(book) => {
                (book.page_count() > 0).then(|| crate::book::page_url(session_id, 0, 10_000))
            }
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

    /// The key map the book's format reads (design D9): an EPUB's chapter turns
    /// and reading size, or a page book's page turns, fit, and zoom.
    #[must_use]
    pub fn layout(&self) -> ReaderLayout {
        match self {
            Self::Epub(_) => ReaderLayout::Epub,
            Self::Pages(_) => ReaderLayout::Pages,
        }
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

    /// How many entries the book's contents hold (design D7). A count names no
    /// entry, so it costs no title: a reader whose drawer is shut asks for this
    /// alone.
    #[must_use]
    pub fn toc_len(&self) -> usize {
        match self {
            Self::Epub(book) => book.toc_len(),
            Self::Pages(book) => book.toc_len(),
        }
    }

    /// How far through the book `position` is (design D8): a chapter's share of
    /// the spine's bytes plus its scroll fraction, or a page's share of the
    /// pages behind it. A position of the other format names nothing this book
    /// holds, so it reports the start.
    #[must_use]
    pub fn percentage(&self, position: OpdsReadingPosition) -> f64 {
        match (self, position) {
            (
                Self::Epub(book),
                OpdsReadingPosition::Chapter {
                    spine_idx,
                    scroll_fraction,
                },
            ) => progress::epub_percentage(book.spine_bytes(), spine_idx, scroll_fraction),
            (Self::Pages(book), OpdsReadingPosition::Page { page_idx }) => {
                progress::page_percentage(page_idx, book.page_count())
            }
            (_, OpdsReadingPosition::Fraction { fraction }) => fraction,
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
    pub position: OpdsReadingPosition,
}

impl ReaderMount {
    /// The mount for an open book, opened where the core reconciled the book's
    /// position (design D8).
    #[must_use]
    pub fn open(
        book: ReaderBook,
        session_id: u64,
        settings: ReaderSettings,
        position: OpdsReadingPosition,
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
    pub position: OpdsReadingPosition,
    /// Whether focus mode is on (design D7).
    #[props(default)]
    pub focus_mode: bool,
    /// The width of the Library Hero pane mirrored by the Contents sidebar.
    #[props(default = LIBRARY_HERO_RANGE.default)]
    pub hero_width: f32,
    /// Every position the reader reaches, and why it moved (design D8). The
    /// window's own reporter debounces it onto a `KOSync` upload.
    #[props(default)]
    pub on_progress: Option<EventHandler<ProgressReport>>,
    /// Switch back to the book library without closing the open book.
    #[props(default)]
    pub on_library: Option<EventHandler<()>>,
    /// The way back to the Books destination (design D7).
    #[props(default)]
    pub on_close: Option<EventHandler<()>>,
    /// The focus toggle's new state, which the window's reader slot owns
    /// (design D7).
    #[props(default)]
    pub on_focus: Option<EventHandler<bool>>,
    /// The `[reader]` settings a font, theme, fit, or zoom control moved
    /// (design D3), which the window stores so the next book and the next
    /// launch read at them.
    #[props(default)]
    pub on_settings: Option<EventHandler<ReaderSettings>>,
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
pub fn place_label(book: &ReaderBook, position: OpdsReadingPosition) -> String {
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

/// The zoom a `[reader]` value names, held inside the range the rasterizer and
/// the settings accept.
#[must_use]
pub fn clamped_zoom(percent: u16) -> u16 {
    percent.clamp(MIN_PAGE_ZOOM_PERCENT, MAX_PAGE_ZOOM_PERCENT)
}

/// The state a reader opens on (design D5, D7, D9): the book's format and step
/// count, the `[reader]` settings, and the focus mode the window's slot holds.
#[must_use]
fn opened_state(book: &ReaderBook, props: &ReaderProps) -> ReaderKeys {
    let mut keys = ReaderKeys::for_book(book, &props.settings, open_position(book, props.position));
    keys.focus = props.focus_mode;
    keys
}

/// One scroll of the reading pane a key asked for (design D9): the step is a
/// fraction of the pane's own height, and Blitz scrolls the pane to the offset
/// it names, held inside the pane's scroll range.
fn scroll_by(pane: Option<Event<MountedData>>, step: ScrollStep) {
    let Some(pane) = pane else {
        return;
    };
    spawn(async move {
        let (Ok(offset), Ok(rect)) = (pane.get_scroll_offset().await, pane.get_client_rect().await)
        else {
            return;
        };
        let reached = (offset.y + step.fraction() * rect.size.height).max(0.0);
        let _ = pane
            .scroll(
                PixelsVector2D::new(offset.x, reached),
                ScrollBehavior::Instant,
            )
            .await;
    });
}

/// The reader: an EPUB's chapter scrolled vertically, or a PDF's or CBZ's page
/// turned one at a time, under a toolbar (design D5, D6, D7).
#[component]
pub fn Reader(props: ReaderProps) -> Element {
    let book = props.book.clone();
    // The state the reader paints (design D9): one value that the toolbar's
    // controls and the window's reader key handler both move, so a key and the
    // pill of the same action never disagree. The window's slot provides it, and
    // a reader painted alone — a headless test — owns its own.
    let owned = use_signal(|| opened_state(&book, &props));
    let mut keys = try_consume_context::<Signal<ReaderKeys>>().unwrap_or(owned);
    let mut viewport = use_signal(|| (0.0_f32, 0.0_f32));
    // The reading pane's mounted handle, which the scroll keys move and a scroll
    // event reports the position of (design D8, D9).
    let mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let cache = use_hook(ChapterCache::default);
    // The chapter a scroll last measured and the fraction it found there, kept
    // off the signal graph: a scroll moves it without re-rendering the chapter
    // (design D8), and the toolbar paints the value as of its last render. A
    // measurement names the chapter it was taken in, so a turn never reports the
    // fraction of the chapter it left (review fix for PR #1166).
    let fraction = use_hook(|| Rc::new(Cell::new(None::<(usize, f64)>)));
    // Where a jump lands inside the chapter it names (design D9; review fix for
    // PR #1166): the pane is moved onto the node the `id` a contents entry or an
    // internal link carries names, which only that node measures.
    let landing = use_landing(keys, mounted, Rc::clone(&fraction), cache.clone());
    // Where the reader opened: the position the core settled for this book, held
    // off the signal graph, so a close tells a reading that moved from one that
    // only looked at its book (change `add-opds-ebook-reader`, review fix for PR
    // #1166).
    let settled = use_hook(|| Rc::new(Cell::new(keys.peek().position)));
    // The props re-seed the reader when the book they name changes (design D5,
    // D8): the position the core settled after the mount — a `KOSync`
    // reconciliation — or a second book opened without a close replaces where
    // the reader opens, and the `[reader]` settings it paints with. The
    // reader's own moves never reach the props, so a scroll or a page turn
    // keeps the state it moved to.
    let mut seeded = use_signal(|| (props.session_id, props.position, props.settings));
    let reseeded_fraction = Rc::clone(&fraction);
    let reseeded_settled = Rc::clone(&settled);
    let mut reseeded = keys;
    use_effect(move || {
        let now = (props.session_id, props.position, props.settings);
        if *seeded.peek() == now {
            return;
        }
        seeded.set(now);
        let opening = open_position(&props.book, props.position);
        reseeded_settled.set(opening);
        reseeded
            .write()
            .reseed(&props.book, &props.settings, opening);
        reseeded_fraction.set(None);
    });
    // The chapter or page the pane paints (review fix for PR #1166): a chapter
    // turn, a page turn, a contents entry, an internal link, and a position the
    // core settles all move it, and every one the reader lands on starts at its
    // top rather than at the offset the one before it sat at. A jump that is
    // landing inside the chapter moves the pane itself, so it owes no reset
    // here.
    let watched = keys;
    let mut watching = landing.clone();
    let shown = use_hook(|| Cell::new(None::<ShownStep>));
    use_effect(move || {
        let Some(step) = shown_step(watched.read().position) else {
            return;
        };
        if shown.get() == Some(step) {
            return;
        }
        shown.set(Some(step));
        if let ShownStep::Chapter(spine_idx) = step
            && watching.armed_in(spine_idx)
        {
            return;
        }
        watching.disarm();
        scroll_to_top(mounted);
    });
    let on_progress = props.on_progress;
    let on_library = props.on_library;
    let on_close = props.on_close;
    let on_focus = props.on_focus;
    let session_id = props.session_id;
    // The report a press or a scroll owes the window (design D8): the position
    // and how far through the book it is.
    let report = {
        let book = book.clone();
        move |position: OpdsReadingPosition, kind: ProgressKind| {
            if let Some(sink) = on_progress {
                sink.call(progress_of(&book, position, kind));
            }
        }
    };
    let scrolled_report = report.clone();
    let on_scroll = {
        let scrolled = Rc::clone(&fraction);
        let scrolled_keys = keys;
        move |event: ScrollEvent| {
            let at = scroll_fraction(
                event.scroll_top(),
                event.scroll_height(),
                event.client_height(),
            );
            let Some(spine_idx) = scrolled_keys.peek().position.spine_idx() else {
                return;
            };
            scrolled.set(Some((spine_idx, at)));
            scrolled_report(
                OpdsReadingPosition::Chapter {
                    spine_idx,
                    scroll_fraction: at,
                },
                ProgressKind::Scroll,
            );
        }
    };
    let on_jump = EventHandler::new({
        let book = book.clone();
        let mut landed = landing.clone();
        move |jump: EpubJump| landed.jump(&book, jump.spine_idx, jump.fragment)
    });
    let mut turned_keys = keys;
    let on_page = EventHandler::new(move |step: i8| turned_keys.write().turn_page(step));
    let mut toc_keys = keys;
    let on_toc_jump = EventHandler::new({
        let book = book.clone();
        let mut landed = landing.clone();
        move |target: TocTarget| match target {
            TocTarget::Chapter {
                spine_idx,
                fragment,
            } => landed.jump(&book, spine_idx, fragment),
            TocTarget::Page(page_idx) => toc_keys.write().jump(OpdsReadingPosition::page(
                turned_page(page_idx, book.len(), 0),
            )),
            TocTarget::None => {}
        }
    });
    let show_library = EventHandler::new({
        let book = book.clone();
        let stopped = Rc::clone(&fraction);
        let leaving_settled = Rc::clone(&settled);
        let leaving_keys = keys;
        move |()| {
            let at = live_position(leaving_keys.peek().position, stopped.get());
            if at != leaving_settled.get()
                && let Some(sink) = on_progress
            {
                sink.call(progress_of(&book, at, ProgressKind::Close));
            }
            if let Some(library) = on_library {
                library.call(());
            } else if let Some(close) = on_close {
                close.call(());
            }
        }
    });
    let close = EventHandler::new({
        let book = book.clone();
        let stopped = Rc::clone(&fraction);
        let closing_settled = Rc::clone(&settled);
        let closing_keys = keys;
        move |()| {
            let at = live_position(closing_keys.peek().position, stopped.get());
            // A reader that did not move reports nothing (change
            // `add-opds-ebook-reader`, review fix for PR #1166): the position it
            // opened at is the record the core settled, so reporting it again
            // would write a position the reading never reached and could push it
            // over a newer one the server holds.
            if at != closing_settled.get()
                && let Some(sink) = on_progress
            {
                sink.call(progress_of(&book, at, ProgressKind::Close));
            }
            if let Some(close) = on_close {
                close.call(());
            }
        }
    });
    // What the last key asked of the window (design D9): the key handler writes
    // the request into the state above, and the reader runs it here — the one
    // close the toolbar's Back runs, the report its own presses owe its sink, and
    // the pane the scroll moves — then clears it, so a request runs once.
    let mut requested = keys;
    let owed = report;
    use_effect(move || {
        let Some(request) = requested.read().request else {
            return;
        };
        requested.write().request = None;
        match request {
            ReaderRequest::Close => close.call(()),
            ReaderRequest::Report => {
                let position = requested.read().position;
                owed(position, ProgressKind::Jump);
            }
            ReaderRequest::Scroll(step) => scroll_by(mounted.cloned(), step),
        }
    });
    // The focus mode the state holds is the window's too (design D7, D9): the
    // toolbar's toggle and the `f` key both write the state, and the window reads
    // each change here, so either path collapses the Queue column and fills the
    // window.
    let mut followed = use_signal(|| props.focus_mode);
    let following = keys;
    use_effect(move || {
        let focus = following.read().focus;
        if *followed.peek() == focus {
            return;
        }
        followed.set(focus);
        if let Some(sink) = on_focus {
            sink.call(focus);
        }
    });
    // The reading size, theme, fit, and zoom are `[reader]` values (design D3):
    // the window stores each change the toolbar or a key makes, so the
    // preference outlives the book and the launch.
    use_settings_sink(keys, props.on_settings);
    let presses = ToolbarPresses {
        library: show_library,
        close,
        contents: EventHandler::new(move |()| keys.write().toggle_contents()),
        focus: EventHandler::new(move |()| {
            keys.write().toggle_focus();
        }),
        font: EventHandler::new(move |step: i8| keys.write().font_step(step)),
        theme: EventHandler::new(move |()| keys.write().cycle_theme()),
        chapter: EventHandler::new(move |turn: ChapterTurn| keys.write().turn_chapter(turn)),
        page: on_page,
        fit: EventHandler::new(move |mode: PageFitMode| keys.write().fit = mode),
        zoom: EventHandler::new(move |step: i8| keys.write().zoom_step(step)),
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
    let mut mounted_pane = mounted;
    let on_mounted = move |event: Event<MountedData>| mounted_pane.set(Some(event));
    let state = keys();
    let reading = live_position(state.position, fraction.get());
    let percent = whole_percent(book.percentage(reading));
    let open_contents = state.contents_open;
    let contents_len = book.toc_len();
    // The entries are built only while the drawer shows them (design D7): the
    // toolbar asks for the count, which names no entry and copies no title.
    let contents = (open_contents && contents_len > 0).then(|| book.toc());
    let focus_on = state.focus;
    let font_px = state.font_px;
    let theme = state.theme;
    let view = ToolbarView {
        title: book.title().to_owned(),
        place: place_label(&book, reading),
        percent,
        contents: contents_len,
        contents_open: open_contents,
        focus: focus_on,
        controls: match &book {
            ReaderBook::Epub(_) => FormatControls::EpubMedia { font_px, theme },
            ReaderBook::Pages(document) => FormatControls::Pages {
                page_idx: reading.page_index().unwrap_or(0),
                page_count: document.page_count(),
                fit: state.fit,
                zoom_percent: state.zoom_percent,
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
                Ok(nodes) => epub_view::chapter(session_id, nodes, on_jump, Some(&landing)),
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
                    onmounted: on_mounted,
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
        ReaderBook::Pages(document) => page_view::pages(
            document,
            session_id,
            &state,
            reading,
            viewport(),
            on_resize,
            on_mounted,
        ),
    };
    let drawer = contents.map(|entries| {
        let header = toc_drawer::TocHeader {
            title: book.title(),
            authors: book.authors(),
            cover_url: book.cover_url(session_id),
            width: props.hero_width,
            reading,
        };
        toc_drawer::drawer(&header, &entries, on_toc_jump)
    });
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
