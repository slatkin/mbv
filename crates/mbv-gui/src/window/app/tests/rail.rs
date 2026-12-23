//! Headless tests of the miniview's rail (`add-miniview-navigation-rail` design
//! D3): the two gates that mount it beside a column, the row it paints in
//! beside each, and the three states the requirement says paint none. No test
//! opens a window, sleeps, or reaches the core.

use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::{AttachedTargetKind, NowPlayingMediaKind};
use mbv_config::GuiPanelWidths;

use super::super::SnapcastToggleFacts;
use super::super::render::{
    LibraryRail, PlaybackPanel, QueueFacts, library_column, library_playback_panel, queue_column,
};
use super::super::views::{MiniView, RailFacts, library_rail_shows, queue_rail_shows};
use crate::art::GuiArtRef;
use crate::bridge::frame::playback::{
    GuiPlayerControls, GuiQueuePlayback, GuiTransportAvailability,
};
use crate::bridge::layout::LayoutSize;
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

/// The Queue column's container as the root measures it: the expanded
/// artboard's size, so the panel paints the queue box the rail mounts beside.
const QUEUE_COLUMN_CONTAINER: LayoutSize = LayoutSize {
    width: 400.0,
    height: 800.0,
};

/// The pinned window's Full view: both columns under the header, so no rail
/// mounts beside either.
const FULL_VIEW: PinState = PinState::Pinned {
    view: PinnedView::Full,
    pick: MiniView::Queue,
};

/// Contract (`add-miniview-navigation-rail` spec *The miniview shows a
/// navigation rail*; design D3): the rail mounts beside the Library column in
/// the miniview alone — the Narrow and Wide arrangements paint neither column's
/// rail, the Full view paints none, and it hides only beside a painted collapsed
/// rail. The collapse toggle alone hides nothing: the Mini Library view has no
/// tab strip, so a hidden rail there would leave the Queue unreachable
/// (commits 64d44b2aa, db546d356).
#[rstest::rstest]
#[case::the_mini_library_view(GuiArrangement::Mini, PinState::Unpinned, true, false, false, true)]
#[case::the_narrow_arrangement(
    GuiArrangement::Narrow,
    PinState::Unpinned,
    true,
    true,
    false,
    false
)]
#[case::the_full_view(GuiArrangement::Mini, FULL_VIEW, true, true, false, false)]
#[case::the_collapsed_rail(GuiArrangement::Mini, PinState::Unpinned, true, true, true, false)]
#[case::the_collapsed_toggle_beside_no_queue_column(
    GuiArrangement::Mini,
    PinState::Unpinned,
    true,
    false,
    true,
    true
)]
#[case::the_queue_view(GuiArrangement::Mini, PinState::Unpinned, false, true, false, false)]
fn the_rail_mounts_beside_the_library_column_in_the_miniview_alone(
    #[case] arrangement: GuiArrangement,
    #[case] pin: PinState,
    #[case] library_visible: bool,
    #[case] queue_visible: bool,
    #[case] collapsed: bool,
    #[case] expected: bool,
) {
    assert_eq!(
        library_rail_shows(arrangement, pin, library_visible, queue_visible, collapsed),
        expected
    );
}

