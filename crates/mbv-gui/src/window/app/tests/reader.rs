//! Headless tests of the reader's place in the Library panel's slot (design D7
//! of `add-opds-ebook-reader`): the layout the root resolves from its screens,
//! the reset a screen that opens over the row leaves, and the slot's own paint.
//! No test opens a window, sleeps, or reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::ReaderSettings;

use super::super::reader_wiring::{ReaderTabState, ReaderWindow, provide_reader_window};
use super::super::render::{
    ReaderColumn, ReaderSlot, SlotScreen, library_column, reader_columns, slot_screen,
    use_reader_reset,
};
use crate::window::arrangement::GuiArrangement;
use crate::window::components::reader::{
    OpdsReadingPosition, PageBlock, PageDocument, ReaderBook, ReaderKeys, ReaderMount,
};
use crate::window::input::f32_from_f64;
use crate::window::resize::PanelWidths;
use crate::window::test_fixture::{MountedBoxes, PointerKind, pointer, poll_until_idle};

/// A reader open beside the Queue column: what the Read action mounts.
const OPEN: ReaderSlot = ReaderSlot {
    open: true,
    focus_mode: false,
};

/// The same reader in focus mode.
const FOCUSED: ReaderSlot = ReaderSlot {
    open: true,
    focus_mode: true,
};

/// The screens one frame reports, as the root reads them: the Settings screen
/// and the two screens that share the Library panel's slot.
#[derive(Debug, Clone, Copy, Default)]
struct Screens {
    settings: bool,
    playlists: bool,
    snapcast: bool,
}

/// The Library panel's slot and the panel row's two columns, as the root
/// resolves them: the superseding screens close the reader, the slot names the
/// screen that shows, and the reader's focus collapses the Queue column.
fn layout(reader: ReaderSlot, screens: Screens) -> (Option<SlotScreen>, bool, bool) {
    let superseded = screens.settings || screens.playlists || screens.snapcast;
    let reader = reader.yielded(superseded);
    let columns = reader_columns(reader, (true, true));
    (
        slot_screen(screens.playlists, screens.snapcast, reader),
        columns.0,
        columns.1,
    )
}

/// Contract (design D7 of `add-opds-ebook-reader`): the reader takes the
/// Library panel's slot with the Queue column beside it; focus mode collapses
/// the Queue column and keeps the Library column, so the reader fills the
/// window; and a screen that opens over the row supersedes the reader instead
/// of leaving the Queue hidden behind it.
#[rstest::rstest]
#[case::two_columns(OPEN, Screens::default(), (Some(SlotScreen::Reader), true, true))]
#[case::focus_mode(FOCUSED, Screens::default(), (Some(SlotScreen::Reader), false, true))]
#[case::closed(ReaderSlot::default(), Screens::default(), (None, true, true))]
#[case::settings_supersedes(
    FOCUSED,
    Screens {
        settings: true,
        ..Screens::default()
    },
    (None, true, true)
)]
#[case::playlists_supersedes(
    FOCUSED,
    Screens {
        playlists: true,
        ..Screens::default()
    },
    (Some(SlotScreen::Playlists), true, true)
)]
#[case::snapcast_supersedes(
    FOCUSED,
    Screens {
        snapcast: true,
        ..Screens::default()
    },
    (Some(SlotScreen::Snapcast), true, true)
)]
fn the_reader_takes_the_library_slot_beside_the_queue(
    #[case] reader: ReaderSlot,
    #[case] screens: Screens,
    #[case] expected: (Option<SlotScreen>, bool, bool),
) {
    assert_eq!(layout(reader, screens), expected);
}

/// Contract (design D7): the focus fact collapses the Queue column only while
/// the reader holds the slot, so a reader that closes or yields cannot strand
/// the window with the Queue hidden.
#[test]
fn a_reader_that_closes_or_yields_holds_no_focus() {
    let closed_with_a_stale_focus = ReaderSlot {
        open: false,
        focus_mode: true,
    };
    assert!(
        !closed_with_a_stale_focus.focus(),
        "a closed reader collapsed the Queue column"
    );
    assert_eq!(
        FOCUSED.yielded(true),
        ReaderSlot::default(),
        "a superseded reader kept its open or focus state"
    );
}

/// The slot fixture's props: the screen the Library panel's slot holds.
#[derive(Clone, Copy)]
struct SlotProps {
    screen: Option<SlotScreen>,
}

/// The window's panel row over the slot alone: the Library column with `screen`
/// in its slot, and no destination list behind it.
fn slot_app(props: SlotProps) -> Element {
    let widths = PanelWidths {
        queue: 400.0,
        hero: 368.0,
        playlists_tree: 300.0,
        library_column: 800.0,
    };
    rsx! {
        div { class: "flex h-full min-h-0 w-full min-w-0",
            {library_column(
                true,
                props.screen,
                false,
                GuiArrangement::Wide,
                widths,
                false,
                None,
                ReaderColumn::default(),
            )}
        }
    }
}

