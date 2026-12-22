//! Headless tests of PANEL BASE's functional decisions (`gui-component-architecture`
//! design D1, D9, D10): the no-collapse rule, which keeps the `z` toggle off
//! while the Library panel does not show beside the queue, the playback block's
//! idle rule, which keeps the block out of a column that has nothing to play,
//! and the divider drag,
//! whose capture carries its moves and its release wherever the pointer goes.
//! The state the measurement and the toggles pick is `window/panel/tests.rs`;
//! each state's region order, the rail's and the strip's own content, and every
//! hover look are shape, so no test checks them here. The drag test dispatches
//! real Blitz pointer events, so no test opens a window, sleeps, or reaches the
//! core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;

use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::{AttachedTargetKind, AudioOutputAvailability, NowPlayingMediaKind};
use mbv_config::GuiPanelWidths;

use super::rail::CollapsedRail;
use super::{DividerName, DividerSide, Panel, PanelDivider, painted_toggles};
use crate::art::GuiArtRef;
use crate::bridge::frame::GuiPanelToggles;
use crate::bridge::frame::playback::{
    GuiPlayerControls, GuiPlayhead, GuiQueuePlayback, GuiTransportAvailability,
};
use crate::bridge::frame::speaker::GuiSpeakerControl;
use crate::bridge::layout::LayoutSize;
use crate::core_thread::CoreInput;
use crate::window::app::SnapcastToggleFacts;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::library_top_bar::LibraryTopBarProps;
use crate::window::input::f32_from_f64;
use crate::window::layout::use_layout_reporter;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::panel::{GuiPanelState, panel_state};
use crate::window::playhead::{Playhead, Times};
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::Sections;
use crate::window::test_fixture::{PointerKind, marked_values, pointer, poll_until_idle};

/// A container tall enough for the expanded artboard, so the size picks no
/// state and only the toggles do.
const TALL: LayoutSize = LayoutSize {
    width: 640.0,
    height: 900.0,
};

/// The sized column's width when the drag starts, in pixels: the Queue panel's
/// default, so the clamp's ends sit one drag distance apart.
const START_WIDTH: f32 = 400.0;

/// The container the divider's drag resizes inside: wide enough that the clamp
/// lets the width follow the pointer to both of its ends.
const CONTAINER_WIDTH: f32 = 1200.0;

/// The pointer x outside the window the drag leaves through, in pixels.
const OUTSIDE_X: f32 = -1000.0;

/// The toggles a test hands the rule: the collapse on, the fold as asked.
fn collapsed(queue_folded: bool) -> GuiPanelToggles {
    GuiPanelToggles {
        collapsed: true,
        queue_folded,
        ui_reset_epoch: 0,
        user_play_epoch: 0,
        config: mbv_config::PanelConfig::default(),
    }
}

/// The root of the drag fixture: the divider over a container of the fixture's
/// width, wired to the width store as the Queue column's divider is
/// (`render::queue_divider`), whose callback clamps and saves every step.
fn divider_app(props: FixtureProps) -> Element {
    let FixtureProps { side, handle } = props;
    let store = use_hook(|| PanelWidthsStore::new(GuiPanelWidths::default(), Arc::new(|_| {})));
    handle.borrow_mut().replace(store.clone());
    let mut drag_widths = store.clone();
    rsx! {
        div {
            style: "display: flex; flex-direction: row; width: {CONTAINER_WIDTH}px; height: 300px;",
            PanelDivider {
                side: side,
                name: DividerName::Queue,
                width: START_WIDTH,
                on_drag: move |width| {
                    drag_widths.drag_queue_width(width, CONTAINER_WIDTH);
                },
                on_reset: move |()| {},
            }
        }
    }
}

/// The handles the root hands the test.
#[derive(Clone)]
struct FixtureProps {
    /// The side the sized column sits on.
    side: DividerSide,
    /// The width store the divider's drag saves through.
    handle: Rc<RefCell<Option<PanelWidthsStore>>>,
}

