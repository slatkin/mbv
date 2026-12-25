//! Headless tests of the window's rails (`add-miniview-navigation-rail` design
//! D3; `gui-library-navigation-sidebar` design D1, D6, D8): the gates that mount
//! the left rail beside a column, the right edge's sidebar or rail, and the
//! reader's press. No test opens a window, sleeps, or reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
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
    LibraryNav, LibraryRail, QueueFacts, SlotScreen, library_column, library_playback_panel,
    queue_column,
};
use super::super::views::{
    MiniView, RailFacts, RightNavFacts, RightNavMode, WideHero, destination_opened,
    library_rail_shows, nav_column_width, queue_rail_shows, right_nav_mode,
};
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
use crate::window::components::library_top_bar::{HOME_POSITION, HeaderPress, LibraryTopBarProps};
use crate::window::components::reader::{ReaderKeys, ReaderRequest};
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

/// A Wide Library window whose right-edge facts a case overrides: no Settings
/// screen, the unpinned window, the active destination's list in the Library
/// column's slot, and no Hero.
const WIDE: RightNavFacts = RightNavFacts {
    settings_open: false,
    settings_arrangement: GuiArrangement::Wide,
    arrangement: GuiArrangement::Wide,
    pin: PinState::Unpinned,
    slot: None,
    reader_focus: false,
    hero: WideHero::Absent,
};

/// Contract (`gui-library-navigation-sidebar` spec *The Library column stands a
/// navigation at its right edge*; design D1, D7): every branch of the right
/// edge's matrix — the Wide sidebar while no Hero takes the edge, the rail
/// wherever the right edge stands beside content or beside a Hero, the Settings
/// screen's own rail, and the states that stand none.
#[rstest::rstest]
#[case::the_wide_library(RightNavFacts { ..WIDE }, RightNavMode::Sidebar)]
#[case::the_wide_hero_pane(
    RightNavFacts { hero: WideHero::Expanded, ..WIDE },
    RightNavMode::Rail { hero_collapsed: false }
)]
#[case::the_collapsed_wide_hero(
    RightNavFacts { hero: WideHero::Collapsed, ..WIDE },
    RightNavMode::Rail { hero_collapsed: true }
)]
#[case::the_narrow_library(
    RightNavFacts { arrangement: GuiArrangement::Narrow, ..WIDE },
    RightNavMode::Rail { hero_collapsed: false }
)]
#[case::the_wide_catalog(
    RightNavFacts { slot: Some(SlotScreen::Snapcast), ..WIDE },
    RightNavMode::Sidebar
)]
#[case::the_narrow_catalog(
    RightNavFacts {
        arrangement: GuiArrangement::Narrow,
        slot: Some(SlotScreen::Snapcast),
        ..WIDE
    },
    RightNavMode::Rail { hero_collapsed: false }
)]
#[case::the_playlists_screen(
    RightNavFacts { slot: Some(SlotScreen::Playlists), ..WIDE },
    RightNavMode::Rail { hero_collapsed: false }
)]
#[case::the_reader(
    RightNavFacts { slot: Some(SlotScreen::Reader), ..WIDE },
    RightNavMode::Rail { hero_collapsed: false }
)]
#[case::the_reader_focus_mode(
    RightNavFacts { slot: Some(SlotScreen::Reader), reader_focus: true, ..WIDE },
    RightNavMode::None
)]
#[case::the_mini_arrangement(
    RightNavFacts { arrangement: GuiArrangement::Mini, ..WIDE },
    RightNavMode::None
)]
#[case::the_pinned_queue_view(
    RightNavFacts { pin: PinState::queue_view(MiniView::Library), ..WIDE },
    RightNavMode::None
)]
#[case::the_pinned_full_view(
    RightNavFacts {
        pin: PinState::Pinned {
            view: PinnedView::Full,
            pick: MiniView::Queue,
        },
        ..WIDE
    },
    RightNavMode::Sidebar
)]
#[case::the_settings_screen(
    RightNavFacts { settings_open: true, ..WIDE },
    RightNavMode::Rail { hero_collapsed: false }
)]
#[case::the_narrow_settings_screen(
    RightNavFacts {
        settings_open: true,
        settings_arrangement: GuiArrangement::Narrow,
        ..WIDE
    },
    RightNavMode::Rail { hero_collapsed: false }
)]
#[case::the_mini_settings_screen(
    RightNavFacts {
        settings_open: true,
        settings_arrangement: GuiArrangement::Mini,
        ..WIDE
    },
    RightNavMode::None
)]
fn right_nav_mode_answers_every_right_edge_branch(
    #[case] facts: RightNavFacts,
    #[case] expected: RightNavMode,
) {
    assert_eq!(right_nav_mode(facts), expected);
}

