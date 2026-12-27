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
use mbv_config::ReaderSettings;
use mbv_ebook::EbookError;

use super::render::ReaderSlot;
use crate::book::{BookResourceHost, ParsedBook};
use crate::bridge::frame::reader::GuiReaderBook;
use crate::gui_core::GuiReaderCommand;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, TimerId};
use crate::window::components::library_top_bar::HeaderPress;
use crate::window::components::reader::{
    EpubDocument, OpdsReadingPosition, PageBlock, PageDocument, ProgressDebounce, ProgressReport,
    Reader, ReaderBook, ReaderKeys, ReaderMount, ReadingProgress, open_position, parked_book_bar,
};
use crate::window::sections::Sections;

/// Which destination tab owns the currently open book and whether returning to
/// that tab should show the reader or the book library list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ReaderTabState {
    /// The destination tab position where the open book was opened.
    pub(super) tab: Option<usize>,
    /// Whether returning to `tab` from another destination should show the
    /// reader (`true`) or leave the book parked above the library list (`false`).
    pub(super) preferred: bool,
}

/// Keeps the reader slot in sync with superseding screens (Settings, Playlists,
/// Snapcast) and destination tab switches: switching away to another tab parks
/// the reader so multitasking works immediately, and switching back to the
/// book's tab resumes the reader when `preferred` is still true.
pub(super) fn use_reader_navigation(
    mut slot: Signal<ReaderSlot>,
    mount: Signal<Option<ReaderMount>>,
    mut tab_state: Signal<ReaderTabState>,
    sections: &Sections,
) {
    let reset_sections = sections.clone();
    super::render::use_reader_reset(slot, move || {
        reset_sections.settings.read().is_some()
            || reset_sections.playlists.read().is_some()
            || reset_sections.snapcast.read().screen_open
    });
    let mut screens_before = use_signal(|| false);
    let mut tab_before = use_signal(|| None::<Option<usize>>);
    let nav_sections = sections.clone();
    use_effect(move || {
        let superseding = nav_sections.settings.read().is_some()
            || nav_sections.playlists.read().is_some()
            || nav_sections.snapcast.read().screen_open;
        let current_tab = nav_sections
            .library
            .read()
            .as_ref()
            .and_then(|section| section.current_tab);
        let was_superseded = *screens_before.peek();
        if superseding != was_superseded {
            screens_before.set(superseding);
            if superseding {
                let state = *tab_state.peek();
                tab_state.set(ReaderTabState {
                    preferred: false,
                    ..state
                });
            }
        }
        let previous_tab = *tab_before.peek();
        if previous_tab != Some(current_tab) {
            tab_before.set(Some(current_tab));
            let state = *tab_state.peek();
            if state.tab.is_some() && current_tab != state.tab {
                if slot.peek().shows() {
                    slot.set(ReaderSlot::default());
                }
            } else if !superseding
                && previous_tab.is_some()
                && state.tab.is_some()
                && current_tab == state.tab
                && state.preferred
                && mount.peek().is_some()
                && !slot.peek().shows()
            {
                slot.set(ReaderSlot {
                    open: true,
                    focus_mode: false,
                });
            }
        }
    });
}

/// Immediate reader reaction to a top-bar or rail destination press: clicking
/// another destination parks the reader right away (even from Focus mode),
/// clicking the book's own tab while reading flips to the book library, and
/// clicking back to the book's tab from another destination resumes reading
/// when the reader was last active there.
pub(super) fn destination_pressed_for_reader(
    press: HeaderPress,
    current_tab: Option<usize>,
    mut slot: Signal<ReaderSlot>,
    mount: Signal<Option<ReaderMount>>,
    mut tab_state: Signal<ReaderTabState>,
) {
    let HeaderPress::Destination(pressed) = press else {
        return;
    };
    let state = *tab_state.peek();
    if slot.peek().shows() {
        if state.tab == Some(pressed) {
            tab_state.set(ReaderTabState {
                preferred: false,
                ..state
            });
        }
        slot.set(ReaderSlot::default());
    } else if state.tab == Some(pressed)
        && current_tab != Some(pressed)
        && state.preferred
        && mount.peek().is_some()
    {
        slot.set(ReaderSlot {
            open: true,
            focus_mode: false,
        });
    }
}