/// One mounted panel row, resolved and laid out as the renderer's frame does
/// before it paints.
fn built(screen: Option<SlotScreen>) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(slot_app, SlotProps { screen }),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 800, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    doc
}

/// Whether the selector names a node in the painted row.
fn presents(doc: &DioxusDocument, selector: &str) -> bool {
    matches!(doc.inner().query_selector(selector), Ok(Some(_)))
}

/// Contract (design D7 of `add-opds-ebook-reader`): the reader mounts inside
/// the Library panel's slot, so its own box paints in the column's place while
/// the slot holds it and the slot paints nothing while no screen takes it.
#[rstest::rstest]
#[case::the_reader(Some(SlotScreen::Reader), true)]
#[case::no_screen(None, false)]
fn the_reader_slot_paints_inside_the_library_column(
    #[case] screen: Option<SlotScreen>,
    #[case] painted: bool,
) {
    let doc = built(screen);
    assert_eq!(
        presents(&doc, "[data-reader-slot]"),
        painted,
        "the Library slot's reader box"
    );
}

/// What the reset host hands the test: the reader's slot signal and the two
/// screens that supersede it, each as the root holds the fact.
struct Facts {
    reader: Signal<ReaderSlot>,
    settings: Signal<bool>,
    playlists: Signal<bool>,
}

#[derive(Clone)]
struct ResetProps {
    reader: ReaderSlot,
    handle: Rc<RefCell<Option<Facts>>>,
}

/// The reader slot's host: the root's reset effect over two screens the test
/// opens and closes, and the slot the window starts at. The root reads its
/// three screens from the section stores and the host reads two signals, so the
/// effect and the transition it watches are the root's own.
fn reset_host(props: ResetProps) -> Element {
    let ResetProps { reader, handle } = props;
    let reader = use_signal(move || reader);
    let settings = use_signal(|| false);
    let playlists = use_signal(|| false);
    use_reader_reset(reader, move || settings.cloned() || playlists.cloned());
    handle.borrow_mut().replace(Facts {
        reader,
        settings,
        playlists,
    });
    rsx! {
        div { "reader reset host" }
    }
}

/// One mounted reset host, with the signals the test drives.
struct Resets {
    doc: DioxusDocument,
    facts: Facts,
}

impl Resets {
    /// The slot the reader's signal holds now.
    fn slot(&mut self) -> ReaderSlot {
        let reader = self.facts.reader;
        self.doc.vdom.in_runtime(move || reader.cloned())
    }

    /// Open or close the Settings screen, and let the reset effect land.
    fn set_settings(&mut self, open: bool) {
        self.set(self.facts.settings, open);
    }

    /// Open or close the Playlists screen, and let the reset effect land.
    fn set_playlists(&mut self, open: bool) {
        self.set(self.facts.playlists, open);
    }

    /// Write one screen's open fact, and let the reset effect land.
    fn set(&mut self, mut fact: Signal<bool>, open: bool) {
        self.doc.vdom.in_runtime(move || fact.set(open));
        poll_until_idle(&mut self.doc);
    }
}

