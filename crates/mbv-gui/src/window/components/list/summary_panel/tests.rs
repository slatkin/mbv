//! Headless tests of the summary panel's painted structure (design D3 of
//! `library-summary-panel`): the Hide played toggle the frame decides, the five
//! `44 px` rows List mode paints inside the body, the cards Carousel mode fits
//! into it, the intent a header tab press sends, and the step its carousel
//! controls take.
//!
//! Each test mounts the panel over a laid-out document and reads the painted
//! structure — a box's size, a marker's value, an act on the core channel. No
//! window opens, nothing sleeps, and no test reaches a core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_dom::UserAgentStylesheet;
use blitz_traits::events::{
    BlitzWheelDelta, BlitzWheelEvent, BlitzWheelPhase, BlitzWheelSource, MouseEventButtons, Point,
    PointerCoords, UiEvent,
};
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::dioxus_html::geometry::WheelDelta;
use dioxus_native::prelude::dioxus_html::geometry::euclid::Vector3D;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::LibrarySummaryPanel;
use super::carousel::wheel_step;
use crate::bridge::frame::list::{
    GuiListId, GuiListRowFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowRole,
};
use crate::bridge::frame::summary::{
    GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryMode, GuiSummaryTab, GuiSummaryTabFrame,
};
use crate::bridge::intent::{GuiListAct, GuiListIntent, GuiSummaryAct};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::input::f32_from_f64;
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;
use crate::window::test_fixture::{
    MountedBoxes, PointerKind, attribute_values, pointer, poll_until_idle,
};

/// The rows the List mode fixture carries: more than the five the body shows,
/// so the body has to scroll.
const SEVEN_ROWS: usize = 7;

/// The items the Carousel fixtures carry: more than any panel width fits, so a
/// wider panel visibly paints more cards than a narrow one.
const TEN_ITEMS: usize = 10;

/// The width the panel's fixtures mount at unless they name their own, in CSS
/// pixels.
const PANEL_WIDTH: u32 = 600;

/// The panel width a narrow Library column reports, in CSS pixels: three
/// portrait cards, the count design D3 never falls below.
const NARROW_WIDTH: u32 = 400;

/// The panel width a wide Library column reports, in CSS pixels: six portrait
/// cards inside the same fixed height.
const WIDE_WIDTH: u32 = 800;

/// The fixture CSS: the utilities the panel and LIST BASE lay out with.
const FIXTURE_CSS: &str = concat!(
    ".flex { display: flex; }",
    ".flex-col { flex-direction: column; }",
    ".flex-1 { flex: 1 1 0%; }",
    ".flex-none { flex: none; }",
    ".min-h-0 { min-height: 0; }",
    ".min-w-0 { min-width: 0; }",
    ".h-full { height: 100%; }",
    ".w-full { width: 100%; }",
    ".items-center { align-items: center; }",
    "button { padding: 0; border: 0; }",
);

/// The fixture's summary list instance: the core mints one per destination.
fn panel_id() -> GuiListId {
    GuiListId::new("summary:shows:0")
}

/// One item row of the panel's list, with the hover controls the destination's
/// rows offer.
fn item_row(key: &str, title: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: title.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        letter_group: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
    }
}

/// `count` item rows, keyed `item-0` on.
fn rows(count: usize) -> Vec<GuiListRowFrame> {
    (0..count)
        .map(|index| item_row(&format!("item-{index}"), &format!("Item {index}")))
        .collect()
}

/// `count` display-only premiere rows, keyed `item-0` on: the Upcoming tab's
/// items take no selection, so they offer no play state and no hover action.
fn premieres(count: usize) -> Vec<GuiListRowFrame> {
    (0..count)
        .map(|index| GuiListRowFrame {
            hover_actions: GuiRowActionsFrame {
                actions: Vec::new(),
                toggle: false,
            },
            ..item_row(&format!("item-{index}"), &format!("Premiere {index}"))
        })
        .collect()
}

