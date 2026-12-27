//! Headless tests of the reader's key requests (design D9 of
//! `add-opds-ebook-reader`): a key the window's router routes into the reader's
//! state runs where the reader's own controls run, so an Esc request closes the
//! reader, a moved position reaches the progress sink, and a scroll request is
//! spent once. The reader owns the state it paints; these tests hand it the
//! window's, as the slot does, and read what it did with it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use dioxus_native::DioxusDocument;
use dioxus_native::prelude::*;
use mbv_config::ReaderSettings;

use super::super::{
    OpdsReadingPosition, ProgressKind, ProgressReport, Reader, ReaderBook, ReaderKeys,
    ReaderRequest, ScrollStep,
};
use super::{book, click, laid_out};
use crate::window::test_fixture::poll_until_idle;

/// What one harness's reader reported: the closes it asked for, the reports it
/// handed its sink, and the display preferences it stored, in order.
#[derive(Debug, Default)]
struct SeenInner {
    /// Every report the reader handed the harness, in order.
    reports: RefCell<Vec<ProgressReport>>,
    /// Every preference the reader handed the harness, in order.
    settings: RefCell<Vec<ReaderSettings>>,
    /// How many times the reader asked to close.
    closes: Cell<u32>,
}

/// A test's handle on what one harness's reader reported.
#[derive(Debug, Clone)]
struct Seen(Rc<SeenInner>);

impl Seen {
    /// A record nothing has reported to yet.
    fn new() -> Self {
        Self(Rc::new(SeenInner::default()))
    }

    /// Every report the reader handed the harness, in order.
    fn reports(&self) -> Vec<ProgressReport> {
        self.0.reports.borrow().clone()
    }

    /// Every preference the reader handed the harness, in order.
    fn settings(&self) -> Vec<ReaderSettings> {
        self.0.settings.borrow().clone()
    }

    /// How many times the reader asked to close.
    fn closes(&self) -> u32 {
        self.0.closes.get()
    }
}

impl PartialEq for Seen {
    /// Two records are one only when they share the list: a test's handle and
    /// the prop the harness holds are the same record.
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The state a harness provided to its reader, once the reader painted.
#[derive(Debug, Clone, Default)]
struct Store(Rc<RefCell<Option<Signal<ReaderKeys>>>>);

impl Store {
    /// The state the reader paints, which it took from this harness.
    fn keys(&self) -> Signal<ReaderKeys> {
        self.0
            .borrow()
            .expect("the harness painted its reader's state")
    }
}

impl PartialEq for Store {
    /// Two stores are one only when they share the cell: the test's handle and
    /// the prop the harness holds are the same store.
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A window-like owner over one reader: it holds the reader's state, as the
/// window's reader slot does, and provides it, so the tests write the requests a
/// key would (design D9).
#[component]
fn Keyed(
    book: ReaderBook,
    settings: ReaderSettings,
    position: OpdsReadingPosition,
    seen: Seen,
    store: Store,
) -> Element {
    let keys = use_signal(|| ReaderKeys::for_book(&book, &settings, position));
    provide_context(keys);
    store.0.borrow_mut().replace(keys);
    let reported = seen.clone();
    let on_progress = EventHandler::new(move |report: ProgressReport| {
        reported.0.reports.borrow_mut().push(report);
    });
    let stored = seen.clone();
    let on_settings = EventHandler::new(move |settings: ReaderSettings| {
        stored.0.settings.borrow_mut().push(settings);
    });
    let closed = seen;
    let on_close = EventHandler::new(move |()| {
        closed.0.closes.set(closed.0.closes.get() + 1);
    });
    rsx! {
        Reader {
            book,
            session_id: 7,
            settings,
            position,
            on_progress,
            on_close,
            on_settings,
        }
    }
}

/// One mounted reader over the fixture book, with the state it took and what it
/// reported.
struct KeyedReader {
    /// The mounted document.
    doc: DioxusDocument,
    /// The state the reader paints.
    keys: Signal<ReaderKeys>,
    /// What the reader reported.
    seen: Seen,
}

impl KeyedReader {
    /// The reader mounted over the fixture EPUB, once it has painted.
    fn open() -> Self {
        let seen = Seen::new();
        let store = Store::default();
        let mut doc = laid_out(VirtualDom::new_with_props(
            Keyed,
            KeyedProps {
                book: ReaderBook::Epub(book()),
                settings: ReaderSettings::default(),
                position: OpdsReadingPosition::default(),
                seen: seen.clone(),
                store: store.clone(),
            },
        ));
        poll_until_idle(&mut doc);
        Self {
            doc,
            keys: store.keys(),
            seen,
        }
    }