/// The window's reader mount, `None` until the core opens a book.
///
/// The mount follows the reader section: a book the core has open becomes the
/// mount the Library panel's slot paints, and a section that carries none
/// closes it. The effect reads the section in its own body, so each book the
/// core opens re-runs it — a second book opened without a close replaces the
/// first, and a book the window closed but the core has not dropped yet never
/// comes back, because a close writes [`ReaderSlot::default`] and no mount.
/// A screen that took the slot writes that same default while the mount stays,
/// so a Read that hands the book back shows the slot again over the mount it
/// kept, at the position the core settled. Only a Read does (fix for PR #1166):
/// the frame carries the serial of the Read that opened the book, and a section
/// the core sends again for a settled position alone keeps the serial the
/// window already showed, so the answer never lifts the reader over that
/// screen.
pub(super) fn use_reader_mount(
    mut slot: Signal<ReaderSlot>,
    mut keys: Signal<ReaderKeys>,
    mut tab_state: Signal<ReaderTabState>,
) -> Signal<Option<ReaderMount>> {
    let mut mount = use_signal(|| None::<ReaderMount>);
    // The book the mount above was built for: the core hands the same book back
    // on every tick, so the effect mounts one book once.
    let mut opened = use_signal(|| None::<String>);
    // The Read serial whose slot the window has shown. A Read the window has
    // not shown yet is the one thing that shows the slot again.
    let mut shown = use_signal(|| None::<u64>);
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
                tab_state.set(ReaderTabState::default());
            }
            return;
        };
        let book = frame.book.clone();
        // One book mounts once: the core hands the same book back on every
        // tick. A book the window closed and reopened before the core dropped
        // its bytes mounts again, because the window holds no mount for the
        // identity the effect already saw.
        if opened.peek().as_deref() == Some(book.book_id.as_str()) && mount.peek().is_some() {
            // The core settles the position after the book opens (design D8):
            // the mount moves to it, and the reader reseeds the place it shows.
            let mounted = mount.peek().clone();
            if let Some(mounted) = mounted
                && mounted.position != frame.position
            {
                mount.set(Some(ReaderMount {
                    position: frame.position,
                    ..mounted
                }));
            }
            // A screen that took the slot returns the reader to the window's own
            // state (design D7, fix for PR #1166): the core still holds the book,
            // so Read on it mounts nothing new and re-showing the slot is what
            // brings the reading back, where the mount's position puts it. The
            // Read's serial is what tells that Read from a settled position.
            if *shown.peek() != Some(frame.read) {
                shown.set(Some(frame.read));
                let active = sections
                    .library
                    .peek()
                    .as_ref()
                    .and_then(|section| section.current_tab);
                let previous_tab = tab_state.peek().tab;
                tab_state.set(ReaderTabState {
                    tab: active.or(previous_tab),
                    preferred: true,
                });
                let yielded = *slot.peek();
                if !yielded.shows() {
                    slot.set(ReaderSlot {
                        open: true,
                        ..yielded
                    });
                }
            }
            return;
        }
        // The book opens on the host alone: the session every `mbv-book://` URL
        // of it carries and the container its reader paints both come back from
        // there, so an EPUB, a comic, and a PDF are each read once. A book the
        // host cannot open still paints its reason, under a session that
        // answers empty (D6).
        let (session_id, document) = match host.open_book(Arc::clone(&book.bytes), book.format) {
            Ok(opened) => (opened.session_id, reader_book(&book, &opened.book)),
            Err(error) => (0, blocked(&book, &error)),
        };
        let opening = open_position(&document, frame.position);
        // The reader's own state opens with the book (design D9): the state the
        // reader paints and the key router moves, seeded from the book, the
        // `[reader]` settings, and the resolved opening position, before the
        // first frame paints it.
        keys.set(ReaderKeys::for_book(&document, &frame.settings, opening));
        opened.set(Some(book.book_id.clone()));
        shown.set(Some(frame.read));
        let active = sections
            .library
            .peek()
            .as_ref()
            .and_then(|section| section.current_tab);
        tab_state.set(ReaderTabState {
            tab: active,
            preferred: true,
        });
        mount.set(Some(ReaderMount::open(
            document,
            session_id,
            frame.settings,
            frame.position,
        )));
        let current = *slot.peek();
        slot.set(ReaderSlot {
            open: true,
            ..current
        });
    });
    mount
}