/// The fixture's frame: the mode under test, the tab's Hide played state, and
/// the rows the active tab carries. Recent is the active tab and Favourites the
/// tab a press opens in the header test.
fn frame(
    mode: GuiSummaryMode,
    hide_played: Option<bool>,
    rows: Vec<GuiListRowFrame>,
) -> GuiSummaryFrame {
    GuiSummaryFrame {
        id: panel_id(),
        tabs: vec![
            GuiSummaryTabFrame {
                tab: GuiSummaryTab::Recent,
                count: rows.len(),
                active: true,
            },
            GuiSummaryTabFrame {
                tab: GuiSummaryTab::Favourites,
                count: 0,
                active: false,
            },
        ],
        mode,
        hide_played,
        window_switch: None,
        art_shape: GuiSummaryArtShape::Portrait,
        selected: None,
        rows: Arc::from(rows),
        notice: None,
    }
}

/// The fixture's frame on the Upcoming tab: the display-only tab, which offers
/// no Hide played toggle because its premieres have no played state.
fn upcoming_frame(rows: Vec<GuiListRowFrame>) -> GuiSummaryFrame {
    GuiSummaryFrame {
        tabs: vec![
            GuiSummaryTabFrame {
                tab: GuiSummaryTab::Recent,
                count: 0,
                active: false,
            },
            GuiSummaryTabFrame {
                tab: GuiSummaryTab::Upcoming,
                count: rows.len(),
                active: true,
            },
        ],
        ..frame(GuiSummaryMode::Carousel, None, rows)
    }
}

/// The mounted panel's props: the frame it paints, the core channel it sends
/// through, and the cell the root hands its list states back through.
#[derive(Clone)]
struct PanelProps {
    section: GuiSummaryFrame,
    core: mpsc::Sender<CoreInput>,
    states: Rc<RefCell<Option<ListStates>>>,
}

/// The root: the contexts the panel reads, then the panel itself, inside a
/// bounded column so its own fixed heights are what it paints.
fn panel_app(props: PanelProps) -> Element {
    let PanelProps {
        section,
        core,
        states: handle,
    } = props;
    let states = use_hook(ListStates::new);
    provide_context(states.clone());
    handle.borrow_mut().replace(states);
    provide_context(use_hook(move || CoreLink::new(core)));
    rsx! {
        div {
            style: "display: flex; flex-direction: column; height: 400px;",
            LibrarySummaryPanel { section: SectionRef::new(section), drag: false }
        }
    }
}

/// One mounted panel, the acts that reached the core, and the list states the
/// panel wrote its scroll into.
struct PaintedPanel {
    doc: DioxusDocument,
    core: mpsc::Receiver<CoreInput>,
    states: ListStates,
}

/// The mounted panel, laid out once.
fn painted(section: GuiSummaryFrame) -> PaintedPanel {
    painted_at(section, PANEL_WIDTH)
}

/// The mounted panel in a `width` wide window, laid out once.
fn painted_at(section: GuiSummaryFrame, width: u32) -> PaintedPanel {
    let (core, received) = mpsc::channel();
    let states = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            panel_app,
            PanelProps {
                section,
                core,
                states: Rc::clone(&states),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(width, 500, 1.0, ColorScheme::Light)),
            ua_stylesheets: vec![
                UserAgentStylesheet::default_sheet(),
                UserAgentStylesheet::parse(FIXTURE_CSS),
            ],
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    let states = states
        .borrow_mut()
        .take()
        .expect("the root handed its list states over");
    PaintedPanel {
        doc,
        core: received,
        states,
    }
}

impl PaintedPanel {
    /// The `attribute` values the painted panel carries, in paint order.
    fn values(&self, attribute: &str) -> Vec<String> {
        attribute_values(&self.doc, attribute)
    }