    /// The request a key would leave, and the render it answers.
    fn request(&mut self, request: ReaderRequest) {
        let mut keys = self.keys;
        self.doc
            .vdom
            .in_runtime(move || keys.write().request = Some(request));
        poll_until_idle(&mut self.doc);
    }

    /// The state the reader paints now.
    fn keys(&mut self) -> ReaderKeys {
        let keys = self.keys;
        self.doc.vdom.in_runtime(move || keys.cloned())
    }
}

// Contract 1 and 2 (design D9): the Esc a key handler writes into the reader's
// state runs the one close the toolbar's Back runs, so the reader reports its
// last position and asks the window for the way back.
#[test]
fn an_escape_request_closes_the_reader() {
    let mut reader = KeyedReader::open();
    let moved = OpdsReadingPosition::chapter(1);
    let mut keys = reader.keys;
    reader
        .doc
        .vdom
        .in_runtime(move || keys.write().position = moved);
    reader.request(ReaderRequest::Close);

    assert_eq!(reader.seen.closes(), 1, "the reader closed once");
    let report = reader
        .seen
        .reports()
        .last()
        .copied()
        .expect("the close reported the position it left");
    assert_eq!(report.kind, ProgressKind::Close);
    assert_eq!(report.progress.position, moved);
}

// Contract (change `add-opds-ebook-reader`, design D8; review fix for PR #1166):
// a reader that did not move reports nothing on close, so the position the core
// settled is not written again and a newer one the server holds survives.
#[test]
fn a_close_that_did_not_move_reports_nothing() {
    let mut reader = KeyedReader::open();

    reader.request(ReaderRequest::Close);

    assert_eq!(reader.seen.closes(), 1, "the reader still closes");
    assert!(
        reader.seen.reports().is_empty(),
        "an unmoved reader reports no position: {:?}",
        reader.seen.reports()
    );
}

// Contract 5 and 6 (design D9): a turn a key handler writes into the reader's
// state reaches the progress sink as the reader's own press does — the join
// between the router's state and the reader's reporting.
#[test]
fn a_moved_position_reaches_the_progress_sink() {
    let mut reader = KeyedReader::open();
    let moved = OpdsReadingPosition::chapter(1);
    let mut keys = reader.keys;
    reader
        .doc
        .vdom
        .in_runtime(move || keys.write().position = moved);
    reader.request(ReaderRequest::Report);

    let report = reader
        .seen
        .reports()
        .last()
        .copied()
        .expect("the move reported");
    assert_eq!(report.progress.position, moved);
    assert_eq!(report.kind, ProgressKind::Jump);
}

// Design D9: a request runs once — the reader clears the one it spent, so a
// scroll key moves the pane one step and a later render runs nothing again.
#[test]
fn a_request_is_spent_once() {
    let mut reader = KeyedReader::open();

    reader.request(ReaderRequest::Scroll(ScrollStep::Line(1)));

    assert_eq!(reader.keys().request, None, "the scroll was spent");
}

// Design D9: the reader's own controls move the state a key moves — a press of
// the toolbar's focus pill and the `f` key leave one state behind, so the two
// paths can never disagree.
#[test]
fn the_toolbars_press_moves_the_state_the_keys_move() {
    let mut reader = KeyedReader::open();

    click(&mut reader.doc, "[data-reader-focus-toggle]");

    assert!(reader.keys().focus, "the toolbar's press turned focus on");
}

// The reading size, theme, fit, and zoom are `[reader]` preferences that outlive
// the book (design D3): a size press hands the new settings to the window, and a
// write that changes no preference — focus mode — hands nothing, so the core
// saves a preference only when the reader has one to save.
#[test]
fn a_size_press_reports_the_reader_settings_once() {
    let mut reader = KeyedReader::open();
    let mut keys = reader.keys;
    reader
        .doc
        .vdom
        .in_runtime(move || keys.write().font_step(1));
    poll_until_idle(&mut reader.doc);

    assert_eq!(
        reader.seen.settings(),
        vec![ReaderSettings {
            epub_font_size_px: 20,
            ..ReaderSettings::default()
        }],
        "the size the reading took, reported once"
    );

    let mut pressed = reader.keys;
    reader
        .doc
        .vdom
        .in_runtime(move || pressed.write().toggle_focus());
    poll_until_idle(&mut reader.doc);

    assert_eq!(
        reader.seen.settings().len(),
        1,
        "focus mode is the reader's own, not a preference"
    );
}
