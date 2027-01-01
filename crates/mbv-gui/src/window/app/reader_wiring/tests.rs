//! Unit tests of the reader's window wiring (design D4, D8 of
//! `add-opds-ebook-reader`): the mappings the mount and the progress sink make,
//! and the position a reader hands the core as it goes. The sink's own test
//! mounts a headless document over a recording clock and a core channel, so it
//! opens no window and waits for nothing.

use crate::core_thread::test_input_channel;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::OpdsReadingPosition;
use mbv_config::ReaderSettings;
use mbv_ebook::EbookError;
use mbv_opds::BookFormat;

use super::{
    ReaderTabState, blocked, destination_pressed_for_reader, progress_command, use_progress_sink,
    use_reader_mount,
};
use crate::book::BookResourceHost;
use crate::bridge::frame::reader::{GuiReaderBook, GuiReaderFrame};
use crate::core_thread::CoreInput;
use crate::gui_core::GuiReaderCommand;
use crate::window::app::render::ReaderSlot;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::library_top_bar::HeaderPress;
use crate::window::components::reader::{
    PageBlock, ProgressKind, ProgressReport, ReaderKeys, ReaderMount, ReadingProgress,
};
use crate::window::sections::{SectionRef, Sections};
use crate::window::test_fixture::poll_until_idle;

/// Contract (design D8): a chapter position reports the spine document and the
/// fraction of its scroll range, and the book's percentage with them, so the
/// core records what the reader showed.
#[test]
fn a_chapter_position_reports_its_document_and_fraction() {
    let progress = ReadingProgress {
        position: OpdsReadingPosition::Chapter {
            spine_idx: 4,
            scroll_fraction: 0.25,
        },
        percentage: 0.375,
    };
    assert_eq!(
        progress_command(progress),
        GuiReaderCommand::ReportProgress {
            position: OpdsReadingPosition::Chapter {
                spine_idx: 4,
                scroll_fraction: 0.25,
            },
            percentage: 0.375,
        }
    );
}

/// Contract (design D8): a page position reports its page, so a PDF or CBZ
/// opens where its reader left it.
#[test]
fn a_page_position_reports_its_page() {
    let progress = ReadingProgress {
        position: OpdsReadingPosition::Page { page_idx: 42 },
        percentage: 0.5,
    };
    assert_eq!(
        progress_command(progress),
        GuiReaderCommand::ReportProgress {
            position: OpdsReadingPosition::Page { page_idx: 42 },
            percentage: 0.5,
        }
    );
}

/// Contract (design D6): a book the host could not open paints the reason the
/// host gave — the reader's own sentence for a PDF that asks for a password,
/// and the format reader's words for a container that does not parse.
#[test]
fn an_open_failure_paints_the_reason_the_host_gave() {
    let book = read_book("book-1");

    assert_eq!(
        block_of(&blocked(&book, &EbookError::EncryptedPdf)),
        Some(&PageBlock::Encrypted),
        "an encrypted PDF says it wants a password"
    );
    assert_eq!(
        block_of(&blocked(
            &book,
            &EbookError::InvalidPdf {
                detail: "the document is not a readable PDF".to_owned(),
            }
        )),
        Some(&PageBlock::Unreadable {
            detail: "invalid PDF: the document is not a readable PDF".to_owned(),
        }),
        "another failure says what went wrong"
    );
}

/// The catalog book `book_id` as one Read hands it over: its bytes are a handle
/// the window has not mounted, and its container never opens, so the mount
/// paints the reason and still carries the position the core settled.
fn read_book(book_id: &str) -> GuiReaderBook {
    GuiReaderBook {
        book_id: book_id.to_owned(),
        title: "Fixture".to_owned(),
        format: BookFormat::Pdf,
        bytes: Arc::new(Vec::new()),
    }
}

/// The reason the page document in `book` paints.
fn block_of(book: &crate::window::components::reader::ReaderBook) -> Option<&PageBlock> {
    match book {
        crate::window::components::reader::ReaderBook::Pages(document) => document.block(),
        crate::window::components::reader::ReaderBook::Epub(_) => None,
    }
}