    /// The attribute value of the first node matching `selector`.
    fn attr(&self, selector: &str, name: &str) -> String {
        let inner = self.doc.inner();
        let node = inner
            .query_selector(selector)
            .expect("the selector is valid")
            .expect("the panel paints the node");
        inner
            .get_node(node)
            .and_then(|node| node.attr(name.into()))
            .unwrap_or_default()
            .to_owned()
    }

    /// The client bounding rect `(x, y, width, height)` of the node `selector`
    /// names.
    fn rect(&self, selector: &str) -> (f32, f32, f32, f32) {
        let inner = self.doc.inner();
        let node = inner
            .query_selector(selector)
            .expect("the selector is valid")
            .expect("the panel paints the control");
        let rect = inner
            .get_client_bounding_rect(node)
            .expect("the control is laid out");
        (
            f32_from_f64(rect.x),
            f32_from_f64(rect.y),
            f32_from_f64(rect.width),
            f32_from_f64(rect.height),
        )
    }

    /// The points at the centre of the box the selector names.
    fn centre(&self, selector: &str) -> (f32, f32) {
        let (x, y, width, height) = self.rect(selector);
        (x + width / 2.0, y + height / 2.0)
    }

    /// A primary press and release on the box the selector names.
    fn press(&mut self, selector: &str) {
        let (x, y) = self.centre(selector);
        self.doc
            .handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
        self.doc
            .handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
        self.doc
            .handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
        poll_until_idle(&mut self.doc);
    }

    /// Scroll the panel's own list to `top`, as the scroller's native offset
    /// report writes it: the box the body windows its rows over is the list's
    /// own scroll store, and the window reads it back on the next paint.
    fn scroll_to(&mut self, total: f32, top: f32) {
        let states = self.states.clone();
        let id = panel_id();
        self.doc.vdom.in_runtime(move || {
            states.set_scroll(&id, total, top);
        });
        poll_until_idle(&mut self.doc);
    }

    /// The summary acts the panel sent to the core, in order.
    fn summary_acts(&self) -> Vec<GuiSummaryAct> {
        self.core
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::Summary(intent) => Some(intent.act),
                _ => None,
            })
            .collect()
    }

    /// The rows the panel pressed, in order: the acts the core selects and
    /// shows in the Hero.
    fn presses(&self) -> Vec<GuiRowKey> {
        self.core
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::List(GuiListIntent {
                    act: GuiListAct::Press(key),
                    ..
                }) => Some(key),
                _ => None,
            })
            .collect()
    }
}

/// Contract (spec "Shows Upcoming omits the Hide played toggle"): the toolbar
/// paints the toggle only while the frame names a played state, which is
/// `None` on a tab whose items have none.
#[rstest]
#[case::no_played_state(None, 0)]
#[case::played_state_offered(Some(false), 1)]
fn the_hide_played_toggle_paints_only_while_the_frame_offers_one(
    #[case] hide_played: Option<bool>,
    #[case] painted_toggles: usize,
) {
    let fixture = painted(frame(GuiSummaryMode::List, hide_played, Vec::new()));

    assert_eq!(
        fixture.values("data-summary-hide-played").len(),
        painted_toggles,
        "the toolbar painted the wrong number of Hide played toggles"
    );
}

/// Contract (spec "List mode displays five scrollable rows inside the fixed
/// height"): the body paints five `44 px` rows inside its `220 px` box, carries
/// the frame's seven rows, and follows its own scroll past the first five.
#[test]
fn the_list_mode_body_paints_five_rows_and_scrolls_beyond_them() {
    let mut fixture = painted(frame(GuiSummaryMode::List, Some(false), rows(SEVEN_ROWS)));
    let rows_height = 7.0 * 44.0;
    let body_height = 220.0;

    assert_eq!(
        fixture.values("data-pointer-row").len(),
        5,
        "the body did not paint the five rows the box holds"
    );
    assert_eq!(
        fixture.doc.box_rect("data-pointer-row").3,
        44.0,
        "a summary row is not 44 px tall"
    );
    assert_eq!(
        fixture.doc.box_content_height("data-list-viewport"),
        rows_height,
        "the body does not carry the seven rows its frame lists"
    );

    // The offset the scroller's own native report writes at the body's end.
    fixture.scroll_to(rows_height, rows_height - body_height);

    assert_eq!(
        fixture
            .values("data-pointer-row")
            .last()
            .map(String::as_str),
        Some("item-6"),
        "the body did not follow its own scroll past the five rows"
    );
}

