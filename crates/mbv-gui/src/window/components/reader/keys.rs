//! The reader's keys (design D9 of `add-opds-ebook-reader`): the state the
//! toolbar's controls and the window's reader key handler both move, and the key
//! map that moves it.
//!
//! The window's key router runs the reader's step before the Library panel's
//! steps while a book is open ([`route_reader_key`]), so `Esc`, `f`, `t`, the
//! navigation keys, and the size, fit, and zoom keys act on the reader and never
//! reach a Queue or Library shortcut. The reader keeps this state as one value,
//! so a key and the toolbar's pill of the same action move one state and the
//! reader paints one copy of it (design D7, D9).

use mbv_config::{DEFAULT_PAGE_ZOOM_PERCENT, PageFitMode, ReaderSettings, ReaderTheme};

use crate::bridge::keys::DomKey;
use crate::window::input::KeyOutcome;

use super::page_view::stepped_zoom;
use super::{
    ChapterTurn, OpdsReadingPosition, ReaderBook, clamped_zoom, font_size_px, next_theme,
    stepped_font, turned_chapter, turned_page,
};

/// The key map an open book's format reads (design D9): an EPUB turns chapters
/// and reads at a size, and a PDF or CBZ turns pages, fits them, and zooms them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReaderLayout {
    /// An EPUB: chapter turns and the reading size.
    #[default]
    Epub,
    /// A PDF or CBZ: page turns, the fit, and the zoom.
    Pages,
}

/// How far one scroll key moves the reading pane (design D9): one line, or one
/// page less a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollStep {
    /// One line of prose, forwards (`1`) or back (`-1`).
    Line(i8),
    /// One page less a line, forwards (`1`) or back (`-1`).
    Page(i8),
}

/// How much of the reading pane one line step moves: a thirty-second, about a
/// line of prose at the default size.
const LINE_OF_PANE: f64 = 1.0 / 32.0;

/// How much of the reading pane one page step moves: the pane less a tenth, so
/// the last line of a page stays in view.
const PAGE_OF_PANE: f64 = 0.9;

impl ScrollStep {
    /// The fraction of the reading pane's height this step moves it by, in the
    /// step's own direction.
    #[must_use]
    pub fn fraction(self) -> f64 {
        match self {
            Self::Line(sign) => LINE_OF_PANE * f64::from(sign),
            Self::Page(sign) => PAGE_OF_PANE * f64::from(sign),
        }
    }
}

/// What one key asks of the window rather than of the reader's own state (design
/// D9): the reader runs the request where its toolbar runs the same action, and
/// clears it, so a request runs once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderRequest {
    /// The way back to the Books destination.
    Close,
    /// One scroll of the reading pane.
    Scroll(ScrollStep),
    /// The position a key moved, which the reader owes its sink (design D8).
    Report,
}

/// Everything the reader's controls move (design D5, D7, D9): where the reader
/// is, whether the contents drawer and focus mode show, the reading size, the
/// theme, the fit, and the zoom — and the one request the last key left the
/// window (design D9).
#[derive(Debug, Clone, PartialEq)]
pub struct ReaderKeys {
    /// The open book's format, which names the key map.
    pub layout: ReaderLayout,
    /// How many chapters or pages the open book holds: the bound of every turn.
    pub steps: usize,
    /// How many entries the open book's contents hold: a book that lists none
    /// paints no drawer, and `t` opens none.
    pub contents: usize,
    /// Where the reader shows.
    pub position: OpdsReadingPosition,
    /// Whether the contents drawer shows (design D7).
    pub contents_open: bool,
    /// Whether focus mode is on (design D7).
    pub focus: bool,
    /// The reading size the reader paints, in CSS pixels.
    pub font_px: u16,
    /// The theme the reader paints.
    pub theme: ReaderTheme,
    /// How the page fills the reading pane.
    pub fit: PageFitMode,
    /// The zoom a custom fit holds, in percent.
    pub zoom_percent: u16,
    /// The one request the last key left, which the reader runs and clears
    /// (design D9).
    pub request: Option<ReaderRequest>,
}

impl Default for ReaderKeys {
    /// The state a window holds before a book opens: the `[reader]` defaults, at
    /// no step of any book. The mount seeds the state the book opens in
    /// ([`ReaderKeys::for_book`]) before the reader paints it.
    fn default() -> Self {
        let settings = ReaderSettings::default();
        Self {
            layout: ReaderLayout::default(),
            steps: 0,
            contents: 0,
            position: OpdsReadingPosition::default(),
            contents_open: false,
            focus: false,
            font_px: settings.epub_font_size_px,
            theme: settings.epub_theme,
            fit: settings.page_fit_mode,
            zoom_percent: settings.page_zoom_percent,
            request: None,
        }
    }
}