/// One mounted host over `reader` as the slot's starting value.
fn resets(reader: ReaderSlot) -> Resets {
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            reset_host,
            ResetProps {
                reader,
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 800, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let facts = handle
        .borrow_mut()
        .take()
        .expect("the host handed its signals over");
    Resets { doc, facts }
}

/// Contract (design D7 of `add-opds-ebook-reader`; review of the reader's
/// yielded mask): a screen that opens over the row resets the reader itself, so
/// closing it never brings the reader back in focus and collapses the Queue
/// column again.
#[test]
fn a_settings_screen_resets_the_reader_focus() {
    let mut fixture = resets(FOCUSED);
    assert_eq!(
        fixture.slot(),
        FOCUSED,
        "the fixture starts at the reader's slot"
    );
    fixture.set_settings(true);
    fixture.set_settings(false);
    assert_eq!(
        fixture.slot(),
        ReaderSlot::default(),
        "the reader reappeared in focus mode after the Settings screen closed"
    );
}

/// Contract (design D7): the same reset for the Playlists screen, which takes
/// the Library slot beside the Queue: the reader that showed beside the Queue
/// stays closed once the screen closes.
#[test]
fn a_playlists_screen_resets_the_reader() {
    let mut fixture = resets(OPEN);
    assert_eq!(
        fixture.slot(),
        OPEN,
        "the fixture starts at the reader's slot"
    );
    fixture.set_playlists(true);
    fixture.set_playlists(false);
    assert_eq!(
        fixture.slot(),
        ReaderSlot::default(),
        "the reader reopened beside the Queue after the Playlists screen closed"
    );
}

/// Contract (design D7): with no screen over the row the reader keeps the place
/// the Read action gave it, focus mode included.
#[test]
fn a_reader_with_no_superseding_screen_keeps_its_state() {
    let mut fixture = resets(FOCUSED);
    poll_until_idle(&mut fixture.doc);
    assert_eq!(
        fixture.slot(),
        FOCUSED,
        "a reader with no screen over the row lost its open or focus state"
    );
}

/// The window's reader facts, as the root holds them.
struct WindowFacts {
    /// The reader's place in the Library panel's slot.
    slot: Signal<ReaderSlot>,
    /// The book the reader paints.
    mount: Signal<Option<ReaderMount>>,
}

/// The host's props: the handle it hands the test.
#[derive(Clone)]
struct WindowProps {
    /// The signals the host holds, once it has made them.
    handle: Rc<RefCell<Option<WindowFacts>>>,
}

/// A book the reader paints without reading an archive: a container the format
/// named could not open, which paints its reason.
fn unreadable_book() -> ReaderBook {
    ReaderBook::Pages(Arc::new(PageDocument::blocked(
        "Fixture",
        PageBlock::Unreadable {
            detail: "the fixture opens no pages".to_owned(),
        },
    )))
}

/// The mount over [`unreadable_book`].
fn unreadable_mount() -> ReaderMount {
    ReaderMount::open(
        unreadable_book(),
        1,
        ReaderSettings::default(),
        OpdsReadingPosition::default(),
    )
}

/// The window's reader wiring, with the two controls the reader's toolbar
/// presses over the one handle the root provides.
fn window_host(props: WindowProps) -> Element {
    let WindowProps { handle } = props;
    let slot = use_signal(|| OPEN);
    let mount = use_signal(|| Some(unreadable_mount()));
    let keys = use_signal(|| {
        ReaderKeys::for_book(
            &unreadable_book(),
            &ReaderSettings::default(),
            OpdsReadingPosition::default(),
        )
    });
    let tab_state = use_signal(ReaderTabState::default);
    provide_reader_window(slot, mount, keys, tab_state);
    let window = try_consume_context::<ReaderWindow>().expect("the host provides the window");
    handle.borrow_mut().replace(WindowFacts { slot, mount });
    let mut focal = window.clone();
    let mut closer = window;
    rsx! {
        div {
            button {
                "data-window-focus": "",
                onclick: move |_| focal.set_focus(true),
                "Focus"
            }
            button {
                "data-window-close": "",
                onclick: move |_| closer.close(),
                "Back"
            }
        }
    }
}

/// One mounted window host, with the facts the test reads.
struct Window {
    /// The mounted document.
    doc: DioxusDocument,
    /// The signals the host holds.
    facts: WindowFacts,
}

impl Window {
    /// The slot the reader's signal holds now.
    fn slot(&mut self) -> ReaderSlot {
        let slot = self.facts.slot;
        self.doc.vdom.in_runtime(move || slot.cloned())
    }

    /// The book the reader's mount holds now.
    fn mount(&mut self) -> Option<ReaderMount> {
        let mount = self.facts.mount;
        self.doc.vdom.in_runtime(move || mount.cloned())
    }

    /// One press on the box `marker` names, and the render it answers.
    fn press(&mut self, marker: &str) {
        let id = self.doc.boxed(marker);
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(id)
            .expect("the control is laid out");
        let x = f32_from_f64(rect.x + rect.width / 2.0);
        let y = f32_from_f64(rect.y + rect.height / 2.0);
        self.doc
            .handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
        self.doc
            .handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
        self.doc
            .handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
        poll_until_idle(&mut self.doc);
    }
}

/// One mounted window host, laid out as the renderer lays a frame out.
fn window() -> Window {
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            window_host,
            WindowProps {
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 800, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.lay_out();
    let facts = handle
        .borrow_mut()
        .take()
        .expect("the host handed its signals over");
    Window { doc, facts }
}

/// Contract (design D7 of `add-opds-ebook-reader`): the toolbar's focus control
/// writes the window's reader slot, which is the fact that collapses the Queue
/// column, and its Back control closes the reader and lets the book go.
#[test]
fn the_readers_controls_write_the_windows_reader_slot() {
    let mut window = window();
    assert_eq!(window.slot(), OPEN, "the host starts with the reader open");
    window.press("data-window-focus");
    assert_eq!(
        window.slot(),
        FOCUSED,
        "the focus control did not write the window's reader slot"
    );
    assert!(
        window.mount().is_some(),
        "the focus control closed the reader"
    );
    window.press("data-window-close");
    assert_eq!(
        window.slot(),
        ReaderSlot::default(),
        "the Back control left the reader in the slot"
    );
    assert!(
        window.mount().is_none(),
        "the Back control kept the book open"
    );
}