/// What the mount's host hands the test: the reader section the core writes,
/// and the two facts the mount effect writes.
struct Facts {
    reader: Signal<Option<SectionRef<GuiReaderFrame>>>,
    slot: Signal<ReaderSlot>,
    mount: Signal<Option<ReaderMount>>,
    tab_state: Signal<ReaderTabState>,
}

#[derive(Clone)]
struct WiringProps {
    handle: Rc<RefCell<Option<Facts>>>,
}

/// The reader's wiring in the window's own context (design D4, D5): the mount
/// effect over the reader section the test writes as the core's batch does,
/// and over a book host of its own, so no window opens.
fn wiring_host(props: WiringProps) -> Element {
    let WiringProps { handle } = props;
    let host = use_hook(BookResourceHost::spawn);
    provide_context(host);
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    let slot = use_signal(ReaderSlot::default);
    let keys = use_signal(ReaderKeys::default);
    let tab_state = use_signal(ReaderTabState::default);
    let mount = use_reader_mount(slot, keys, tab_state);
    handle.borrow_mut().replace(Facts {
        reader: sections.reader,
        slot,
        mount,
        tab_state,
    });
    rsx! {
        div { "reader wiring host" }
    }
}

/// One mounted wiring host, with the signals the test drives.
struct Wired {
    doc: DioxusDocument,
    facts: Facts,
    /// The serial of the Read the core has handed the window: a Read takes the
    /// next one, and a settled position keeps it.
    read: u64,
    /// The book the core handed the window last.
    book: Option<GuiReaderBook>,
}

impl Wired {
    /// The slot the window holds now.
    fn slot(&mut self) -> ReaderSlot {
        let slot = self.facts.slot;
        self.doc.vdom.in_runtime(move || slot.cloned())
    }

    /// The mount the window holds now.
    fn mount(&mut self) -> Option<ReaderMount> {
        let mount = self.facts.mount;
        self.doc.vdom.in_runtime(move || mount.cloned())
    }

    /// The core hands the window `book` at `position` under the Read serial it
    /// has reached, as one reader section carries it, and the mount effect
    /// lands.
    fn hand(&mut self, book: GuiReaderBook, position: OpdsReadingPosition) {
        let mut reader = self.facts.reader;
        let frame = GuiReaderFrame {
            book,
            settings: ReaderSettings::default(),
            position,
            read: self.read,
        };
        self.doc
            .vdom
            .in_runtime(move || reader.set(Some(SectionRef::new(frame))));
        poll_until_idle(&mut self.doc);
    }

    /// The core answers a Read with `book` at `position`: the book opens under
    /// a Read serial the window has not seen.
    fn core_opens(&mut self, book: GuiReaderBook, position: OpdsReadingPosition) {
        self.read += 1;
        self.book = Some(book.clone());
        self.hand(book, position);
    }

    /// The core settles the position of the book it handed last, as a slow
    /// `KOSync` read answers: a new position under the same Read.
    fn core_settles(&mut self, position: OpdsReadingPosition) {
        let book = self
            .book
            .clone()
            .expect("a Read handed the window its book");
        self.hand(book, position);
    }

    /// A screen takes the reader's slot, as `use_reader_reset` writes it, and
    /// the window paints that screen.
    fn screen_takes_the_slot(&mut self) {
        let mut slot = self.facts.slot;
        self.doc
            .vdom
            .in_runtime(move || slot.set(ReaderSlot::default()));
        poll_until_idle(&mut self.doc);
    }
}