/// One mounted divider the test drives through Blitz pointer events.
struct Fixture {
    doc: DioxusDocument,
    store: PanelWidthsStore,
}

impl Fixture {
    fn poll_until_idle(&mut self) {
        poll_until_idle(&mut self.doc);
    }

    /// The divider band's centre, in the window's logical pixels.
    fn centre(&self) -> (f32, f32) {
        let node = self
            .doc
            .inner()
            .query_selector("[data-divider=\"queue\"]")
            .expect("the selector is valid")
            .expect("the band is painted");
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(node)
            .expect("the band is laid out");
        (
            f32_from_f64(rect.x + rect.width / 2.0),
            f32_from_f64(rect.y + rect.height / 2.0),
        )
    }

    /// Dispatch one Blitz pointer event at `x`/`y`.
    fn pointer(&mut self, kind: PointerKind, x: f32, y: f32) {
        self.doc
            .handle_ui_event(pointer(kind, x, y, kind.buttons()));
    }

    /// The Queue column's saved width, as the drag's callback left it.
    fn saved_queue_width(&self) -> Option<f32> {
        self.store.dragged().queue
    }
}

/// One mounted divider on a container of the fixture's width.
fn built(side: DividerSide) -> Fixture {
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            divider_app,
            FixtureProps {
                side,
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1280, 400, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    let store = handle
        .borrow()
        .clone()
        .expect("the root handed the width store over");
    let mut fixture = Fixture { doc, store };
    fixture.poll_until_idle();
    fixture.doc.inner.borrow_mut().resolve(0.0);
    fixture.poll_until_idle();
    fixture
}

/// Contract (task 13.24, design D10): on an unpinned window the collapse toggle
/// paints the rail only while the Library panel shows beside the queue, so an
/// unpinned queue-only window keeps the expanded artboard; the queue fold is
/// untouched and still folds the queue.
#[rstest::rstest]
#[case::an_unpinned_queue_only_window_keeps_the_expanded_artboard(
    false,
    false,
    GuiPanelState::Expanded
)]
#[case::a_collapsed_panel_beside_the_library_paints_the_rail(true, false, GuiPanelState::Rail)]
#[case::an_unpinned_queue_only_window_still_folds_its_queue(
    false,
    true,
    GuiPanelState::ExpandedWithoutQueue
)]
fn the_collapse_toggle_of_an_unpinned_window_applies_only_beside_the_library(
    #[case] library_visible: bool,
    #[case] queue_folded: bool,
    #[case] expected: GuiPanelState,
) {
    let toggles = painted_toggles(collapsed(queue_folded), library_visible, false);

    assert_eq!(panel_state(TALL, &toggles), expected);
}

/// Contract (gui-pin-window design D7 *Rail*): a pinned queue-only window paints
/// the collapsed rail, because its collapse control sits in the queue footer
/// whether or not the Library panel shows.
#[test]
fn a_collapsed_pinned_queue_only_window_paints_the_rail() {
    let toggles = painted_toggles(collapsed(false), false, true);

    assert_eq!(panel_state(TALL, &toggles), GuiPanelState::Rail);
}

/// The times the rail fixture drives: a frozen monotonic clock (D10).
struct FrozenTimes;

impl Times for FrozenTimes {
    fn now_ms(&self) -> f64 {
        0.0
    }

    fn wall_now_ms(&self) -> i64 {
        0
    }
}

/// The handle the root hands the test.
#[derive(Clone)]
struct RailProps {
    handle: Rc<RefCell<Option<Sections>>>,
    /// Whether the rail is the pinned window's, which paints the quick
    /// toggles.
    pinned: bool,
}

