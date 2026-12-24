//! The reader's place in the window (design D5, D6, D7 of
//! `add-opds-ebook-reader`): the book the window has open and the `[reader]`
//! settings the reader paints it with, in one value the Read action writes as
//! it opens a book.
//!
//! The mount lives here rather than in `app.rs` because the root only reads it:
//! the Library panel's slot paints the reader for it, and a window with no book
//! open keeps the slot's own empty box. The core owns the open book — the Read
//! action ends in its cache and its bytes — so the window builds the mount from
//! the reader section and hands the book's bytes to the one [`BookResourceHost`]
//! the net provider answers `mbv-book://` requests from (design D6), which is
//! what gives the mount the session its images and pages load through.
//!
//! The reader's own controls write the two window facts back through
//! [`ReaderWindow`], so the toolbar's Back and focus controls act on the window
//! that owns them and the reader holds no second copy.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use dioxus_native::prelude::*;
use mbv_client_core::OpdsReadingPosition;
use mbv_ebook::BookFormat;
use mbv_opds::BookFormat as OpdsBookFormat;

use super::render::ReaderSlot;
use crate::book::BookResourceHost;
use crate::bridge::frame::reader::GuiReaderBook;
use crate::gui_core::GuiReaderCommand;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, TimerId};
use crate::window::components::reader::{
    EpubDocument, PageBlock, PageDocument, ProgressDebounce, ProgressReport, Reader, ReaderBook,
    ReaderKeys, ReaderMount, ReadingPosition, ReadingProgress,
};
use crate::window::sections::Sections;

/// The window's reader mount, `None` until the core opens a book.
///
/// The mount follows the reader section: a book the core has open becomes the
/// mount the Library panel's slot paints, and a section that carries none
/// closes it. The effect reads the section in its own body, so each book the
/// core opens re-runs it — a second book opened without a close replaces the
/// first, and a book the window closed but the core has not dropped yet never
/// comes back, because a close writes [`ReaderSlot::default`] and no mount.
pub(super) fn use_reader_mount(
    mut slot: Signal<ReaderSlot>,
    mut keys: Signal<ReaderKeys>,
) -> Signal<Option<ReaderMount>> {
    let mut mount = use_signal(|| None::<ReaderMount>);
    // The book the mount above was built for: the core hands the same book back
    // on every tick, so the effect mounts one book once.
    let mut opened = use_signal(|| None::<String>);
    let sections = consume_context::<Sections>();
    let host = consume_context::<BookResourceHost>();
    use_effect(move || {
        let Some(frame) = sections.reader.cloned() else {
            if opened.peek().is_some() {
                opened.set(None);
                mount.set(None);
                host.close_book();
                slot.set(ReaderSlot::default());
                keys.set(ReaderKeys::default());
            }
            return;
        };
        let book = frame.book.clone();
        // One book mounts once: the core hands the same book back on every
        // tick. A book the window closed and reopened before the core dropped
        // its bytes mounts again, because the window holds no mount for the
        // identity the effect already saw.
        if opened.peek().as_deref() == Some(book.book_id.as_str()) && mount.peek().is_some() {
            return;
        }
        // The bytes open on the host first: the session every `mbv-book://` URL
        // of this book carries comes from it, so a book the host cannot open
        // still paints its reason under a session that answers empty (D6).
        let session_id = host
            .open_book(book.bytes.as_slice().to_vec(), ebook_format(book.format))
            .unwrap_or_default();
        let document = reader_book(&book);
        // The reader's own state opens with the book (design D9): the state the
        // reader paints and the key router moves, seeded from the book and the
        // `[reader]` settings before the first frame paints it.
        keys.set(ReaderKeys::for_book(
            &document,
            &frame.settings,
            ReadingPosition::default(),
        ));
        opened.set(Some(book.book_id.clone()));
        mount.set(Some(ReaderMount::open(
            document,
            session_id,
            frame.settings,
            ReadingPosition::default(),
        )));
        let current = *slot.peek();
        slot.set(ReaderSlot {
            open: true,
            ..current
        });
    });
    mount
}

