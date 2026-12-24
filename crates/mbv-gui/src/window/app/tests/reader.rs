//! Headless tests of the reader's place in the Library panel's slot (design D7
//! of `add-opds-ebook-reader`): the layout the root resolves from its screens,
//! and the slot's own paint. No test opens a window, sleeps, or reaches the
//! core.

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::super::render::{ReaderSlot, SlotScreen, library_column, reader_columns, slot_screen};
use crate::window::arrangement::GuiArrangement;
use crate::window::resize::PanelWidths;
use crate::window::test_fixture::poll_until_idle;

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