/// The root of the rail fixture: the collapsed rail over the contexts it
/// consumes, with the cell the root hands its section store back through.
fn rail_app(props: RailProps) -> Element {
    let RailProps { handle, pinned } = props;
    let (sender, _core) = mpsc::channel::<CoreInput>();
    let link = CoreLink::new(sender);
    provide_context(CoreLink::clone(&link));
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    handle.borrow_mut().replace(sections);
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let times: Arc<dyn Times> = Arc::new(FrozenTimes);
    let playhead_clock = Arc::clone(&clock);
    provide_context(use_hook(move || Playhead::new(playhead_clock, times)));
    provide_context(Arc::clone(&clock));
    provide_context(use_hook(
        crate::window::components::art_image::ArtEvents::new,
    ));
    provide_context(use_hook(crate::window::clock::FiredTimers::new));
    rsx! {
        CollapsedRail { art: None, pinned }
    }
}

/// One mounted collapsed rail whose speaker section reports `muted`, as the
/// core thread's collect writes it.
fn built_rail(pinned: bool, muted: bool) -> DioxusDocument {
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            rail_app,
            RailProps {
                handle: Rc::clone(&handle),
                pinned,
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1280, 800, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    let sections = handle
        .borrow_mut()
        .take()
        .expect("the root handed its section store over");
    let mut speaker = sections.speaker;
    doc.vdom.in_runtime(move || {
        speaker.set(GuiSpeakerControl {
            availability: AudioOutputAvailability::Unavailable,
            muted,
        });
    });
    poll_until_idle(&mut doc);
    doc
}

/// Contract (user request 2026-12-08): the rail's expand control paints at
/// the exact location the expanded footer's collapse control paints — the
/// footer band's height at the rail's floor, at the column's inner edge with
/// the band's own padding — so the press target never moves between the two
/// states.
#[test]
fn the_rail_expand_control_paints_at_the_footer_control_location() {
    let doc = built_rail(false, false);

    assert_eq!(
        marked_values(&doc, "data-panel-expand-band", "style"),
        ["height: var(--bar-height); padding: var(--bar-padding);"],
        "the expand band did not paint the footer band's height and padding"
    );
    // The expand control paints inside the band: the descendant query names
    // it by its accessible name, which only the expand control carries.
    let dom = doc.inner();
    let inside = dom
        .query_selector_all("[data-panel-expand-band] [aria-label='Expand panel']")
        .expect("the descendant selector parsed");
    assert_eq!(
        inside.len(),
        1,
        "the expand control did not paint in the band"
    );
}

/// Contract (user request 2026-12-14): a pinned window's rail is a quick
/// toggle bar — the Mute, Snapcast, Unpin, and Close controls of the global
/// header it hides, in one vertical row — and an unpinned rail paints none of
/// them.
#[rstest::rstest]
#[case::pinned(true, &["Mute", "Connect to Snapserver", "Unpin", "Close"])]
#[case::unpinned(false, &[])]
fn a_pinned_rail_paints_the_quick_toggles(#[case] pinned: bool, #[case] expected: &[&str]) {
    let doc = built_rail(pinned, false);
    let dom = doc.inner();
    let toggles = dom
        .query_selector_all("[data-panel-quick-toggles] [data-control-kind='rail-toggle']")
        .expect("the descendant selector parsed");
    let labels: Vec<&str> = toggles
        .iter()
        .filter_map(|id| dom.get_node(*id)?.attr("aria-label".into()))
        .collect();

    assert_eq!(labels, expected);
}

/// Contract (`gui-tooltips` spec, "Stateful icon updates its tooltip with
/// state"): the pinned rail's Mute control is the Speaker dropdown's mute row,
/// so it names the action its press takes — `Unmute` while the shown owner is
/// muted.
#[rstest::rstest]
#[case::muted(true, "Unmute")]
#[case::unmuted(false, "Mute")]
fn the_rail_mute_control_names_the_action_its_press_takes(
    #[case] muted: bool,
    #[case] expected: &str,
) {
    let doc = built_rail(true, muted);

    assert_eq!(
        marked_values(&doc, "data-rail-mute", "aria-label"),
        [expected]
    );
    assert_eq!(
        marked_values(&doc, "data-rail-mute", "data-tooltip"),
        [expected]
    );
}

/// Contract (task 2.3, the spec's "A divider drag leaves the window"): the
/// divider captures the pointer on its press, so a drag that leaves the window
/// keeps reporting the sized column's width — the saved width is the callback's
/// clamp — and the release outside ends the drag. The max is the bigger of
/// 720 px and 40% of the window's width beside the Library column, so the
/// 1200 px fixture stops at 720 px (user request 2026-12-13).
#[rstest::rstest]
#[case::a_drag_left_narrows_the_queue_column_to_the_min(DividerSide::Left, 400.0)]
#[case::a_drag_right_widens_the_queue_column_to_the_max(DividerSide::Right, 720.0)]
fn a_divider_drag_leaves_the_window(#[case] side: DividerSide, #[case] expected: f32) {
    let mut fixture = built(side);
    let (x, y) = fixture.centre();
    fixture.pointer(PointerKind::Down, x, y);
    fixture.poll_until_idle();
    fixture.pointer(PointerKind::Move, OUTSIDE_X, y);
    fixture.poll_until_idle();
    fixture.pointer(PointerKind::Up, OUTSIDE_X, y);
    fixture.poll_until_idle();

    assert_eq!(fixture.saved_queue_width(), Some(expected));
}

/// A container short enough for the compact strip, so the size picks it.
const SHORT: LayoutSize = LayoutSize {
    width: 640.0,
    height: 400.0,
};

/// The props of the rail-mount fixture's root: the container the panel measures,
/// whether the toolbar sits in the queue column, and what the player holds.
#[derive(Clone, Copy)]
struct MountProps {
    container: LayoutSize,
    toolbar: bool,
    frame: Frame,
}

/// What the player holds for one fixture (the `playback` section and the
/// playhead anchor the window stamps from it).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Frame {
    /// Nothing loaded: the fresh frame a window starts with.
    NothingLoaded,
    /// Nothing is loaded, while the player still carries the last item's
    /// position and runtime. This is the frame the user reported (2026-12-22):
    /// a seek bar with its knob near the end, a pause control, and two clocks —
    /// the stopped player's leftovers.
    Stopped,
    /// An item plays.
    Playing,
    /// An item is loaded and paused.
    Paused,
    /// An item is loaded and nothing names it: an active transport whose title
    /// the shown queue cannot resolve.
    Untitled,
}