/// Contract (design D1, D3): a press on a summary tab sends `SelectTab` for the
/// category it painted, through the core link, and nothing else.
#[test]
fn pressing_a_tab_sends_the_summary_intent_that_opens_it() {
    let mut fixture = painted(frame(GuiSummaryMode::Carousel, Some(false), Vec::new()));

    fixture.press("[data-summary-tab=\"favourites\"]");

    assert_eq!(
        fixture.summary_acts(),
        [GuiSummaryAct::SelectTab(GuiSummaryTab::Favourites)],
        "the press did not send the tab's own intent"
    );
}

/// Contract (spec "Carousel mode shows at least three cards responsively"):
/// Carousel mode paints three cards at a narrow Library width and more of them
/// inside the same fixed height once the column widens.
#[test]
fn the_carousel_paints_three_cards_narrow_and_more_when_wider() {
    let narrow = painted_at(
        frame(GuiSummaryMode::Carousel, Some(false), rows(TEN_ITEMS)),
        NARROW_WIDTH,
    );
    let wide = painted_at(
        frame(GuiSummaryMode::Carousel, Some(false), rows(TEN_ITEMS)),
        WIDE_WIDTH,
    );

    assert_eq!(
        narrow.values("data-summary-card").len(),
        3,
        "the narrow panel did not paint the three cards design D3 floors at"
    );
    assert_eq!(
        wide.values("data-summary-card").len(),
        6,
        "the wide panel did not fit the six portrait cards its track holds"
    );
}

/// Contract (spec "Next control steps one card and advances selection"): a press
/// on `>` steps the strip one card and sends exactly one press, for the card it
/// moved the selection to.
#[test]
fn pressing_next_steps_one_card_and_presses_it() {
    let mut section = frame(GuiSummaryMode::Carousel, Some(false), rows(SEVEN_ROWS));
    section.selected = Some(GuiRowKey::new("item-0"));
    let mut fixture = painted(section);

    fixture.press("[data-summary-next]");

    assert_eq!(
        fixture.presses(),
        [GuiRowKey::new("item-1")],
        "the next control did not step one card and press it"
    );
}

/// Contract (spec "Stepping on Shows Upcoming moves the carousel without
/// selecting a Hero"): on the display-only tab a step shifts the strip by one
/// card and sends no press, because its premieres take no selection.
#[test]
fn stepping_a_display_only_tab_shifts_the_strip_and_presses_nothing() {
    let mut fixture = painted(upcoming_frame(premieres(TEN_ITEMS)));

    fixture.press("[data-summary-next]");

    assert_eq!(
        fixture.presses(),
        Vec::new(),
        "a display-only tab pressed a card"
    );
    assert_eq!(
        fixture
            .values("data-pointer-row")
            .first()
            .map(String::as_str),
        Some("item-1"),
        "the strip did not shift by one card"
    );
}