/// The book the reader paints: the bytes opened as the format the catalog
/// named, or the reason they do not open, which the reader paints in place of a
/// page.
fn reader_book(book: &GuiReaderBook) -> ReaderBook {
    match book.format {
        OpdsBookFormat::Epub => match EpubDocument::open(book.bytes.as_slice().to_vec()) {
            Ok(document) => ReaderBook::Epub(Arc::new(document)),
            Err(error) => blocked(book, &error),
        },
        OpdsBookFormat::Pdf => ReaderBook::Pages(Arc::new(PageDocument::open_pdf(
            book.bytes.as_slice(),
            &book.title,
        ))),
        OpdsBookFormat::Cbz => ReaderBook::Pages(Arc::new(PageDocument::open_cbz(
            book.bytes.as_slice(),
            &book.title,
        ))),
    }
}

/// A book whose container could not open, painting the reason.
fn blocked(book: &GuiReaderBook, error: &dyn std::fmt::Display) -> ReaderBook {
    ReaderBook::Pages(Arc::new(PageDocument::blocked(
        &book.title,
        PageBlock::Unreadable {
            detail: error.to_string(),
        },
    )))
}

/// The book format the host opens, from the format the catalog named.
fn ebook_format(format: OpdsBookFormat) -> BookFormat {
    match format {
        OpdsBookFormat::Epub => BookFormat::Epub,
        OpdsBookFormat::Cbz => BookFormat::Cbz,
        OpdsBookFormat::Pdf => BookFormat::Pdf,
    }
}

/// The window's progress hand-off (design D8): the reader's reports, debounced
/// over the window's clock, become the positions the core records.
///
/// A scroll parks its position and arms the idle timer afresh, and the effect
/// below hands the position over once that timer lands; a chapter change, a
/// page jump, and a close report at once, so the core's own upload reads the
/// position the reader left. The debounce and its effect live in the reader's
/// scope, so closing the reader drops whatever waited with it.
pub(super) fn use_progress_sink() -> EventHandler<ProgressReport> {
    let clock = consume_context::<Arc<dyn Clock>>();
    let link = consume_context::<CoreLink>();
    let mut fired = consume_context::<FiredTimers>();
    let debounce = use_hook(|| Rc::new(RefCell::new(ProgressDebounce::new())));
    // The idle timer the wait rides, as the effect below reads it: a signal, so
    // arming a wait re-runs the effect that consumes the timer's id, and the
    // effect only reaches the fired list once it has a timer to look for.
    let mut armed = use_signal(|| None::<TimerId>);
    let ticking = Rc::clone(&debounce);
    let ticked_link = link.clone();
    use_effect(move || {
        let wanted = *armed.read();
        let Some(timer) = wanted else {
            return;
        };
        if !fired.take(timer) {
            return;
        }
        armed.set(None);
        if let Some(progress) = ticking.borrow_mut().due(timer) {
            ticked_link.reader(progress_command(progress));
        }
    });
    // No idle timer outlives the reader: a wait the reader left armed when it
    // closed reports nothing, so the window's fired list never holds an id no
    // surface consumes.
    let dropped_clock = Arc::clone(&clock);
    use_drop(move || {
        let waiting = *armed.peek();
        if let Some(timer) = waiting {
            dropped_clock.cancel(timer);
        }
    });
    let reported_link = link;
    let mut reported_armed = armed;
    EventHandler::new(move |report: ProgressReport| {
        let owed = debounce.borrow_mut().record(report, clock.as_ref());
        let armed_now = debounce.borrow().armed();
        reported_armed.set(armed_now);
        if let Some(progress) = owed {
            reported_link.reader(progress_command(progress));
        }
    })
}