impl Frame {
    /// The `playback` section for this frame.
    fn playback(self) -> GuiQueuePlayback {
        let (title, shown, artwork) = match self {
            Self::NothingLoaded | Self::Stopped => (None, false, None),
            Self::Untitled => (
                None,
                true,
                Some(GuiArtRef::Image {
                    src: "mbv-art://localhost/card/k".to_owned(),
                }),
            ),
            Self::Playing | Self::Paused => (
                Some("Track title"),
                true,
                Some(GuiArtRef::Image {
                    src: "mbv-art://localhost/card/k".to_owned(),
                }),
            ),
        };
        GuiQueuePlayback {
            host: String::new(),
            host_is_remote: false,
            attached_target: AttachedTargetKind::default(),
            shown,
            show_controls: shown,
            now_playing_title: title.map(str::to_owned),
            now_playing_media: NowPlayingMediaKind::default(),
            parent_line: None,
            episode_badge: None,
            availability: GuiTransportAvailability {
                stop: shown,
                next: true,
                previous: true,
            },
            status_indicators: None,
            artwork,
            track_chips: None,
            target_choices: Vec::new(),
            controls: GuiPlayerControls::default(),
        }
    }

    /// The playhead anchor the window stamps for this frame, `None` while no
    /// anchor holds.
    fn anchor(self) -> Option<GuiPlayhead> {
        let (active, paused, position_secs, runtime_secs) = match self {
            Self::NothingLoaded => return None,
            // The reported clocks: 20:35 played of 22:34, and a transport that
            // is not paused (the pause control), with nothing loaded.
            Self::Stopped => (false, false, 1235, 1354),
            Self::Playing | Self::Untitled => (true, false, 12, 240),
            Self::Paused => (true, true, 12, 240),
        };
        Some(GuiPlayhead {
            active,
            active_slot: None,
            position_ticks: mbv_emby_model::TICKS_PER_SECOND * position_secs,
            runtime_ticks: mbv_emby_model::TICKS_PER_SECOND * runtime_secs,
            paused,
        })
    }
}