impl ReaderKeys {
    /// The state a book opens in (design D5, D7): the position the core settled,
    /// at the `[reader]` settings the reader paints with.
    #[must_use]
    pub fn for_book(
        book: &ReaderBook,
        settings: &ReaderSettings,
        position: OpdsReadingPosition,
    ) -> Self {
        Self {
            layout: book.layout(),
            steps: book.len(),
            contents: book.toc_len(),
            position,
            contents_open: false,
            focus: false,
            font_px: font_size_px(settings.epub_font_size_px),
            theme: settings.epub_theme,
            fit: settings.page_fit_mode,
            zoom_percent: clamped_zoom(settings.page_zoom_percent),
            request: None,
        }
    }

    /// This state reopened on `book` (design D5, D8): the position and the
    /// settings follow the book, and the two facts the reader's own controls own
    /// — the drawer and focus mode — stay as the reader left them.
    pub fn reseed(
        &mut self,
        book: &ReaderBook,
        settings: &ReaderSettings,
        position: OpdsReadingPosition,
    ) {
        let (contents_open, focus) = (self.contents_open, self.focus);
        *self = Self::for_book(book, settings, position);
        self.contents_open = contents_open && self.contents > 0;
        self.focus = focus;
    }

    /// Route one keydown (design D9): the key's action runs on this state.
    ///
    /// Every key the caller hands over is the reader's while it holds the
    /// panel's slot, named or not. A chord stays the core's — Ctrl, Alt, and
    /// Meta name window and player actions the reader never binds — and
    /// [`route_reader_key`] is where that gate stands.
    pub fn route(&mut self, key: &DomKey) {
        match key.key.as_str() {
            "Escape" => self.escape(),
            "f" => self.focus = !self.focus,
            "t" => self.toggle_contents(),
            "+" | "=" => self.step_size(1),
            "-" => self.step_size(-1),
            // `0`, `w`, and `H` name the page view's own controls: an EPUB has
            // no page to fit or zoom, so the keys are unbound there.
            "0" if self.layout == ReaderLayout::Pages => self.reset_zoom(),
            "w" if self.layout == ReaderLayout::Pages => self.fit = PageFitMode::FitWidth,
            "H" if self.layout == ReaderLayout::Pages => self.fit = PageFitMode::FitHeight,
            _ => self.route_navigation(key),
        }
    }

    /// Esc: the contents drawer closes first, and the reader itself only once
    /// the drawer is shut (design D9).
    fn escape(&mut self) {
        if self.contents_open {
            self.contents_open = false;
        } else {
            self.request = Some(ReaderRequest::Close);
        }
    }

    /// The size key the open format binds: the reading size for an EPUB, the
    /// zoom for a page.
    fn step_size(&mut self, step: i8) {
        match self.layout {
            ReaderLayout::Epub => self.font_step(step),
            ReaderLayout::Pages => self.zoom_step(step),
        }
    }

    /// The reading size, one step (design D7).
    pub fn font_step(&mut self, step: i8) {
        self.font_px = stepped_font(self.font_px, step);
    }

    /// The zoom, one step, which leaves the fitted modes for a custom one (design
    /// D7).
    pub fn zoom_step(&mut self, step: i8) {
        self.zoom_percent = stepped_zoom(self.zoom_percent, step);
        self.fit = PageFitMode::Custom;
    }

    /// The zoom the `0` key resets to: the `[reader]` default, at a custom fit,
    /// so the reset zoom is the one the page paints (design D9).
    fn reset_zoom(&mut self) {
        self.zoom_percent = clamped_zoom(DEFAULT_PAGE_ZOOM_PERCENT);
        self.fit = PageFitMode::Custom;
    }

    /// The theme cycle (design D7).
    pub fn cycle_theme(&mut self) {
        self.theme = next_theme(self.theme);
    }

    /// The contents drawer's toggle (design D7): a book that lists no contents —
    /// a comic, or an EPUB whose navigation document names none — paints no
    /// drawer, so `t` opens none and Esc never spends a press on an empty one.
    pub fn toggle_contents(&mut self) {
        if self.contents == 0 {
            return;
        }
        self.contents_open = !self.contents_open;
    }

