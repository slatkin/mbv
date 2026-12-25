//! The root frame (`window/app.rs`): the element the window mounts and the
//! boxes it arranges. The stylesheet and the root id are that element's own
//! chrome; the rest resolves what the row below it mounts — which of the two
//! panel columns paint, where the global header sits, which box carries the
//! playback panel, and where each rail stands.
//!
//! Every decision here is pure, over the sections, the pin state, and the
//! measured container the root already holds, so the root keeps its hooks, the
//! drain, and the tree, and this module only decides what the tree mounts. The
//! root re-exports the items other modules name, so `window/app.rs` stays their
//! path.

use std::sync::LazyLock;

use dioxus_native::prelude::*;

use super::render::{LibraryNav, LibraryRail, top_bar_props};
use super::views::{
    HeaderFacts, MiniView, RailFacts, RightNavFacts, library_column_shows, library_rail_shows,
    queue_column_shows, right_nav_mode,
};
use crate::bridge::layout::LayoutSize;
use crate::window::arrangement::GuiArrangement;
use crate::window::cells::cell_unit_rule;
use crate::window::chrome::chrome_rule;
use crate::window::components::library_top_bar::{HeaderPress, HeaderScreen, LibraryTopBarProps};
use crate::window::pin::state::{PinState, PinnedView, pinned_columns};

/// The generated stylesheet (D11): `make gui-css` builds it from
/// `assets/app.css` over the Rust sources, and the output is committed.
const APP_GENERATED_CSS: &str = include_str!("../../../assets/app.generated.css");

/// The root's one style element: the cell-unit and chrome-height rules first,
/// then the stylesheet (D6). The crate is its reader: a geometry test lays its
/// boxes out with the CSS the window ships, so the fixture cannot drift from
/// `assets/app.css`.
pub(crate) static ROOT_STYLE: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{}\n{}\n{}",
        cell_unit_rule(),
        chrome_rule(),
        APP_GENERATED_CSS
    )
});

/// The root's `style` element (D6). The CSS reaches the document as the
/// element's own text child, never through `dangerous_inner_html`: the
/// `DocumentConfig` the launch copy builds leaves Blitz's HTML parser
/// provider at its default, and that default is a no-op (`blitz-dom`
/// 0.3.0-beta.4 `html.rs`, `DummyHtmlParserProvider`), so an inner-HTML
/// parse writes no text — `process_style_element` then reads an empty
/// string and the window carries no stylesheet at all. A text child needs
/// no parser, and the element's own flush reads it.
pub(super) fn root_style_element() -> Element {
    let stylesheet = ROOT_STYLE.as_str();
    rsx! {
        style { "{stylesheet}" }
    }
}

/// The id the window's root element carries (`main`, D8).
///
/// The shell delivers a keydown to the document's focused node, and this
/// window's one `keydown` handler lives on the root: a key with nothing
/// focused falls back to the document's `<html>` element, which carries no
/// Dioxus id, so the event reaches no handler. Blitz clears the DOM focus on
/// a click that matches no text input, checkbox, radio, summary, label or
/// link (blitz-dom's `handle_click`: `if !matched { clear_focus() }`) — every
/// queue row is such a click — and it drops the focus with a removed node
/// (a closed search field). The launch copy finds the root by this id and
/// gives the keyboard back (`window::launch::restore_root_focus`).
pub(crate) const ROOT_ELEMENT_ID: &str = "mbv-root";

/// The Queue column's class for its one root slot. Two columns pin its width;
/// a queue-only panel fills the window. An unpinned queue-only panel never
/// paints the collapsed rail (the `Panel` gates the collapse toggle on the
/// Library panel beside it); a pinned one is rail-wide, so the class still
/// fills the window and no class end-aligns a rail.
///
/// `min-w-0` works around a Blitz 0.3.0-beta.4 defect. A flex item's automatic
/// minimum width makes taffy measure the column at min-content, and that
/// measure re-breaks each text node's one shared Parley layout at its
/// min-content width. A later resolve can take the final layout from the taffy
/// cache without a new line break, so the now-playing title painted one word
/// per line inside a one-line box. An explicit `min-w-0` skips that measure.
#[must_use]
pub(crate) fn queue_column_class(two_columns: bool) -> &'static str {
    if two_columns {
        "flex h-full min-h-0 min-w-0 flex-col flex-none"
    } else {
        "flex h-full min-h-0 min-w-0 flex-col flex-1"
    }
}

/// The inner-edge handle's view (design D8 of `gui-pin-window`): the pinned
/// window shows the Queue or the Full view, never on the collapsed rail, whose
/// own edge has nothing to drag.
#[must_use]
pub(super) fn pin_edge_view(pin: PinState, collapsed: bool) -> Option<PinnedView> {
    match pin {
        PinState::Pinned { view, .. } if !collapsed => Some(view),
        PinState::Pinned { .. } | PinState::Unpinned => None,
    }
}