/// Contract (`gui-library-navigation-sidebar` design D6): the screens that paint
/// content beside the right-edge navigation take the Library column's width less
/// its room — the sidebar's 240 px, the rail's 52 px, and nothing while no
/// navigation stands.
#[rstest::rstest]
#[case::no_navigation(RightNavMode::None, 900.0)]
#[case::the_sidebar(RightNavMode::Sidebar, 660.0)]
#[case::the_rail(RightNavMode::Rail { hero_collapsed: false }, 848.0)]
fn the_slot_screens_take_the_room_the_navigation_leaves(
    #[case] mode: RightNavMode,
    #[case] expected: f32,
) {
    assert_eq!(nav_column_width(900.0, mode), expected);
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

/// The section facts the column's rails read: no presented destination, because
/// a fixture paints a mount and not the sections behind one.
fn rail_facts() -> RailFacts {
    RailFacts {
        tabs: Vec::new(),
        current_tab: None,
        pins: Vec::new(),
        screen: None,
        queue_active: false,
        on_destination_opened: None,
    }
}

/// The fixture root's props: the arrangement the column paints, whether the root
/// mounts the left rail beside it, the right edge's mode, whether the column
/// paints the pinned Queue view's Library pick, which column paints the playback
/// panel, and whether the player holds an item.
#[derive(Clone, Copy)]
struct ColumnProps {
    arrangement: GuiArrangement,
    mount: bool,
    nav: Option<RightNavMode>,
    mini_browse: bool,
    playback_panel: Option<LayoutSize>,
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
        facts: rail_facts(),
        height,
        fallback_height: ROW_HEIGHT,
    });
    let nav = props.nav.map(|mode| LibraryNav {
        mode,
        facts: rail_facts(),
        fallback_height: ROW_HEIGHT,
    });
    rsx! {
        div { class: "flex h-full min-h-0 w-full min-w-0 flex-col",
            {library_playback_panel(props.playback_panel)}
            div { class: "flex min-h-0 w-full min-w-0 flex-1",
                {library_column(
                    true,
                    None,
                    true,
                    props.arrangement,
                    widths(),
                    props.mini_browse,
                    mount,
                    nav,
                    None,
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
        arrangement: GuiArrangement::Mini,
        mount: true,
        nav: None,
        mini_browse: true,
        playback_panel: Some(TALL),
        playing: false,
    });

    assert!(
        presents(&doc, "[data-navigation-rail] + div [data-library-panel]"),
        "the Library column painted no rail at its left edge"
    );
}

/// Contract (`gui-library-navigation-sidebar` spec *The Library column stands a
/// navigation at its right edge*; design D1, D2, D4): the column's right edge
/// paints the sidebar while the mode names it, the navigation rail at the right
/// edge — its floor carrying the collapsed Wide Hero's expand control — and
/// nothing while the mode names no navigation. The pair is (sidebar painted,
/// right rail painted, Hero floor band painted).
#[rstest::rstest]
#[case::the_sidebar(Some(RightNavMode::Sidebar), (true, false, false))]
#[case::the_right_rail(
    Some(RightNavMode::Rail { hero_collapsed: false }),
    (false, true, false)
)]
#[case::the_collapsed_hero_rail(
    Some(RightNavMode::Rail { hero_collapsed: true }),
    (false, true, true)
)]
#[case::no_navigation(None, (false, false, false))]
fn the_library_column_stands_its_navigation_at_the_right_edge(
    #[case] nav: Option<RightNavMode>,
    #[case] expected: (bool, bool, bool),
) {
    let doc = built_column(ColumnProps {
        arrangement: GuiArrangement::Wide,
        mount: false,
        nav,
        mini_browse: false,
        playback_panel: None,
        playing: false,
    });

    assert_eq!(
        (
            presents(&doc, "[data-library-nav] [data-library-sidebar]"),
            presents(
                &doc,
                "[data-library-nav] [data-navigation-rail][data-navigation-rail-edge=\"right\"]"
            ),
            presents(&doc, "[data-library-nav] [data-hero-footer]"),
        ),
        expected,
        "the Library column's right-edge navigation"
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
#[case::the_only_column(Some(TALL), true, (false, true))]
#[case::a_short_container(Some(SHORT), true, (true, false))]
#[case::nothing_loaded(Some(TALL), false, (false, false))]
#[case::the_queue_column_paints_it(None, true, (false, false))]
fn the_library_column_paints_the_playback_panel_while_the_queue_column_is_hidden(
    #[case] playback_panel: Option<LayoutSize>,
    #[case] playing: bool,
    #[case] expected: (bool, bool),
) {
    let doc = built_column(ColumnProps {
        arrangement: GuiArrangement::Mini,
        mount: true,
        nav: None,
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

/// The pin state a section press leaves and the request it left the reader's keys
/// with.
type Pressed = (PinState, Option<ReaderRequest>);

/// The facts a section press carries (design D7 *Header*): the press the header
/// reports, the active destination's position, and whether the Home content is
/// present.
#[derive(Clone, Copy)]
struct PressFacts {
    press: HeaderPress,
    current_tab: Option<usize>,
    home_active: bool,
}

/// The active destination tab's press: position 2 is the active tab, and the Home
/// content is not present.
const ACTIVE_TAB: PressFacts = PressFacts {
    press: HeaderPress::Destination(2),
    current_tab: Some(2),
    home_active: false,
};

/// The Home icon's press while the Home content is present, which is the only
/// destination it marks current.
const HOME: PressFacts = PressFacts {
    press: HeaderPress::Destination(HOME_POSITION),
    current_tab: None,
    home_active: true,
};

/// The props of the section-press harness: the press the header reports, the pin
/// state the press starts from, whether the reader holds the Library panel's
/// slot, and the cell it reports through.
#[derive(Clone)]
struct PressProps {
    facts: PressFacts,
    pin: PinState,
    reader_open: bool,
    result: Rc<RefCell<Option<Pressed>>>,
}

/// One section press through the root's own answer (`destination_opened`): reports
/// the pin state it leaves and the request the reader's keys carry afterwards.
fn press_app(props: PressProps) -> Element {
    let PressProps {
        facts,
        pin,
        reader_open,
        result,
    } = props;
    let PressFacts {
        press,
        current_tab,
        home_active,
    } = facts;
    let mut pin_signal = use_signal(move || pin);
    let mut view_signal = use_signal(MiniView::default);
    let mut keys_signal = use_signal(ReaderKeys::default);
    use_hook(move || {
        destination_opened(
            press,
            reader_open,
            &mut keys_signal,
            GuiArrangement::Wide,
            &mut pin_signal,
            &mut view_signal,
            current_tab,
            home_active,
        );
        result
            .borrow_mut()
            .replace((pin_signal.cloned(), keys_signal.cloned().request));
    });
    rsx! {
        div { "press-harness" }
    }
}

/// Run one section press from `pin`, with the reader holding the Library panel's
/// slot or not.
fn pressed(facts: PressFacts, pin: PinState, reader_open: bool) -> Pressed {
    let result = Rc::new(RefCell::new(None));
    let mut vdom = VirtualDom::new_with_props(
        press_app,
        PressProps {
            facts,
            pin,
            reader_open,
            result: Rc::clone(&result),
        },
    );
    vdom.rebuild_in_place();
    result.borrow_mut().take().expect("the press harness ran")
}

/// Contract (`gui-library-navigation-sidebar` spec *The Ebook Reader closes on a
/// destination press*; design D8): pressing the destination the reader covers
/// closes the book — the reader reports the position it left
/// (`ProgressKind::Close`) — and the pinned Full view stays open, because that
/// press covered the active destination rather than the content behind it.
#[test]
fn a_destination_press_from_the_reader_closes_the_book_and_keeps_the_full_view() {
    let full = PinState::Pinned {
        view: PinnedView::Full,
        pick: MiniView::Library,
    };

    assert_eq!(
        pressed(ACTIVE_TAB, full, true),
        (full, Some(ReaderRequest::Close)),
        "a destination press from the reader"
    );
}

/// Contract (`gui-library-navigation-sidebar` spec *The Ebook Reader closes on a
/// destination press*; design D8): the Home icon is a destination too, so pressing
/// it while the reader covers the Home content closes the book and the pinned Full
/// view stays open. Reading `home_active` alone would close the Full view to the
/// Queue, as a press on the content behind the reader does.
#[test]
fn a_home_press_from_the_reader_closes_the_book_and_keeps_the_full_view() {
    let full = PinState::Pinned {
        view: PinnedView::Full,
        pick: MiniView::Library,
    };

    assert_eq!(
        pressed(HOME, full, true),
        (full, Some(ReaderRequest::Close)),
        "a Home press from the reader"
    );
}