    /// The focus toggle, answering the mode it lands on (design D7).
    pub fn toggle_focus(&mut self) -> bool {
        self.focus = !self.focus;
        self.focus
    }

    /// The reader jumps to `position`, owed a report (design D8): an internal
    /// link's chapter, a contents entry's chapter or page. A jump that lands
    /// where the reader already is owes nothing.
    pub fn jump(&mut self, position: OpdsReadingPosition) {
        if self.position == position {
            return;
        }
        self.position = position;
        self.request = Some(ReaderRequest::Report);
    }

    /// One chapter turn (design D9), owed a report when the chapter moved.
    pub fn turn_chapter(&mut self, turn: ChapterTurn) {
        let current = self.position.spine_idx().unwrap_or(0);
        self.jump(OpdsReadingPosition::chapter(turned_chapter(
            current, self.steps, turn,
        )));
    }

    /// One page turn (design D9), owed a report when the page moved.
    pub fn turn_page(&mut self, step: i8) {
        let current = self.position.page_index().unwrap_or(0);
        self.jump(OpdsReadingPosition::page(turned_page(
            current, self.steps, step,
        )));
    }

    /// The navigation keys the open format binds (design D9).
    fn route_navigation(&mut self, key: &DomKey) {
        let shifted = key.modifiers.shift_key;
        match self.layout {
            ReaderLayout::Epub => match key.key.as_str() {
                "j" | "ArrowDown" => self.scroll(ScrollStep::Line(1)),
                "k" | "ArrowUp" => self.scroll(ScrollStep::Line(-1)),
                "PageUp" => self.scroll(ScrollStep::Page(-1)),
                " " if shifted => self.scroll(ScrollStep::Page(-1)),
                "PageDown" | " " => self.scroll(ScrollStep::Page(1)),
                "[" | "h" | "ArrowLeft" => self.turn_chapter(ChapterTurn::Previous),
                "]" | "l" | "ArrowRight" => self.turn_chapter(ChapterTurn::Next),
                _ => {}
            },
            ReaderLayout::Pages => match key.key.as_str() {
                "ArrowLeft" | "h" | "PageUp" => self.turn_page(-1),
                "ArrowRight" | "l" | " " | "PageDown" => self.turn_page(1),
                "j" | "ArrowDown" => self.scroll(ScrollStep::Line(1)),
                "k" | "ArrowUp" => self.scroll(ScrollStep::Line(-1)),
                _ => {}
            },
        }
    }

    /// One scroll of the reading pane, which the reader runs against its painted
    /// pane and clears (design D9).
    fn scroll(&mut self, step: ScrollStep) {
        self.request = Some(ReaderRequest::Scroll(step));
    }
}

/// The reader's answer for one keydown (design D9): `None` while no book is
/// open, so every key behaves as it did, and the reader's `Handled` while one
/// is — the key runs the action it names and goes no further, so no Queue or
/// Library shortcut sees it.
///
/// A chord (Ctrl, Alt, or Meta) stays the core's even while the reader is open:
/// those name window and player actions, which the reader never binds. This is
/// the one gate that drops them, so every key the reader sees is the reader's.
#[must_use]
pub fn route_reader_key(key: &DomKey, open: bool, keys: &mut ReaderKeys) -> Option<KeyOutcome> {
    if !open || key.modifiers.ctrl_key || key.meta_key || key.modifiers.alt_key {
        return None;
    }
    keys.route(key);
    Some(KeyOutcome::Handled)
}

/// The step the reader's pane paints (review fix for PR #1166): the chapter of
/// an EPUB's reading order, or the page of a PDF's or a CBZ's. A reader that
/// moves to another one starts it at the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShownStep {
    /// The chapter of the reading order that shows.
    Chapter(usize),
    /// The page of the document's order that shows.
    Page(usize),
}

/// The step `position` names, `None` for a record that names neither a chapter
/// nor a page, which the reader resolves into one before it paints (design D8).
pub(super) fn shown_step(position: OpdsReadingPosition) -> Option<ShownStep> {
    match position {
        OpdsReadingPosition::Chapter { spine_idx, .. } => Some(ShownStep::Chapter(spine_idx)),
        OpdsReadingPosition::Page { page_idx } => Some(ShownStep::Page(page_idx)),
        OpdsReadingPosition::Start | OpdsReadingPosition::Fraction { .. } => None,
    }
}
