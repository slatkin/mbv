//! Headless tests of the miniview's rail beside the Library column
//! (`add-miniview-navigation-rail` design D3): the gate that mounts it, and the
//! row it paints in beside the column. The other two mounts are PANEL BASE's
//! tests (`components/panel/tests.rs`). No test opens a window, sleeps, or
//! reaches the core.

use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::GuiPanelWidths;

use super::super::SnapcastToggleFacts;
use super::super::render::{LibraryRail, library_column};
use super::super::views::{MiniView, RailFacts, library_rail_shows};
use crate::core_thread::CoreInput;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::library_top_bar::LibraryTopBarProps;
use crate::window::layout::use_layout_reporter;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::pin::state::{PinState, PinnedView};
use crate::window::playhead::{Playhead, Times};
use crate::window::resize::{PanelWidths, PanelWidthsStore};
use crate::window::sections::Sections;
use crate::window::test_fixture::poll_until_idle;

/// The panel row's height, which the rail counts its slots from until the
/// column's row reports its own.
const ROW_HEIGHT: f32 = 800.0;

/// The pinned window's Full view: both columns under the header, so no rail
/// mounts beside either.
const FULL_VIEW: PinState = PinState::Pinned {
    view: PinnedView::Full,
    pick: MiniView::Queue,
};

/// Contract (`add-miniview-navigation-rail` spec *The miniview shows a
/// navigation rail*; design D3): the rail mounts beside the Library column in
/// the miniview alone — the Narrow and Wide arrangements paint neither column's
/// rail, the Full view paints none, and the collapsed rail paints none.
#[rstest::rstest]
#[case::the_mini_library_view(GuiArrangement::Mini, PinState::Unpinned, true, false, true)]
#[case::the_narrow_arrangement(GuiArrangement::Narrow, PinState::Unpinned, true, false, false)]
#[case::the_full_view(GuiArrangement::Mini, FULL_VIEW, true, false, false)]
#[case::the_collapsed_rail(GuiArrangement::Mini, PinState::Unpinned, true, true, false)]
#[case::the_queue_view(GuiArrangement::Mini, PinState::Unpinned, false, false, false)]
fn the_rail_mounts_beside_the_library_column_in_the_miniview_alone(
    #[case] arrangement: GuiArrangement,
    #[case] pin: PinState,
    #[case] library_visible: bool,
    #[case] collapsed: bool,
    #[case] expected: bool,
) {
    assert_eq!(
        library_rail_shows(arrangement, pin, library_visible, collapsed),
        expected
    );
}

/// The times the fixture drives: a frozen monotonic clock.
struct FrozenTimes;

impl Times for FrozenTimes {
    fn now_ms(&self) -> f64 {
        0.0
    }

    fn wall_now_ms(&self) -> i64 {
        0
    }
}

/// The widths a Mini window resolves: the Queue column the arrangement measures
/// against, and the Library column the miniview gives it.
fn widths() -> PanelWidths {
    PanelWidths {
        queue: 400.0,
        hero: 368.0,
        playlists_tree: 300.0,
        library_column: 400.0,
    }
}

/// The toolbar's props as the root hands them to the miniview's rail: the Mini
/// arrangement on the Library panel, and no report the fixture reads.
fn bar_props() -> LibraryTopBarProps {
    LibraryTopBarProps {
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        screen: None,
        snapcast: SnapcastToggleFacts {
            enabled: false,
            configured: false,
            play_here: false,
        },
        on_destination_opened: None,
        mini: true,
        queue_active: false,
    }
}

/// The fixture root's props: whether the root mounts the rail beside the column,
/// as its own gate decides, and whether the column paints the pinned Queue
/// view's Library pick.
#[derive(Clone, Copy)]
struct ColumnProps {
    mount: bool,
    mini_browse: bool,
}

/// The root of the column fixture: the Library column over the contexts `App`
/// provides it, with the rail's mount or without it.
fn column_app(props: ColumnProps) -> Element {
    let (sender, _core) = mpsc::channel::<CoreInput>();
    let link = CoreLink::new(sender);
    provide_context(CoreLink::clone(&link));
    provide_context(use_layout_reporter());
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    provide_context(ListStates::new());
    provide_context(MenuAnchor::new());
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let times: Arc<dyn Times> = Arc::new(FrozenTimes);
    let playhead_clock = Arc::clone(&clock);
    let playhead = use_hook(move || Playhead::new(playhead_clock, times));
    provide_context(playhead.clone());
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    provide_context(Arc::clone(&clock));
    provide_context(use_hook(|| {
        PanelWidthsStore::new(GuiPanelWidths::default(), Arc::new(|_| {}))
    }));
    provide_context(use_hook(|| {
        LibraryState::new(
            sections.clone(),
            CoreLink::clone(&link),
            playhead.position,
            Arc::clone(&clock),
        )
    }));
    let height = use_signal(|| None);
    let mount = props.mount.then(|| LibraryRail {
        facts: RailFacts {
            tabs: Vec::new(),
            current_tab: None,
            pins: Vec::new(),
        },
        bar: bar_props(),
        height,
        fallback_height: ROW_HEIGHT,
    });
    rsx! {
        div { class: "flex h-full min-h-0 w-full min-w-0",
            {library_column(
                true,
                None,
                true,
                GuiArrangement::Mini,
                widths(),
                props.mini_browse,
                mount,
            )}
        }
    }
}

/// One mounted Library column in the miniview, with the rail's mount or
/// without it, over the panel row's height.
fn built_column(mount: bool, mini_browse: bool) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(column_app, ColumnProps { mount, mini_browse }),
        DocumentConfig {
            viewport: Some(Viewport::new(1280, 800, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    doc
}

/// Whether the selector names a node in the painted column.
fn presents(doc: &DioxusDocument, selector: &str) -> bool {
    matches!(doc.inner().query_selector(selector), Ok(Some(_)))
}

/// Contract (`add-miniview-navigation-rail` spec *The miniview shows a
/// navigation rail*, its Mini browse scenario; design D3): the rail paints at
/// the left of the Library column, as the first cell of the row the column
/// fills. The Mini Library view paints the same row, because the gate holds for
/// both and hands it the same mount.
#[test]
fn the_rail_paints_beside_the_library_column() {
    let doc = built_column(true, true);

    assert!(
        presents(&doc, "[data-navigation-rail] + div [data-library-panel]"),
        "the Library column painted no rail at its left edge"
    );
}