/// Contract (`add-miniview-navigation-rail` spec *The miniview shows a
/// navigation rail*; design D3): the rail mounts beside the Queue column in the
/// Mini arrangement or in the pinned Queue view, whichever arrangement that view
/// resolves, and never on the Full view — which still paints the toolbar inside
/// that column while no Library content stands beside it. The unpinned Narrow
/// and Wide window shows the Queue column alone only while it holds no Library
/// content, and that bare column paints no rail either (commit 92f6208ed).
#[rstest::rstest]
#[case::the_mini_arrangement(GuiArrangement::Mini, PinState::Unpinned, true)]
#[case::the_narrow_arrangement(GuiArrangement::Narrow, PinState::Unpinned, false)]
#[case::the_wide_arrangement(GuiArrangement::Wide, PinState::Unpinned, false)]
#[case::the_pinned_queue_view(GuiArrangement::Mini, PinState::queue_view(MiniView::Queue), true)]
#[case::the_pinned_queue_view_in_the_narrow_arrangement(
    GuiArrangement::Narrow,
    PinState::queue_view(MiniView::Queue),
    true
)]
#[case::the_pinned_full_view(GuiArrangement::Mini, FULL_VIEW, false)]
#[case::the_pinned_full_view_in_the_wide_arrangement(GuiArrangement::Wide, FULL_VIEW, false)]
fn the_queue_rail_mounts_in_the_miniview_or_the_pinned_queue_view(
    #[case] arrangement: GuiArrangement,
    #[case] pin: PinState,
    #[case] expected: bool,
) {
    assert_eq!(queue_rail_shows(arrangement, pin), expected);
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

/// The playback section the fixture's player holds: nothing loaded, or an item
/// the strip paints.
fn playback_frame(playing: bool) -> GuiQueuePlayback {
    GuiQueuePlayback {
        host: String::new(),
        host_is_remote: false,
        attached_target: AttachedTargetKind::default(),
        shown: playing,
        show_controls: playing,
        now_playing_title: playing.then(|| "Track title".to_owned()),
        now_playing_media: NowPlayingMediaKind::default(),
        parent_line: None,
        episode_badge: None,
        availability: GuiTransportAvailability {
            stop: playing,
            next: playing,
            previous: false,
        },
        status_indicators: None,
        artwork: playing.then(|| GuiArtRef::Image {
            src: "mbv-art://localhost/card/1".to_owned(),
        }),
        track_chips: None,
        target_choices: Vec::new(),
        controls: GuiPlayerControls::default(),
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

/// The contexts `App` provides its columns before it paints them: the core
/// link, the layout reporter, the sections, the list map, the menu anchor, the
/// clock, the playhead, the art events, the timers, the widths, and the Library
/// store. It hands back the sections, which the Library store shares.
fn window_contexts() -> Sections {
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
    sections
}

/// The fixture root's props: whether the root mounts the rail beside the column,
/// as its own gate decides, whether the column paints the pinned Queue view's
/// Library pick, which column paints the playback panel, and whether the player
/// holds an item.
#[derive(Clone, Copy)]
struct ColumnProps {
    mount: bool,
    mini_browse: bool,
    playback_panel: PlaybackPanel,
    playing: bool,
}

/// The root of the Library column fixture: the playback panel the root paints
/// above the Library column's row, then the column over the contexts `App`
/// provides it, with the rail's mount or without it.
fn column_app(props: ColumnProps) -> Element {
    let sections = window_contexts();
    let mut seeding = sections.clone();
    use_hook(move || {
        seeding.playback.set(playback_frame(props.playing));
    });
    let height = use_signal(|| None);
    let mount = props.mount.then(|| LibraryRail {
        facts: RailFacts {
            tabs: Vec::new(),
            current_tab: None,
            pins: Vec::new(),
            screen: None,
            queue_active: false,
            on_destination_opened: None,
        },
        height,
        fallback_height: ROW_HEIGHT,
    });
    rsx! {
        div { class: "flex h-full min-h-0 w-full min-w-0 flex-col",
            {library_playback_panel(props.playback_panel, false)}
            div { class: "flex min-h-0 w-full min-w-0 flex-1",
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
}

/// One mounted Library column in the miniview, with the rail's mount or
/// without it, over the panel row's height.
fn built_column(props: ColumnProps) -> DioxusDocument {
    built(VirtualDom::new_with_props(column_app, props))
}

/// The fixture root's props: the pin state the root's rail gate reads.
#[derive(Clone, Copy)]
struct QueueProps {
    pin: PinState,
}

/// The root of the Queue column fixture: the pinned window's Queue column, over
/// the same contexts, with the facts the pinned Full view hands it while no
/// Library content stands beside it — the toolbar inside the column, and the
/// root's rail gate as the Mini arrangement resolves it (a pin's gate does not
/// read the arrangement).
fn queue_app(props: QueueProps) -> Element {
    window_contexts();
    let container = use_signal(|| QUEUE_COLUMN_CONTAINER);
    let facts = QueueFacts {
        library_visible: false,
        pinned: true,
        mini_bar: Some(bar_props()),
        rail: queue_rail_shows(GuiArrangement::Mini, props.pin),
    };
    rsx! {
        div { class: "flex h-full min-h-0 w-full min-w-0",
            {queue_column(
                true,
                false,
                super::super::queue_column_class(false),
                400.0,
                container,
                facts,
            )}
        }
    }
}

/// One mounted Queue column of the pinned window under `pin`, over the panel's
/// container height.
fn built_queue(pin: PinState) -> DioxusDocument {
    built(VirtualDom::new_with_props(queue_app, QueueProps { pin }))
}

/// One fixture root's document, resolved and laid out as the renderer's frame
/// does before it paints.
fn built(vdom: VirtualDom) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        vdom,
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
    let doc = built_column(ColumnProps {
        mount: true,
        mini_browse: true,
        playback_panel: PlaybackPanel::LibraryColumn(TALL),
        playing: false,
    });

    assert!(
        presents(&doc, "[data-navigation-rail] + div [data-library-panel]"),
        "the Library column painted no rail at its left edge"
    );
}

/// Contract (`queue-playback-panel` *The Library playback panel renders exactly
/// when the queue column is hidden*; user reports 2026-12-22 and 2026-12-23: a
/// section press in the miniview took the now-playing panel away, then left only
/// the compact strip, then painted it beside the rail, not where the Queue column
/// has it): the root paints the panel the Queue column would paint in its
/// container — the full panel with its stage, or the strip
/// while the container is too short — while it is the window's only column, and
/// paints neither while nothing is loaded or while the Queue column paints it.
/// The pair is (strip painted, stage painted).
#[rstest::rstest]
#[case::the_only_column(PlaybackPanel::LibraryColumn(TALL), true, (false, true))]
#[case::a_short_container(PlaybackPanel::LibraryColumn(SHORT), true, (true, false))]
#[case::nothing_loaded(PlaybackPanel::LibraryColumn(TALL), false, (false, false))]
#[case::the_queue_column_paints_it(PlaybackPanel::QueueColumn, true, (false, false))]
fn the_library_column_paints_the_playback_panel_while_the_queue_column_is_hidden(
    #[case] playback_panel: PlaybackPanel,
    #[case] playing: bool,
    #[case] expected: (bool, bool),
) {
    let doc = built_column(ColumnProps {
        mount: true,
        mini_browse: true,
        playback_panel,
        playing,
    });

    assert_eq!(
        (
            presents(&doc, "[data-panel=\"strip\"]"),
            presents(&doc, "[data-target=\"visualSlot\"].stage"),
        ),
        expected,
        "the Library column's playback panel"
    );
}

/// A panel container tall enough for the expanded artboard.
const TALL: LayoutSize = LayoutSize {
    width: 400.0,
    height: 800.0,
};

/// A panel container too short for the expanded artboard.
const SHORT: LayoutSize = LayoutSize {
    width: 400.0,
    height: 400.0,
};

/// Contract (the same requirement, its Full view scenario; design D3): the
/// pinned Full view with no Library content keeps the toolbar inside the Queue
/// column and paints no navigation rail beside the queue box (commits
/// 64d44b2aa, db546d356).
#[test]
fn the_pinned_full_view_paints_its_toolbar_and_no_rail() {
    let doc = built_queue(FULL_VIEW);

    assert!(
        presents(&doc, "[data-library-region=\"topBar\"]"),
        "the pinned Full view painted no toolbar inside the Queue column"
    );
    assert!(
        !presents(&doc, "[data-navigation-rail]"),
        "the pinned Full view painted a navigation rail"
    );
}
