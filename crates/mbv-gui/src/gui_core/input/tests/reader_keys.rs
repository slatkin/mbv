//! The reader's key routing (task 8.3, design D9 of `add-opds-ebook-reader`):
//! the window's reader step runs before the Library panel's steps while the
//! reader's slot shows, so a reader key acts on the reader and no Queue or
//! Library shortcut sees it — and a window with the reader closed routes every
//! key as it did.
//!
//! The routing is the window's ([`route_reader_key`], which the root's key router
//! runs ahead of the Library steps), the gate the slot that paints the reader
//! decides ([`reader_step`]), and the state it moves is the one the reader
//! paints ([`ReaderKeys`]). The tests read all three directly, so a contract
//! pins what a key does to the reader without mounting the window; the core's
//! own routing, which the reader must not shadow, is pinned through the GUI
//! entry.

use mbv_client_core::{make_app_stub, transport_client_capabilities};
use mbv_config::{PageFitMode, ReaderSettings, ReaderTheme};
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};

use super::gui_key;
use crate::bridge::keys::{DomKey, DomModifiers};
use crate::gui_core::GuiCore;
use crate::window::app::key_router::reader_step;
use crate::window::app::render::ReaderSlot;
use crate::window::components::reader::{
    OpdsReadingPosition, ReaderKeys, ReaderLayout, ReaderRequest, ScrollStep, route_reader_key,
};
use crate::window::input::KeyOutcome;

/// A key pressed with no modifier.
fn key(name: &str) -> DomKey {
    DomKey {
        key: name.to_owned(),
        code: String::new(),
        meta_key: false,
        repeat: false,
        modifiers: DomModifiers::default(),
    }
}

/// A key pressed with shift held: `+`, `H`, and `Shift+Space`.
fn shifted(name: &str) -> DomKey {
    DomKey {
        modifiers: DomModifiers {
            shift_key: true,
            ..DomModifiers::default()
        },
        ..key(name)
    }
}

/// A key pressed with control held: a chord the reader never binds.
fn chorded(name: &str) -> DomKey {
    DomKey {
        modifiers: DomModifiers {
            ctrl_key: true,
            ..DomModifiers::default()
        },
        ..key(name)
    }
}

/// A reader over a book of `steps` steps in `layout`, opened at its first step.
fn state(layout: ReaderLayout, steps: usize) -> ReaderKeys {
    ReaderKeys {
        layout,
        steps,
        // An EPUB carries a navigation document's entries; a page fixture lists
        // none, as a comic does.
        contents: match layout {
            ReaderLayout::Epub => 3,
            ReaderLayout::Pages => 0,
        },
        position: match layout {
            ReaderLayout::Epub => OpdsReadingPosition::chapter(0),
            ReaderLayout::Pages => OpdsReadingPosition::page(0),
        },
        ..ReaderKeys::default()
    }
}

/// Whether one root keydown reaches the core at all, as the window's forwarder
/// decides it: the reader's answer is the gate the window routes through.
fn reaches_the_core(pressed: &DomKey, open: bool, state: &mut ReaderKeys) -> bool {
    route_reader_key(pressed, open, state).is_none()
}