/// Contract (carousel horizontal trackpad and wheel scrolling): horizontal
/// trackpad pixel deltas and discrete wheel lines step the strip in Blitz's
/// sign convention, accumulating small pixel events until one step threshold is
/// crossed and clearing the accumulator on direction reversal.
#[rstest]
#[case::horizontal_swipe_forward(
    &[WheelDelta::Pixels(Vector3D::new(-24.0, 0.0, 0.0)), WheelDelta::Pixels(Vector3D::new(-24.0, 0.0, 0.0))],
    &[None, Some(true)],
)]
#[case::horizontal_swipe_backward(
    &[WheelDelta::Pixels(Vector3D::new(30.0, 0.0, 0.0)), WheelDelta::Pixels(Vector3D::new(20.0, 0.0, 0.0))],
    &[None, Some(false)],
)]
#[case::direction_reversal_resets_accum(
    &[WheelDelta::Pixels(Vector3D::new(-30.0, 0.0, 0.0)), WheelDelta::Pixels(Vector3D::new(30.0, 0.0, 0.0)), WheelDelta::Pixels(Vector3D::new(20.0, 0.0, 0.0))],
    &[None, None, Some(false)],
)]
#[case::discrete_wheel_lines_step_immediately(
    &[WheelDelta::Lines(Vector3D::new(-1.0, 0.0, 0.0)), WheelDelta::Lines(Vector3D::new(0.0, 1.0, 0.0))],
    &[Some(true), Some(false)],
)]
fn wheel_and_trackpad_gestures_step_the_carousel(
    #[case] deltas: &[WheelDelta],
    #[case] expected: &[Option<bool>],
) {
    let mut accum = 0.0_f64;
    let steps: Vec<Option<bool>> = deltas
        .iter()
        .copied()
        .map(|delta| wheel_step(&mut accum, delta))
        .collect();

    assert_eq!(steps, expected);
}

/// Contract (carousel scroll moves the strip, never selection): a horizontal
/// trackpad swipe over the carousel track scrolls the visible cards without
/// sending `Press` or moving the Hero selection.
#[test]
fn scrolling_the_carousel_shifts_the_strip_without_changing_selection() {
    let mut section = frame(GuiSummaryMode::Carousel, Some(false), rows(TEN_ITEMS));
    section.selected = Some(GuiRowKey::new("item-0"));
    let mut fixture = painted(section);
    let (x, y) = fixture.centre("[data-summary-track]");

    fixture
        .doc
        .handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
    fixture.doc.handle_ui_event(UiEvent::Wheel(BlitzWheelEvent {
        delta: BlitzWheelDelta::Pixels(-50.0, 0.0),
        phase: BlitzWheelPhase::Moved,
        source: BlitzWheelSource::Finger,
        coords: PointerCoords {
            page_x: x,
            page_y: y,
            screen_x: x,
            screen_y: y,
            client_x: x,
            client_y: y,
        },
        buttons: MouseEventButtons::None,
        mods: Modifiers::default(),
        element: Point::default(),
    }));
    poll_until_idle(&mut fixture.doc);

    assert_eq!(
        fixture.presses(),
        Vec::new(),
        "scrolling the carousel should not change selection"
    );
    assert_eq!(
        fixture
            .values("data-pointer-row")
            .first()
            .map(String::as_str),
        Some("item-1"),
        "scrolling the carousel did not shift the visible cards"
    );
}

/// Contract: a playing row paints the animated playing mark in both Carousel
/// cards and List mode (shared flat row painter), and non-playing rows paint
/// none.
#[rstest]
#[case::carousel(GuiSummaryMode::Carousel)]
#[case::list(GuiSummaryMode::List)]
fn a_playing_row_paints_playing_bars_in_both_summary_modes(#[case] mode: GuiSummaryMode) {
    let mut items = rows(3);
    items[1].playing = true;
    let fixture = painted(frame(mode, None, items));

    assert_eq!(
        fixture
            .doc
            .inner()
            .query_selector_all("[data-list-playing] .playing-bars")
            .expect("the selector is valid")
            .len(),
        1,
        "the playing row paints the playing bars mark in {mode:?} mode"
    );
    assert_eq!(
        fixture
            .doc
            .inner()
            .query_selector_all(".playing-bars")
            .expect("the selector is valid")
            .len(),
        1,
        "only the playing row paints playing bars in {mode:?} mode"
    );
}