/// One mounted wiring host over a book host and a section store of its own.
fn wired() -> Wired {
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            wiring_host,
            WiringProps {
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let facts = handle
        .borrow_mut()
        .take()
        .expect("the host handed its signals over");
    Wired {
        doc,
        facts,
        read: 0,
        book: None,
    }
}

/// Contract (design D5, D7 of `add-opds-ebook-reader`; fix for PR #1166): a
/// screen that takes the reader's slot leaves the window's mount behind, so a
/// Read of the book the core still holds shows the reader again — at the
/// position the core settled for it, not at the book's start.
#[test]
fn a_read_of_the_held_book_shows_the_reader_again() {
    let mut window = wired();
    window.core_opens(read_book("book-1"), OpdsReadingPosition::page(7));
    assert!(window.slot().shows(), "the first Read shows the reader");
    window.screen_takes_the_slot();
    assert!(!window.slot().shows(), "the screen took the reader's slot");

    window.core_opens(read_book("book-1"), OpdsReadingPosition::page(42));

    assert!(window.slot().shows(), "the reader came back");
    assert_eq!(
        window.mount().map(|mount| mount.position),
        Some(OpdsReadingPosition::page(42)),
        "the reader shows the position the reading left"
    );
}

/// Contract (design D7, D8 of `add-opds-ebook-reader`; fix for PR #1166): the
/// core settles the reading position after a book opens, and that answer moves
/// the mount without lifting the reader over a screen that took its slot. Only
/// a Read shows the slot again, and a settle is not a Read.
#[test]
fn a_settled_position_never_lifts_the_reader_over_a_screen() {
    let mut window = wired();
    window.core_opens(read_book("book-1"), OpdsReadingPosition::page(7));
    window.screen_takes_the_slot();

    window.core_settles(OpdsReadingPosition::page(42));

    assert!(
        !window.slot().shows(),
        "a position the worker settled is no Read"
    );
    assert_eq!(
        window.mount().map(|mount| mount.position),
        Some(OpdsReadingPosition::page(42)),
        "the mount keeps the position the core settled"
    );
}

/// What one reader's sink handed the test: the window's fact that mounts the
/// reader, and the sink the reader's reports reach.
struct SinkFacts {
    /// Whether the reader shows, which the test clears to replace it, as
    /// Settings, Playlists, and Snapcast do.
    open: Signal<bool>,
    /// The window's progress sink.
    report: EventHandler<ProgressReport>,
}

/// The test's handle on one reader's sink: two handles are one only when they
/// share the cell, so the reader never re-renders for a new one.
#[derive(Clone)]
struct Sink(Rc<RefCell<Option<SinkFacts>>>);

impl Sink {
    /// A handle nothing has handed its sink over to yet.
    fn new() -> Self {
        Self(Rc::new(RefCell::new(None)))
    }

    /// The sink the reader handed over, taken so the test reads it once.
    fn take(&self) -> Option<SinkFacts> {
        self.0.borrow_mut().take()
    }
}

impl PartialEq for Sink {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The sink fixture's props: the core channel the window reports through, and
/// the handle the host hands the test.
#[derive(Clone)]
struct SinkProps {
    /// The core channel the reader's reports travel.
    link: CoreLink,
    /// The handle that carries the sink the reader took.
    sink: Sink,
}

/// The window over one reader: the reader shows until `open` clears, and the
/// screen that replaces it keeps the window, so only the reader goes.
fn sink_host(props: SinkProps) -> Element {
    let SinkProps { link, sink } = props;
    let clock: Arc<dyn Clock> = use_hook(|| Arc::new(RecordingClock::new()));
    provide_context(clock);
    let fired = use_hook(FiredTimers::new);
    provide_context(fired);
    let link = use_hook(move || link);
    provide_context(link);
    let open = use_signal(|| true);
    let showing = open();
    rsx! {
        if showing {
            SinkReader { open, sink }
        }
    }
}

/// One reader that shows: it takes the window's progress sink and hands it to
/// the test, as the reader the Library panel's slot paints does. The book it
/// mounts opened at the top of chapter 1, as a book this device never read does.
#[component]
fn SinkReader(open: Signal<bool>, sink: Sink) -> Element {
    let report = use_progress_sink(OpdsReadingPosition::chapter(0));
    sink.0.borrow_mut().replace(SinkFacts { open, report });
    rsx! {
        div { "the reader" }
    }
}

/// One mounted sink host over `link`, with the sink it handed the test.
fn mounted_sink(link: CoreLink) -> (DioxusDocument, SinkFacts) {
    let sink = Sink::new();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            sink_host,
            SinkProps {
                link,
                sink: sink.clone(),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let facts = sink.take().expect("the reader handed its sink over");
    (doc, facts)
}

/// The report a scroll parks: the middle of chapter 3.
fn scrolled() -> ProgressReport {
    ProgressReport {
        progress: ReadingProgress {
            position: OpdsReadingPosition::Chapter {
                spine_idx: 3,
                scroll_fraction: 0.5,
            },
            percentage: 0.25,
        },
        kind: ProgressKind::Scroll,
    }
}

/// Contract (change `add-opds-ebook-reader`, design D8; fix for PR #1166): the
/// reader's first movement after a book opens reaches the core at once, so a
/// `KOSync` read that answers late settles a reading the reader already left
/// instead of moving it back. Every scroll after it waits out the idle window.
#[test]
fn a_readers_first_movement_reaches_the_core_at_once() {
    let (core, arriving) = test_input_channel();
    let (doc, facts) = mounted_sink(CoreLink::new(core));
    let report = facts.report;

    doc.vdom.in_runtime(move || report.call(scrolled()));

    let CoreInput::Reader(command) = arriving
        .try_recv()
        .expect("the first movement is reported at once")
    else {
        panic!("a movement reports a reading position");
    };
    assert_eq!(command, progress_command(scrolled().progress));
}

/// Contract (change `add-opds-ebook-reader`, design D8; fix for PR #1166): a
/// reader a screen replaces reports the position its last scroll parked, so a
/// reading the window drops without a close still reaches the core — and only
/// that position, because the reader's first movement already reported.
#[test]
fn a_reader_a_screen_replaces_reports_the_position_that_waited() {
    let (core, arriving) = test_input_channel();
    let (mut doc, facts) = mounted_sink(CoreLink::new(core));
    let report = facts.report;
    doc.vdom.in_runtime(move || report.call(scrolled()));
    doc.vdom.in_runtime(move || report.call(scrolled()));
    assert!(
        arriving.try_recv().is_ok(),
        "the reader's first movement reached the core at once"
    );
    assert!(
        arriving.try_recv().is_err(),
        "a later scroll waits out the idle window"
    );

    let mut open = facts.open;
    doc.vdom.in_runtime(move || open.set(false));
    poll_until_idle(&mut doc);

    let CoreInput::Reader(command) = arriving
        .try_recv()
        .expect("the replaced reader reports the position it left")
    else {
        panic!("the replaced reader reports a reading position");
    };
    assert_eq!(
        command,
        progress_command(scrolled().progress),
        "the replaced reader reports the place it left"
    );
    assert!(
        arriving.try_recv().is_err(),
        "the replaced reader reports the position once"
    );
}

/// Regression (PR #1166 manual testing): clicking another destination tab while
/// reading parks the reader (dropping focus) so multitasking works, returning
/// to the book's tab resumes reading, and clicking the book's own tab while
/// reading switches back to the book library without closing the book.
#[test]
fn destination_presses_park_resume_and_tab_between_reader_and_library() {
    let mut window = wired();
    window.core_opens(read_book("book-1"), OpdsReadingPosition::page(7));
    let mut slot = window.facts.slot;
    let mount = window.facts.mount;
    let mut tab_state = window.facts.tab_state;
    window.doc.vdom.in_runtime(move || {
        tab_state.set(ReaderTabState {
            tab: Some(7),
            preferred: true,
        });
        slot.set(ReaderSlot {
            open: true,
            focus_mode: true,
        });
    });

    // Click Music (tab 5) while reading in focus mode: parks reader, keeps book mounted.
    window.doc.vdom.in_runtime(move || {
        destination_pressed_for_reader(
            HeaderPress::Destination(5),
            Some(7),
            slot,
            mount,
            tab_state,
        );
    });
    assert_eq!(window.slot(), ReaderSlot::default());
    assert!(window.mount().is_some());

    // Click Books (tab 7) from Music: resumes reading automatically.
    window.doc.vdom.in_runtime(move || {
        destination_pressed_for_reader(
            HeaderPress::Destination(7),
            Some(5),
            slot,
            mount,
            tab_state,
        );
    });
    assert!(window.slot().shows());

    // Click Books (tab 7) again while reading: flips to Books library without closing book.
    window.doc.vdom.in_runtime(move || {
        destination_pressed_for_reader(
            HeaderPress::Destination(7),
            Some(7),
            slot,
            mount,
            tab_state,
        );
    });
    assert_eq!(window.slot(), ReaderSlot::default());
    assert!(window.mount().is_some());
    assert!(
        !window
            .doc
            .vdom
            .in_runtime(move || tab_state.read().preferred)
    );
}