/// The toolbar's props as the root hands them to the panel while it sits in the
/// queue column: the Mini arrangement with the Queue showing, and no report the
/// fixture reads.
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
        queue_active: true,
    }
}

/// The root of the rail-mount fixture: the panel over the contexts `App`
/// provides it, with the toolbar's own props mounted or not.
fn mount_app(props: MountProps) -> Element {
    let MountProps {
        container,
        toolbar,
        frame,
    } = props;
    let (sender, _core) = mpsc::channel::<CoreInput>();
    let link = CoreLink::new(sender);
    provide_context(CoreLink::clone(&link));
    provide_context(use_layout_reporter());
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let times: Arc<dyn Times> = Arc::new(FrozenTimes);
    let playhead_clock = Arc::clone(&clock);
    let playhead = use_hook(move || Playhead::new(playhead_clock, times));
    // The player's facts the fixture paints, written before the panel's first
    // read.
    let mut seeding = sections.clone();
    let mut seeding_playhead = playhead.clone();
    use_hook(move || {
        seeding.playback.set(frame.playback());
        if let Some(anchor) = frame.anchor() {
            seeding_playhead.stamp(anchor);
        }
    });
    provide_context(playhead.clone());
    provide_context(ListStates::new());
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
    rsx! {
        div { class: "flex h-full min-h-0 w-full min-w-0",
            Panel {
                container,
                mini_bar: toolbar.then(bar_props),
                rail: toolbar,
            }
        }
    }
}

/// One mounted panel over a `container`-sized row, with the toolbar's props
/// mounted or not and the fixture's player holding `frame`.
fn built_panel(container: LayoutSize, toolbar: bool, frame: Frame) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            mount_app,
            MountProps {
                container,
                toolbar,
                frame,
            },
        ),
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

/// Whether the selector names a node in the painted panel.
fn presents(doc: &DioxusDocument, selector: &str) -> bool {
    matches!(doc.inner().query_selector(selector), Ok(Some(_)))
}

/// Whether the rail paints immediately left of the box `selector` names: the
/// column that box paints in follows the rail in the row they share.
fn rail_leads(doc: &DioxusDocument, selector: &str) -> bool {
    presents(doc, &format!("[data-navigation-rail] + div {selector}"))
}

/// Contract (`add-miniview-navigation-rail` spec *The miniview shows a
/// navigation rail*, its Queue scenario; design D3): while the toolbar sits in
/// the queue column, the rail paints beside the queue box — the box's column
/// follows the rail in the row they share, so no rail action changes the queue's
/// size.
#[test]
fn the_rail_paints_beside_the_queue_box() {
    let doc = built_panel(TALL, true, Frame::NothingLoaded);

    assert!(
        rail_leads(&doc, "[data-queue-box]"),
        "the Queue view painted no rail beside the queue box"
    );
}

/// Contract (the same requirement's compact-strip sentence; design D3): in the
/// compact strip the rail takes the full column height beside the strip and the
/// toolbar. The fixture plays an item, because the panel paints the strip only
/// while it has a playback block to carry there.
#[test]
fn the_rail_paints_beside_the_compact_strip() {
    let doc = built_panel(SHORT, true, Frame::Playing);

    assert!(
        rail_leads(&doc, "[data-panel=\"strip\"]"),
        "the compact strip painted no rail beside it"
    );
}