/// Contract: the summary tab row paints `#2e383c` (`--ef-bg1`) with a 2 px
/// `#7fbbb3` (`--canvas-source`) bottom line inside its 32 px height, and the
/// body and its list/carousel resting fill paint `#1e2326` (`--ef-bg-dim`) in
/// both modes.
#[rstest]
#[case::carousel(GuiSummaryMode::Carousel, "[data-summary-carousel]")]
#[case::list(GuiSummaryMode::List, "[data-summary-list]")]
fn the_summary_header_rule_and_dim_body_paint_in_both_modes(
    #[case] mode: GuiSummaryMode,
    #[case] body_selector: &str,
) {
    let fixture = painted(frame(mode, Some(false), rows(3)));
    let header_style = fixture.attr("[data-summary-header]", "style");
    let body_style = fixture.attr("[data-summary-body]", "style");
    let mode_style = fixture.attr(body_selector, "style");

    assert!(
        header_style.contains("background: var(--ef-bg1);"),
        "the tab row did not use --ef-bg1: {header_style}"
    );
    assert!(
        header_style.contains("border-bottom: 2px solid var(--canvas-source);"),
        "the tab row did not paint the 2 px --canvas-source bottom rule: {header_style}"
    );
    assert!(
        body_style.contains("background: var(--ef-bg-dim);"),
        "the summary body did not use --ef-bg-dim: {body_style}"
    );
    assert!(
        mode_style.contains("--list-row-fill: var(--ef-bg-dim);"),
        "the {mode:?} body did not set --list-row-fill to --ef-bg-dim: {mode_style}"
    );
}

/// Contract: the plain Unplayed switch toggles `SetHidePlayed`, swaps its 8 px
/// ring/solid dot and colour between `--ef-fg` and `--ef-green`, carries the
/// `"Unplayed only"` tooltip, stays at least 24 px high, and never shifts size
/// across states.
#[rstest]
#[case::off(false, "ring", "var(--ef-fg)", true)]
#[case::on(true, "solid", "var(--ef-green)", false)]
fn the_unplayed_switch_toggles_state_without_shifting(
    #[case] on: bool,
    #[case] dot_kind: &str,
    #[case] expected_tone: &str,
    #[case] toggled_to: bool,
) {
    let mut fixture = painted(frame(GuiSummaryMode::Carousel, Some(on), Vec::new()));
    let other = painted(frame(GuiSummaryMode::Carousel, Some(!on), Vec::new()));

    assert_eq!(
        fixture.attr("[data-summary-hide-played]", "data-tooltip"),
        "Unplayed only"
    );
    assert_eq!(
        fixture.attr("[data-summary-unplayed-dot]", "data-summary-unplayed-dot"),
        dot_kind
    );
    assert!(
        fixture
            .attr("[data-summary-unplayed-dot]", "style")
            .contains(&format!("color: {expected_tone};")),
        "the unplayed dot did not paint in {expected_tone}"
    );
    let rect = fixture.rect("[data-summary-hide-played]");
    let other_rect = other.rect("[data-summary-hide-played]");
    assert!(
        rect.3 >= 24.0,
        "the unplayed click area is under 24 px tall"
    );
    assert_eq!(rect, other_rect, "toggling Unplayed shifted its box");

    fixture.press("[data-summary-hide-played]");
    assert_eq!(
        fixture.summary_acts(),
        [GuiSummaryAct::SetHidePlayed(toggled_to)]
    );
}