/// The reader's command for one position and its percentage (design D8).
fn progress_command(progress: ReadingProgress) -> GuiReaderCommand {
    GuiReaderCommand::ReportProgress {
        position: match progress.position {
            ReadingPosition::Chapter {
                spine_idx,
                scroll_fraction,
            } => OpdsReadingPosition::Chapter {
                spine_idx,
                scroll_fraction,
            },
            ReadingPosition::Page { page_idx } => OpdsReadingPosition::Page { page_idx },
        },
        percentage: progress.percentage,
    }
}

/// The reader's own window state, in context while the window paints it (design
/// D7): the slot the reader holds and the book it shows, so the reader's toolbar
/// closes the reader and flips the focus mode through the window that owns both.
#[derive(Debug, Clone)]
pub(super) struct ReaderWindow {
    /// The reader's place in the Library panel's slot.
    slot: Signal<ReaderSlot>,
    /// The book the reader paints.
    mount: Signal<Option<ReaderMount>>,
    /// The state the reader paints, which the window's key router moves (design
    /// D9).
    keys: Signal<ReaderKeys>,
    /// The core link the close reports through, `None` in a tree with no window
    /// behind it — a headless reader test, which reports to no one.
    link: Option<CoreLink>,
}

impl ReaderWindow {
    /// Closes the reader: the core drops the book it has open (design D4), and
    /// the slot returns to the destination behind the reader, so the window
    /// shows the Books destination again (design D7).
    pub(super) fn close(&mut self) {
        if let Some(link) = &self.link {
            link.reader(GuiReaderCommand::Close);
        }
        self.slot.set(ReaderSlot::default());
        self.mount.set(None);
        // The state goes with the book: a window that opens another book seeds a
        // fresh one, and nothing a closed reader held paints again (design D9).
        self.keys.set(ReaderKeys::default());
    }

    /// Writes the focus mode the reader's focus control asked for, which
    /// collapses the Queue column and fills the window with the reader, or
    /// restores the two columns (design D7).
    pub(super) fn set_focus(&mut self, focus_mode: bool) {
        let mut slot = self.slot;
        let current = *slot.peek();
        slot.set(ReaderSlot {
            focus_mode,
            ..current
        });
    }
}

/// Provides [`ReaderWindow`] to the reader's toolbar (design D7): the root holds
/// the slot and the mount, so the reader's own controls resolve both through one
/// handle. The core link joins it when the window has one, so a close reaches
/// the core's open book. A window that provides nothing leaves the controls
/// reporting to no one, which is what a headless test paints.
pub(super) fn provide_reader_window(
    slot: Signal<ReaderSlot>,
    mount: Signal<Option<ReaderMount>>,
    keys: Signal<ReaderKeys>,
) {
    let link = try_consume_context::<CoreLink>();
    provide_context(ReaderWindow {
        slot,
        mount,
        keys,
        link,
    });
    // The reader paints the state the key router moves (design D9): one value in
    // the window's own scope, provided to the reader the slot mounts.
    provide_context(keys);
}

/// One reader's mount in the Library panel's slot (design D5, D7, D8): the
/// book's chapter or page, its window's controls, and the progress sink its
/// reports are debounced onto.
///
/// A component of its own, so the debounce's hook and its timer effect belong to
/// the reader's scope: closing the reader drops the hook with the book, and the
/// effect only ever watches the timer the reader it belongs to armed.
#[component]
pub(super) fn ReaderHost(mount: ReaderMount) -> Element {
    let on_progress = use_progress_sink();
    let window = try_consume_context::<ReaderWindow>();
    let on_close = window.clone().map(|window| {
        let mut window = window;
        EventHandler::new(move |()| window.close())
    });
    let on_focus = window.map(|window| {
        let mut window = window;
        EventHandler::new(move |focus: bool| window.set_focus(focus))
    });
    let ReaderMount {
        book: Some(book),
        session_id,
        settings,
        position,
    } = mount
    else {
        return rsx! {};
    };
    rsx! {
        Reader {
            book,
            session_id,
            settings,
            position,
            on_progress: Some(on_progress),
            on_close,
            on_focus,
        }
    }
}

#[cfg(test)]
mod tests;