/// The book the reader paints: the container the host parsed, as the format
/// the catalog named.
fn reader_book(book: &GuiReaderBook, parsed: &ParsedBook) -> ReaderBook {
    match parsed {
        ParsedBook::Epub(epub) => ReaderBook::Epub(Arc::new(EpubDocument::open(
            Arc::clone(&book.bytes),
            Arc::clone(epub),
        ))),
        ParsedBook::Pdf(pdf) => {
            ReaderBook::Pages(Arc::new(PageDocument::pdf(Arc::clone(pdf), &book.title)))
        }
        ParsedBook::Cbz(cbz) => {
            ReaderBook::Pages(Arc::new(PageDocument::cbz(Arc::clone(cbz), &book.title)))
        }
    }
}

/// A book whose container did not open, painting the reason the host gave: a
/// PDF that asks for a password says so, and every other failure says what went
/// wrong.
fn blocked(book: &GuiReaderBook, error: &EbookError) -> ReaderBook {
    let block = match error {
        EbookError::EncryptedPdf => PageBlock::Encrypted,
        error => PageBlock::Unreadable {
            detail: error.to_string(),
        },
    };
    ReaderBook::Pages(Arc::new(PageDocument::blocked(&book.title, block)))
}

/// The window's progress hand-off (design D8): the reader's reports, debounced
/// over the window's clock, become the positions the core records.
///
/// A scroll parks its position and arms the idle timer afresh, and the effect
/// below hands the position over once that timer lands; a chapter change, a
/// page jump, and a close report at once, so the core's own upload reads the
/// position the reader left. The reader's first movement after the book opened
/// (`opened_at`) reports at once too, so the core hears the reading moved
/// before a slow `KOSync` answer can settle it (fix for PR #1166). The debounce
/// and its effect live in the reader's scope, so closing the reader drops
/// whatever waited with it.
pub(super) fn use_progress_sink(opened_at: OpdsReadingPosition) -> EventHandler<ProgressReport> {
    let clock = consume_context::<Arc<dyn Clock>>();
    let link = consume_context::<CoreLink>();
    let mut fired = consume_context::<FiredTimers>();
    let debounce = use_hook(|| Rc::new(RefCell::new(ProgressDebounce::new(opened_at))));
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
    // The reader that goes hands over what it owed (change
    // `add-opds-ebook-reader`, fix for PR #1166): a screen that replaces the
    // reader — Settings, Playlists, Snapcast — drops the sink without a close,
    // so the position a scroll parked is reported here rather than lost with
    // the timer. A reader that did not move reports nothing, because only a
    // scroll parks a position. No idle timer outlives the reader either: the
    // drop cancels the one it leaves armed, so the window's fired list never
    // holds an id no surface consumes.
    let dropped = Rc::clone(&debounce);
    let dropped_clock = Arc::clone(&clock);
    let dropped_link = link.clone();
    use_drop(move || {
        let mut leaving = dropped.borrow_mut();
        if let Some(progress) = leaving.leave(dropped_clock.as_ref()) {
            dropped_link.reader(progress_command(progress));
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

/// The reader's command for one position and its percentage (design D8): the
/// reader reports the core's own reading position, so nothing is translated.
fn progress_command(progress: ReadingProgress) -> GuiReaderCommand {
    GuiReaderCommand::ReportProgress {
        position: progress.position,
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
    /// Which destination tab owns the open book and whether returning to it
    /// resumes the reader.
    tab_state: Signal<ReaderTabState>,
    /// The core link the close reports through, `None` in a tree with no window
    /// behind it — a headless reader test, which reports to no one.
    link: Option<CoreLink>,
}

impl ReaderWindow {
    /// Parks the reader and switches back to the book library without closing
    /// the open book, so the user can tab between the library and their reading.
    pub(super) fn show_library(&mut self) {
        let state = *self.tab_state.peek();
        self.tab_state.set(ReaderTabState {
            preferred: false,
            ..state
        });
        self.slot.set(ReaderSlot::default());
    }

    /// Returns from the book library to the open book at its current position.
    pub(super) fn resume(&mut self) {
        let state = *self.tab_state.peek();
        self.tab_state.set(ReaderTabState {
            preferred: true,
            ..state
        });
        self.slot.set(ReaderSlot {
            open: true,
            focus_mode: false,
        });
    }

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
        self.tab_state.set(ReaderTabState::default());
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

    /// Stores the display preference the reader's font, theme, fit, or zoom
    /// control changed (design D3): the core writes the `[reader]` table, so the
    /// next book and the next launch read a book at it.
    pub(super) fn save_settings(&mut self, settings: ReaderSettings) {
        if let Some(link) = &self.link {
            link.reader(GuiReaderCommand::SavePreferences { settings });
        }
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
    tab_state: Signal<ReaderTabState>,
) {
    let link = try_consume_context::<CoreLink>();
    provide_context(ReaderWindow {
        slot,
        mount,
        keys,
        tab_state,
        link,
    });
    // The reader paints the state the key router moves (design D9): one value in
    // the window's own scope, provided to the reader the slot mounts.
    provide_context(keys);
}

/// The tab bar shown above the book library while a book is open and parked,
/// allowing one-click switching back into the open book or closing it.
#[component]
pub(super) fn ParkedBookBar(title: String) -> Element {
    let window = try_consume_context::<ReaderWindow>();
    let on_resume = Callback::new({
        let window = window.clone();
        move |()| {
            if let Some(mut window) = window.clone() {
                window.resume();
            }
        }
    });
    let on_close = Callback::new(move |()| {
        if let Some(mut window) = window.clone() {
            window.close();
        }
    });
    parked_book_bar(&title, on_resume, on_close)
}

/// One reader's mount in the Library panel's slot (design D5, D7, D8): the
/// book's chapter or page, its window's controls, and the progress sink its
/// reports are debounced onto.
///
/// A component of its own, so the debounce's hook and its timer effect belong to
/// the reader's scope: closing the reader drops the hook with the book, and the
/// effect only ever watches the timer the reader it belongs to armed.
#[component]
pub(super) fn ReaderHost(mount: ReaderMount, hero_width: f32) -> Element {
    let opening = mount
        .book
        .as_ref()
        .map_or(mount.position, |book| open_position(book, mount.position));
    let on_progress = use_progress_sink(opening);
    let window = try_consume_context::<ReaderWindow>();
    let on_library = window.clone().map(|window| {
        let mut window = window;
        EventHandler::new(move |()| window.show_library())
    });
    let on_close = window.clone().map(|window| {
        let mut window = window;
        EventHandler::new(move |()| window.close())
    });
    let on_focus = window.clone().map(|window| {
        let mut window = window;
        EventHandler::new(move |focus: bool| window.set_focus(focus))
    });
    let on_settings = window.map(|window| {
        let mut window = window;
        EventHandler::new(move |settings: ReaderSettings| window.save_settings(settings))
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
            hero_width,
            on_progress: Some(on_progress),
            on_library,
            on_close,
            on_focus,
            on_settings,
        }
    }
}

#[cfg(test)]
mod tests;