/// Contract: the Carousel and List controls paint plain 16 px Lucide
/// `gallery-horizontal` and `list` icons 10 px apart (24 px from Unplayed),
/// highlight the active view in `--ef-green` and the inactive view in
/// `--ef-fg`, carry their tooltips, keep at least 24 px hit height, and send
/// `SetMode` without shifting.
#[rstest]
#[case::carousel_active(
    GuiSummaryMode::Carousel,
    "var(--ef-green)",
    "var(--ef-fg)",
    "[data-summary-mode-option=\"list\"]",
    GuiSummaryMode::List
)]
#[case::list_active(
    GuiSummaryMode::List,
    "var(--ef-fg)",
    "var(--ef-green)",
    "[data-summary-mode-option=\"carousel\"]",
    GuiSummaryMode::Carousel
)]
fn the_view_icons_switch_mode_with_fixed_spacing_and_colours(
    #[case] mode: GuiSummaryMode,
    #[case] carousel_tone: &str,
    #[case] list_tone: &str,
    #[case] click_selector: &str,
    #[case] expected_mode: GuiSummaryMode,
) {
    let mut fixture = painted(frame(mode, Some(false), Vec::new()));
    let other = painted(frame(expected_mode, Some(false), Vec::new()));

    assert_eq!(
        fixture.attr("[data-summary-mode-option=\"carousel\"]", "data-tooltip"),
        "Carousel"
    );
    assert_eq!(
        fixture.attr("[data-summary-mode-option=\"list\"]", "data-tooltip"),
        "List"
    );
    assert!(
        fixture
            .attr(
                "[data-summary-mode-option=\"carousel\"] svg.lucide-gallery-horizontal",
                "style",
            )
            .contains(&format!("color: {carousel_tone};")),
        "the carousel icon did not paint in {carousel_tone}"
    );
    assert!(
        fixture
            .attr(
                "[data-summary-mode-option=\"list\"] svg.lucide-list",
                "style"
            )
            .contains(&format!("color: {list_tone};")),
        "the list icon did not paint in {list_tone}"
    );

    let unplayed = fixture.rect("[data-summary-hide-played]");
    let carousel = fixture.rect("[data-summary-mode-option=\"carousel\"]");
    let list = fixture.rect("[data-summary-mode-option=\"list\"]");
    assert!(carousel.3 >= 24.0 && list.3 >= 24.0);
    assert_eq!(carousel.0 - (unplayed.0 + unplayed.2), 24.0);
    assert_eq!(list.0 - (carousel.0 + carousel.2), 10.0);
    assert_eq!(
        carousel,
        other.rect("[data-summary-mode-option=\"carousel\"]")
    );
    assert_eq!(list, other.rect("[data-summary-mode-option=\"list\"]"));

    fixture.press(click_selector);
    assert_eq!(
        fixture.summary_acts(),
        [GuiSummaryAct::SetMode(expected_mode)]
    );
}

/// Contract: a carousel card rounds all four corners of its art box and leaves
/// the text plate below it (and the ring's bottom corners) square.
#[test]
fn carousel_cards_round_all_art_corners_and_keep_the_text_plate_square() {
    let fixture = painted(frame(GuiSummaryMode::Carousel, Some(false), rows(3)));

    let art_style = fixture.attr("[data-summary-card-art]", "style");
    let plate_style = fixture.attr("[data-summary-card-plate]", "style");
    let ring_style = fixture.attr("[data-summary-card-ring]", "style");
    let art_rect = fixture.rect("[data-summary-card-art]");
    let plate_rect = fixture.rect("[data-summary-card-plate]");

    assert!(
        art_style.contains("border-radius: 3px;"),
        "the carousel art box did not round all four corners: {art_style}"
    );
    assert!(
        !plate_style.contains("border-radius"),
        "the carousel text plate should not round its corners: {plate_style}"
    );
    assert!(
        ring_style.contains("border-radius: 3px 3px 0 0;"),
        "the carousel ring should leave bottom corners square: {ring_style}"
    );
    assert!(
        plate_rect.1 >= art_rect.1 + art_rect.3 - 0.5,
        "the text plate ({plate_rect:?}) overlapped the rounded art box ({art_rect:?})"
    );
}