// Contract 1 (design D9): Esc closes the contents drawer first, and the reader
// itself only once the drawer is shut — the reader stays open on the first Esc.
#[test]
fn escape_closes_the_contents_drawer_before_the_reader() {
    let mut keys = state(ReaderLayout::Epub, 3);
    keys.contents_open = true;

    assert_eq!(
        route_reader_key(&key("Escape"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );

    assert!(!keys.contents_open, "the drawer closed");
    assert_eq!(keys.request, None, "the reader stayed open");

    // The second Esc has no drawer to close, so it is the way back.
    assert_eq!(
        route_reader_key(&key("Escape"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert_eq!(
        keys.request,
        Some(ReaderRequest::Close),
        "the reader closed"
    );
}

// Contract 2 (design D9): with no drawer open, Esc closes the reader.
#[test]
fn escape_closes_the_reader_with_no_drawer_open() {
    let mut keys = state(ReaderLayout::Pages, 3);

    assert_eq!(
        route_reader_key(&key("Escape"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );

    assert_eq!(keys.request, Some(ReaderRequest::Close));
    assert!(!keys.contents_open);
}

// Contract 3 (design D9): `f` toggles focus mode.
#[test]
fn f_toggles_focus_mode() {
    let mut keys = state(ReaderLayout::Pages, 3);
    assert!(!keys.focus);

    assert_eq!(
        route_reader_key(&key("f"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert!(keys.focus, "the first press turns focus on");

    assert_eq!(
        route_reader_key(&key("f"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert!(!keys.focus, "the second press turns it off");
}

// Contract 4 (design D9): `t` toggles the contents drawer.
#[test]
fn t_toggles_the_contents_drawer() {
    let mut keys = state(ReaderLayout::Epub, 3);

    assert_eq!(
        route_reader_key(&key("t"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert!(keys.contents_open);

    assert_eq!(
        route_reader_key(&key("t"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert!(!keys.contents_open);
}

// Design D9: a book that lists no contents paints no drawer, so `t` opens none
// and the first Esc is already the way back — a comic never spends a press on an
// empty drawer.
#[test]
fn a_book_without_contents_opens_no_drawer() {
    let mut keys = state(ReaderLayout::Pages, 3);

    assert_eq!(
        route_reader_key(&key("t"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert!(!keys.contents_open, "no drawer opened");

    assert_eq!(
        route_reader_key(&key("Escape"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert_eq!(
        keys.request,
        Some(ReaderRequest::Close),
        "one Esc closes the reader"
    );
}

// Contract 5 (design D9): `]` turns to the next chapter and `[` to the previous
// one, inside the reading order, and each turn is owed a report.
#[test]
fn bracket_keys_turn_epub_chapters() {
    let mut keys = state(ReaderLayout::Epub, 3);

    assert_eq!(
        route_reader_key(&key("]"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert_eq!(keys.position.spine_idx(), Some(1));
    assert_eq!(
        keys.request,
        Some(ReaderRequest::Report),
        "the turn is owed a report"
    );

    keys.request = None;
    assert_eq!(
        route_reader_key(&key("["), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert_eq!(keys.position.spine_idx(), Some(0));

    // The start of the book turns nowhere, so it owes no report.
    keys.request = None;
    assert!(route_reader_key(&key("["), true, &mut keys).is_some());
    assert_eq!(keys.position.spine_idx(), Some(0));
    assert_eq!(keys.request, None);
}

// Contract 6 (design D9): a page book turns with the arrows, and never past
// either end of its pages.
#[test]
fn arrow_keys_turn_pdf_pages() {
    let mut keys = state(ReaderLayout::Pages, 3);

    assert_eq!(
        route_reader_key(&key("ArrowRight"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert_eq!(keys.position.page_index(), Some(1));
    assert_eq!(keys.request, Some(ReaderRequest::Report));

    assert_eq!(
        route_reader_key(&key("ArrowLeft"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert_eq!(keys.position.page_index(), Some(0));

    assert!(route_reader_key(&key("ArrowLeft"), true, &mut keys).is_some());
    assert_eq!(keys.position.page_index(), Some(0), "the first page holds");
}

// Contract 7 (design D9): `+` and `=` grow the EPUB's reading size and `-`
// shrinks it, inside the range the renderer accepts.
#[test]
fn the_size_keys_move_the_epub_reading_size() {
    let mut keys = state(ReaderLayout::Epub, 3);
    let start = keys.font_px;

    assert_eq!(
        route_reader_key(&key("+"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert!(keys.font_px > start, "`+` grows the reading size");

    let grown = keys.font_px;
    assert!(route_reader_key(&key("="), true, &mut keys).is_some());
    assert!(keys.font_px > grown, "`=` grows it too");

    let grown = keys.font_px;
    assert!(route_reader_key(&key("-"), true, &mut keys).is_some());
    assert!(keys.font_px < grown, "`-` shrinks it");
}

// Contract 8 (design D9): a page book's `+` zooms in, and `0` resets the zoom to
// the `[reader]` default at a custom fit, while `w` and `H` take the fits.
#[test]
fn the_zoom_keys_move_and_reset_the_pdf_zoom() {
    let mut keys = state(ReaderLayout::Pages, 3);
    let start = keys.zoom_percent;

    assert_eq!(
        route_reader_key(&key("+"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert!(keys.zoom_percent > start, "`+` zooms in");
    assert_eq!(keys.fit, PageFitMode::Custom, "a zoom leaves the fits");

    assert!(route_reader_key(&key("0"), true, &mut keys).is_some());
    assert_eq!(
        keys.zoom_percent,
        ReaderSettings::default().page_zoom_percent,
        "`0` resets the zoom"
    );

    assert!(route_reader_key(&key("w"), true, &mut keys).is_some());
    assert_eq!(keys.fit, PageFitMode::FitWidth);
    assert!(route_reader_key(&shifted("H"), true, &mut keys).is_some());
    assert_eq!(keys.fit, PageFitMode::FitHeight);
}

// Contract 9 (design D9): `j` scrolls the reader's own pane, and the window
// takes the key, so no Queue shortcut ever receives it. The reader takes the
// Queue surface's own movement keys with it (`Down`, `PageDown`), and leaves the
// GUI's row-move chord (`Alt+J`) to the core, which is where that move lives.
#[test]
fn j_scrolls_the_reader_and_never_reaches_the_queue() {
    let mut keys = state(ReaderLayout::Epub, 3);

    assert_eq!(
        route_reader_key(&key("j"), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert_eq!(
        keys.request,
        Some(ReaderRequest::Scroll(ScrollStep::Line(1))),
        "the reader scrolls its pane"
    );
    assert!(
        !reaches_the_core(&key("j"), true, &mut keys),
        "the Queue shortcut never sees the key"
    );

    // The Queue surface's cursor keys are the reader's own: a bare `Down` and
    // `PageDown` move the reader, never the list behind it.
    for name in ["ArrowDown", "PageDown"] {
        assert_eq!(
            route_reader_key(&key(name), true, &mut keys),
            Some(KeyOutcome::Handled),
            "{name} reached the Queue"
        );
    }

    // The chord the GUI's Queue move rides is the core's, even with a book open:
    // the reader binds no chord, so a row move is never shadowed.
    assert_eq!(
        route_reader_key(&chorded("j"), true, &mut keys),
        None,
        "the Queue's own chord reached the core"
    );

    // Closed, the same bare keys are the window's again.
    for name in ["j", "ArrowDown", "PageDown"] {
        assert_eq!(route_reader_key(&key(name), false, &mut keys), None);
    }
}

// Contract 10 (design D9): the Library's `/` never opens its field while a book
// is open — the reader takes the key even though it binds nothing to it — and
// the same key is the core's again once the book closes, where the queue
// filter's own route runs.
#[test]
fn the_library_filter_never_opens_while_the_reader_shows() {
    let mut core = GuiCore::new(make_app_stub());
    core.app
        .set_client_capabilities_for_test(transport_client_capabilities());
    let mut keys = state(ReaderLayout::Epub, 3);

    let before = keys.clone();
    assert_eq!(
        route_reader_key(&key("/"), true, &mut keys),
        Some(KeyOutcome::Handled),
        "the reader consumes the key it does not bind"
    );
    assert_eq!(
        keys, before,
        "a key the reader binds nothing to moves nothing"
    );
    assert!(!core.app.queue_filter_active(), "no field opened");

    assert_eq!(
        route_reader_key(&key("/"), false, &mut keys),
        None,
        "a window with no book leaves the key to the Library steps"
    );
    gui_key(&mut core, KeyEvent::new(Key::Char('/'), KeyModifiers::NONE));
    assert!(
        core.app.queue_filter_active(),
        "the core's own `/` ran once the reader was closed"
    );
}

// Contract 11 (design D9): with no book open every reader key is the window's as
// it was — the reader step answers nothing, so no key it binds is swallowed and
// the core and the Library steps see them all.
#[test]
fn every_key_passes_through_when_no_book_is_open() {
    let named = [
        "Escape",
        "f",
        "t",
        "j",
        "k",
        "h",
        "l",
        "[",
        "]",
        "Space",
        "+",
        "=",
        "-",
        "0",
        "w",
        "H",
        "ArrowUp",
        "ArrowDown",
        "ArrowLeft",
        "ArrowRight",
        "PageUp",
        "PageDown",
        "/",
    ];
    let mut keys = state(ReaderLayout::Epub, 3);
    let before = keys.clone();

    for name in named {
        assert_eq!(
            route_reader_key(&key(name), false, &mut keys),
            None,
            "{name} was swallowed with no book open"
        );
    }

    assert_eq!(keys, before, "no key moved a closed reader's state");
}

// Design D9: a chord stays the core's even while a book is open — the reader
// binds no Ctrl, Alt, or Meta chord, so the window's and the player's shortcuts
// still run, and a chord moves none of the reader's state.
#[test]
fn a_chord_stays_the_cores_while_a_book_is_open() {
    let mut keys = state(ReaderLayout::Epub, 3);
    let before = keys.clone();

    assert_eq!(route_reader_key(&chorded("j"), true, &mut keys), None);
    assert_eq!(route_reader_key(&chorded("t"), true, &mut keys), None);
    assert_eq!(keys, before, "a chord moved nothing");
}

// Design D9: the EPUB's map reads `Space` and `Shift+Space` as page scrolls, and
// a page book's fit keys stay unbound in a chapter view — the reader still takes
// them, so no Library or Queue control answers them either.
#[test]
fn the_epub_map_scrolls_by_page_and_leaves_the_fit_keys_unbound() {
    let mut keys = state(ReaderLayout::Epub, 3);

    assert_eq!(
        route_reader_key(&key(" "), true, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert_eq!(
        keys.request,
        Some(ReaderRequest::Scroll(ScrollStep::Page(1)))
    );

    keys.request = None;
    assert!(route_reader_key(&shifted(" "), true, &mut keys).is_some());
    assert_eq!(
        keys.request,
        Some(ReaderRequest::Scroll(ScrollStep::Page(-1)))
    );

    let fit = keys.fit;
    assert!(route_reader_key(&key("w"), true, &mut keys).is_some());
    assert!(route_reader_key(&key("0"), true, &mut keys).is_some());
    assert_eq!(keys.fit, fit, "an EPUB has no page to fit");
}

// Design D9: every action the keys reach has a pill on the toolbar, and both move
// the one state the reader paints — the theme cycle, the drawer, and the focus
// toggle included.
#[test]
fn the_toolbar_and_the_keys_move_one_state() {
    let mut keys = state(ReaderLayout::Epub, 3);

    keys.cycle_theme();
    assert_eq!(keys.theme, ReaderTheme::Sepia, "the theme cycles");

    keys.toggle_contents();
    assert!(keys.contents_open, "the drawer's toggle opens it");

    assert!(keys.toggle_focus(), "the focus toggle turns focus on");
    assert!(keys.focus);
}

// Regression (design D7 and D9 of `add-opds-ebook-reader`): a screen that
// supersedes the reader writes `ReaderSlot::default` through
// `use_reader_reset`, so the reader stops painting while the core keeps the book
// it opened — only an explicit Close clears that. The gate asked the core's
// book, so it went on swallowing every key: destination digits, `/`, the list
// arrows, `Esc`, every core keybind, with no reader on screen. The slot's
// `shows()` is the fact, so the reset hands the keys back.
#[test]
fn a_superseding_screen_hands_the_readers_keys_back() {
    // The slot a screen that supersedes the reader leaves behind.
    let superseded = ReaderSlot::default();

    // The book is still loaded in the reader's state, and every key is the
    // window's again.
    let mut keys = state(ReaderLayout::Epub, 3);
    let before = keys.clone();
    for name in [
        "Escape",
        "j",
        "k",
        "f",
        "t",
        "/",
        "[",
        "]",
        "1",
        "ArrowDown",
    ] {
        assert_eq!(
            reader_step(&key(name), superseded, &mut keys),
            None,
            "{name} was swallowed with no reader on screen"
        );
    }
    assert_eq!(before, keys, "no key moved a reader that paints nothing");

    // And the Library is the key's again: the core's own `/` runs.
    let mut core = GuiCore::new(make_app_stub());
    core.app
        .set_client_capabilities_for_test(transport_client_capabilities());
    gui_key(&mut core, KeyEvent::new(Key::Char('/'), KeyModifiers::NONE));
    assert!(
        core.app.queue_filter_active(),
        "the Library took the key back"
    );
}

// The gate's other half (design D9): a slot that shows takes the reader's keys,
// and the Queue and Library steps never see them.
#[test]
fn the_reader_takes_the_keys_while_its_slot_shows() {
    let showing = ReaderSlot {
        open: true,
        focus_mode: false,
    };

    let mut keys = state(ReaderLayout::Epub, 3);
    assert_eq!(
        reader_step(&key("j"), showing, &mut keys),
        Some(KeyOutcome::Handled)
    );
    assert_eq!(
        keys.request,
        Some(ReaderRequest::Scroll(ScrollStep::Line(1))),
        "the key moved the reader, not the Queue"
    );

    // A key the reader binds nothing to stays the reader's: `/` never opens the
    // Library's field behind it.
    assert_eq!(
        reader_step(&key("/"), showing, &mut keys),
        Some(KeyOutcome::Handled),
        "the reader consumed the key it does not bind"
    );
}

// The gate reads the slot's `shows()`, never the book: a slot that stops showing
// the reader takes no key, whatever the core still holds and whatever focus the
// reader left behind.
#[test]
fn a_closed_slot_passes_the_keys_with_a_book_loaded() {
    let closed = ReaderSlot {
        open: false,
        focus_mode: true,
    };

    let mut keys = state(ReaderLayout::Pages, 3);
    let before = keys.clone();
    for name in ["Escape", "j", "ArrowRight", "/", "0"] {
        assert_eq!(
            reader_step(&key(name), closed, &mut keys),
            None,
            "{name} was swallowed with no reader on screen"
        );
    }
    assert_eq!(before, keys, "no key moved a reader that paints nothing");
}