/// The panel row's two columns (design D8), before the reader's focus mode:
/// both in every arrangement but Mini, which shows the Mini view's pick. While
/// pinned, the pinned view picks the columns in place of that pick (design D6):
/// the rail paints the Queue column alone whatever the pick, and the Library
/// column still needs its content.
#[must_use]
pub(super) fn panel_columns(
    pin: PinState,
    panel_shows: bool,
    collapsed: bool,
    arrangement: GuiArrangement,
    mini: MiniView,
) -> (bool, bool) {
    match pin {
        PinState::Pinned { view, pick } => {
            let columns = pinned_columns(view, pick, collapsed, panel_shows);
            (columns.queue, columns.library)
        }
        PinState::Unpinned => (
            queue_column_shows(panel_shows, arrangement, mini),
            library_column_shows(panel_shows, arrangement, mini),
        ),
    }
}

/// The box the Library column's playback panel measures (`queue-playback-panel`
/// *The Library playback panel renders exactly when the queue column is
/// hidden*): the Queue column paints the panel whenever it shows, and a section
/// press that takes the Queue column away hands the panel to the Library column
/// instead of dropping it.
///
/// The Library column's panel paints above the header and the rail, where the
/// Queue column paints it, so it measures the same height the Queue column's
/// panel container has: the whole root column (user report 2026-12-23: the panel
/// moved when the library showed). Focus mode paints none: the reader takes the
/// whole window there (design D7 of `add-opds-ebook-reader`).
#[must_use]
pub(super) fn playback_panel_container(
    queue_visible: bool,
    settings_open: bool,
    reader_focus: bool,
    root_height: Signal<Option<f32>>,
    container: LayoutSize,
) -> Option<LayoutSize> {
    // The read stays inside the closure, as the root made it: the signal
    // subscribes the root only on the frames that paint the panel.
    (!queue_visible && !settings_open && !reader_focus).then(|| LayoutSize {
        height: root_height.cloned().unwrap_or(container.height),
        ..container
    })
}

/// Where the root paints the global header: keep the Queue artwork flush with
/// the top window border. Two columns put the tab bar only above the Library &
/// Hero column, the Queue alone puts the reduced Mini tab bar inside the Queue
/// panel above the queue toolbar, and Settings or the Mini Library view spans it
/// across the top of the window.
#[derive(Debug, Clone, Copy)]
pub(super) struct TopBarPlacement {
    /// The header stands above the Library column alone.
    pub(super) in_library: bool,
    /// The reduced tab bar stands inside the Queue column.
    pub(super) in_queue: bool,
    /// The arrangement is Mini, whose bar is reduced.
    pub(super) mini: bool,
}

/// The header's two placements in the frame's current columns, and the
/// arrangement's own bar.
#[must_use]
pub(super) fn top_bar_placement(
    settings_open: bool,
    two_columns: bool,
    queue_visible: bool,
    arrangement: GuiArrangement,
) -> TopBarPlacement {
    TopBarPlacement {
        in_library: !settings_open && two_columns,
        in_queue: !settings_open && !two_columns && queue_visible,
        mini: arrangement == GuiArrangement::Mini,
    }
}

/// The Queue column's reduced Mini tab bar (design D7, D8) while the header
/// stands inside the column and a pinned collapsed window is not hiding it, and
/// nothing otherwise.
#[must_use]
pub(super) fn queue_mini_bar_props(
    placement: TopBarPlacement,
    header_hidden: bool,
    header: &HeaderFacts,
    screen: Option<HeaderScreen>,
    queue_active: bool,
    on_destination_opened: Callback<HeaderPress>,
) -> Option<LibraryTopBarProps> {
    (placement.in_queue && !header_hidden).then(|| {
        top_bar_props(
            header.clone(),
            screen,
            true,
            queue_active,
            on_destination_opened,
        )
    })
}

/// The left rail beside the Library column (design D3 of
/// `add-miniview-navigation-rail`): the mount while [`library_rail_shows`]
/// answers yes, carrying the section facts and the height the column's row
/// measured.
#[must_use]
pub(super) fn library_rail_mount(
    arrangement: GuiArrangement,
    pin: PinState,
    library_visible: bool,
    queue_visible: bool,
    collapsed: bool,
    facts: &RailFacts,
    height: Signal<Option<f32>>,
    fallback_height: f32,
) -> Option<LibraryRail> {
    library_rail_shows(arrangement, pin, library_visible, queue_visible, collapsed).then(|| {
        LibraryRail {
            facts: facts.clone(),
            height,
            fallback_height,
        }
    })
}

/// The right edge's navigation (design D1, D2, D4, D7 of
/// `gui-library-navigation-sidebar`): the mode the facts resolve, carrying the
/// section facts its sidebar or rail reads, and nothing while that mode paints
/// none. A screen of the window is the route while it shows, so no destination
/// marks itself current beside it, as the top bar marks the same press.
#[must_use]
pub(super) fn right_nav_mount(
    facts: RightNavFacts,
    rail: RailFacts,
    screen: Option<HeaderScreen>,
    fallback_height: f32,
) -> Option<LibraryNav> {
    let mode = right_nav_mode(facts);
    mode.mounted().then(|| LibraryNav {
        mode,
        facts: RailFacts {
            current_tab: if screen.is_some() {
                None
            } else {
                rail.current_tab
            },
            ..rail
        },
        fallback_height,
    })
}