/// Contract (the same requirement's absence rule): the rail shows in the
/// miniview alone, so a panel column without the toolbar — the Narrow and Wide
/// arrangements — paints none.
#[test]
fn the_rail_does_not_paint_without_the_toolbar() {
    let doc = built_panel(TALL, false, Frame::NothingLoaded);

    assert!(
        !presents(&doc, "[data-navigation-rail]"),
        "the panel painted a rail while the toolbar sat outside the queue column"
    );
}

/// Contract (user report 2026-12-22: the player block painted with nothing
/// playing; `queue-playback-panel` *Idle collapse in queue-visible layouts*):
/// the panel paints no playback block while the player holds no item — no seek
/// bar, no transport, no clocks, no still, and no title — and the queue takes
/// the rows the block would hold. The frame is the one reported: nothing is
/// loaded, the player still carries the last position and runtime. The two
/// cases are the panel's size arms, which are the whole of the rule: the Mini
/// view and the pinned Queue view hand the same arms their own toolbar and pin
/// facts, and a pin with nothing collapsed paints no other state.
#[rstest::rstest]
#[case::the_idle_expanded_artboard(TALL, Frame::NothingLoaded)]
#[case::the_idle_compact_strip(SHORT, Frame::NothingLoaded)]
#[case::the_reported_expanded_artboard(TALL, Frame::Stopped)]
#[case::the_reported_compact_strip(SHORT, Frame::Stopped)]
fn the_panel_paints_no_playback_block_while_no_item_is_loaded(
    #[case] container: LayoutSize,
    #[case] frame: Frame,
) {
    let doc = built_panel(container, true, frame);

    assert!(
        !presents(&doc, "[data-target=\"visualSlot\"]"),
        "the idle panel painted the block's still"
    );
    assert!(
        !presents(&doc, "[data-target=\"playPause\"]"),
        "the idle panel painted the block's transport"
    );
    assert!(
        !presents(&doc, "[data-clocks]"),
        "the idle panel painted the block's clocks"
    );
    assert!(
        !presents(&doc, "[data-now-playing-title]"),
        "the idle panel painted the block's title"
    );
    assert!(
        presents(&doc, "[data-queue-box]"),
        "the idle panel left the block's rows to nothing instead of the queue"
    );
}

/// Contract (the same rule's other side; `queue-playback-panel` *Idle collapse
/// in queue-visible layouts*: "Paused playback counts as active"): while the
/// player holds an item, the panel paints the block — in a column too short for
/// the artboard as in the expanded one — and a paused item keeps it, so the
/// rule is the loaded item and not the transport's play state.
#[rstest::rstest]
#[case::a_playing_expanded_artboard(TALL, Frame::Playing)]
#[case::a_playing_compact_strip(SHORT, Frame::Playing)]
#[case::a_paused_expanded_artboard(TALL, Frame::Paused)]
#[case::a_paused_compact_strip(SHORT, Frame::Paused)]
fn the_panel_paints_the_block_while_an_item_is_loaded(
    #[case] container: LayoutSize,
    #[case] frame: Frame,
) {
    let doc = built_panel(container, true, frame);

    assert!(
        presents(&doc, "[data-target=\"visualSlot\"]"),
        "the loaded panel painted no still"
    );
    assert!(
        presents(&doc, "[data-target=\"playPause\"]"),
        "the loaded panel painted no transport"
    );
}

/// Contract (the same rule, read off the loaded item and never off the title
/// text): an item whose title the shown queue cannot resolve still paints the
/// block, and the arrangement is the control row alone — no stage and no title.
#[test]
fn the_panel_paints_the_control_row_while_a_loaded_item_has_no_title() {
    let doc = built_panel(TALL, true, Frame::Untitled);

    assert!(
        presents(&doc, "[data-target=\"playPause\"]"),
        "the loaded panel painted no transport"
    );
    assert!(
        !presents(&doc, "[data-target=\"visualSlot\"]"),
        "the untitled panel painted a still the rule does not give it"
    );
    assert!(
        !presents(&doc, "[data-now-playing-title]"),
        "the untitled panel painted a title it has none of"
    );
}
