//! Headless tests of LIBRARY LIST's key map (design D4, D7): the acts a row
//! key raises through the core link, and the keys the map leaves to the
//! router. The scroll offset, the `/` filter, and the tree's open fact are the
//! window's list state and the level's own writes, so no test paints a list,
//! opens a window, or waits.
//!
//! The Thumbnails layout's keys (gui-library-first-layout design D9, task 6.3)
//! step by the published grid's tile row and leave Left and Right to the
//! router: those tests publish the level's grid through the base's layout and
//! measure a viewport, so they open no window either.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use dioxus_native::prelude::*;
use rstest::rstest;

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowMediaKind, GuiRowRole, GuiRowThumbFrame,
};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryMode};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::bridge::keys::{DomKey, DomModifiers};
use crate::core_thread::CoreInput;
use crate::gui_core::GuiListLayout;
use crate::window::channel::CoreLink;
use crate::window::components::list::library::grid::library_rows;
use crate::window::components::list::library::heights::library_heights;
use crate::window::components::list::viewport::RowLayout;
use crate::window::input::KeyOutcome;
use crate::window::list_states::{ListStates, PaintedLayout};
use crate::window::pointer_target::{PointerList, PointerTarget};

use super::route_library_list_key;

/// The list the fixture paints.
const LIST: &str = "library-list";

/// The one row the fixture's list holds.
const ROW: &str = "row-1";

/// The summary panel's own list id, the one `data-pointer-list` the panel
/// writes on its scroller.
const SUMMARY: &str = "summary:shows:0";

/// The fixture's row key.
fn row_key() -> GuiRowKey {
    GuiRowKey::new(ROW)
}

/// One keydown as the DOM names it.
fn dom(value: &'static str) -> DomKey {
    DomKey {
        key: value.to_owned(),
        code: String::new(),
        meta_key: false,
        repeat: false,
        modifiers: DomModifiers {
            shift_key: false,
            ctrl_key: false,
            alt_key: false,
        },
    }
}

/// The row the fixture's list paints.
fn row_frame() -> GuiListRowFrame {
    GuiListRowFrame {
        key: row_key(),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: ROW.to_owned(),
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
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The section the window paints: a flat list that holds its one row, or none.
fn section(with_row: bool) -> GuiLibrarySection {
    let rows: Vec<GuiListRowFrame> = if with_row {
        vec![row_frame()]
    } else {
        Vec::new()
    };
    GuiLibrarySection {
        list: GuiListFrame {
            id: GuiListId::new(LIST),
            shape: GuiListShape::Flat,
            selected: None,
            header: Box::new(GuiListHeaderFrame {
                heading: GuiListHeadingFrame::Title("Shows".to_owned()),
                sort: None,
                layout: None,
                columns: Vec::new(),
                choices: Vec::new(),
                filter: None,
                refresh: GuiListRefreshFrame::None,
                view_switch: None,
            }),
            rows: rows.into(),
            letters: None,
            notice: None,
            open_seed: None,
            reveal: None,
        },
        hero: None,
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        summary: None,
        reveal_panel: 0,
        searchable_services: Vec::new(),
        search_reset_epoch: 0,
        find_clear_filter_id: 0,
        rail_pins: Vec::new(),
        opds: None,
    }
}

/// The section the summary cases paint: the main list holding no row, and the
/// panel over it holding the one row.
fn summary_section() -> GuiLibrarySection {
    let mut section = section(false);
    section.summary = Some(GuiSummaryFrame {
        id: GuiListId::new(SUMMARY),
        tabs: Vec::new(),
        mode: GuiSummaryMode::List,
        hide_played: None,
        window_switch: None,
        art_shape: GuiSummaryArtShape::Portrait,
        selected: None,
        rows: Arc::from([row_frame()]),
        notice: None,
    });
    section
}

/// The pointer over the summary panel's own list, marking its row.
fn summary_pointer() -> PointerTarget {
    PointerTarget {
        zone: None,
        list: Some(PointerList::Neutral(GuiListId::new(SUMMARY))),
        row: Some(ROW.to_owned()),
    }
}

/// The pointer over the fixture's list, marking its row or no row.
fn pointer(with_row: bool) -> PointerTarget {
    PointerTarget {
        zone: None,
        list: Some(PointerList::Neutral(GuiListId::new(LIST))),
        row: with_row.then(|| ROW.to_owned()),
    }
}

/// The act the core link received, if any.
fn sent_act(rx: &mpsc::Receiver<CoreInput>) -> Option<GuiListAct> {
    match rx.try_recv().ok()? {
        CoreInput::List(intent) => Some(intent.act),
        _ => None,
    }
}

/// Route one key over the fixture's list inside a mounted scope — the list
/// state's signals need one — and report the map's outcome and the act the
/// core link received.
fn routed(key: &'static str, with_row: bool) -> (Option<KeyOutcome>, Option<GuiListAct>) {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let outcome: Rc<Cell<Option<KeyOutcome>>> = Rc::new(Cell::new(None));
    let mut vdom = VirtualDom::new_with_props(
        |(tx, outcome, key, with_row): (
            mpsc::Sender<CoreInput>,
            Rc<Cell<Option<KeyOutcome>>>,
            &'static str,
            bool,
        )| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let section = section(with_row);
            outcome.set(route_library_list_key(
                &dom(key),
                &pointer(with_row),
                Some(&section),
                &states,
                &link,
                false,
            ));
            rsx! {}
        },
        (tx, Rc::clone(&outcome), key, with_row),
    );
    vdom.rebuild_in_place();
    (outcome.get(), sent_act(&rx))
}

/// Route one key over the fixture's summary panel inside a mounted scope, and
/// report the map's outcome and the intent the core link received. `mini_browse`
/// is the window's Mini browse fact: while it holds the panel paints nothing.
fn routed_summary(
    key: &'static str,
    mini_browse: bool,
) -> (Option<KeyOutcome>, Option<GuiListIntent>) {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let outcome: Rc<Cell<Option<KeyOutcome>>> = Rc::new(Cell::new(None));
    let mut vdom = VirtualDom::new_with_props(
        |(tx, outcome, key, mini_browse): (
            mpsc::Sender<CoreInput>,
            Rc<Cell<Option<KeyOutcome>>>,
            &'static str,
            bool,
        )| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let section = summary_section();
            outcome.set(route_library_list_key(
                &dom(key),
                &summary_pointer(),
                Some(&section),
                &states,
                &link,
                mini_browse,
            ));
            rsx! {}
        },
        (tx, Rc::clone(&outcome), key, mini_browse),
    );
    vdom.rebuild_in_place();
    let sent = match rx.try_recv() {
        Ok(CoreInput::List(intent)) => Some(intent),
        _ => None,
    };
    (outcome.get(), sent)
}

/// Contract (design D7 of `library-summary-panel`): a row key over a hovered
/// summary item acts on the panel's own list exactly as it does on a main-list
/// row — Enter activates the item, `a` queues it — so the panel's cards and rows
/// answer the same gesture.
#[rstest]
#[case::enter("Enter", GuiListAct::Activate(row_key()))]
#[case::enqueue("a", GuiListAct::RowAction(row_key(), GuiRowActionId::Enqueue))]
fn a_row_key_over_a_summary_item_acts_on_the_panel_list(
    #[case] key: &'static str,
    #[case] act: GuiListAct,
) {
    let (outcome, sent) = routed_summary(key, false);

    assert_eq!(
        outcome,
        Some(KeyOutcome::Handled),
        "the map left a summary item's key to the router"
    );
    assert_eq!(
        sent,
        Some(GuiListIntent::new(GuiListId::new(SUMMARY), act)),
        "the summary item's key sent the wrong act"
    );
}

/// Contract (design D7 of `library-summary-panel`): a list key the panel's level
/// turns no mechanic on for is still the panel's — the map answers it, sends no
/// act, and leaves the main list under it alone.
#[test]
fn a_list_key_over_the_panel_acts_on_nothing() {
    let (outcome, sent) = routed_summary("/", false);

    assert_eq!(
        outcome,
        Some(KeyOutcome::Handled),
        "the map left the panel's key to the router"
    );
    assert_eq!(sent, None, "the panel's key sent an act");
}

/// Contract (spec gui-library-summary-panel, *The Mini browse paints no summary
/// panel*; design D9 of `gui-pinned-mini-browse`): while the Mini browse holds,
/// a key whose pointer still marks the summary panel's list is not the map's — it
/// falls through to the router instead of being consumed over a list the window
/// does not paint.
#[test]
fn a_key_over_the_summary_panel_is_the_routers_while_the_mini_browse_holds() {
    let (outcome, sent) = routed_summary("Enter", true);

    assert_eq!(
        outcome, None,
        "the map claimed a key over the summary panel the Mini browse does not paint"
    );
    assert_eq!(sent, None, "the key sent an intent for no painted panel");
}

/// Contract (design D4, D7): a bare row key sends its act for the row the
/// pointer marks, and the map keeps the key.
#[rstest]
#[case::enter("Enter", GuiListAct::Activate(row_key()))]
#[case::enqueue("a", GuiListAct::RowAction(row_key(), GuiRowActionId::Enqueue))]
#[case::open("ArrowRight", GuiListAct::Toggle(row_key(), true))]
#[case::close("ArrowLeft", GuiListAct::Toggle(row_key(), false))]
fn a_row_key_sends_its_act(#[case] key: &'static str, #[case] act: GuiListAct) {
    let (outcome, sent) = routed(key, true);
    assert_eq!(
        outcome,
        Some(KeyOutcome::Handled),
        "the map left a row key to the router"
    );
    assert_eq!(sent, Some(act), "the row key sent the wrong act");
}

/// Contract (design D7): a row key over no row is still the list's — it is
/// handled and sends no act.
#[rstest]
#[case::enter("Enter")]
#[case::enqueue("a")]
#[case::open("ArrowRight")]
#[case::close("ArrowLeft")]
fn a_row_key_without_a_row_sends_nothing(#[case] key: &'static str) {
    let (outcome, sent) = routed(key, false);
    assert_eq!(
        outcome,
        Some(KeyOutcome::Handled),
        "the map left a row key to the router"
    );
    assert_eq!(sent, None, "a row key over no row sent an act");
}

/// Contract (design D4, D7): a key the map does not name falls through to the
/// core and sends no act.
#[test]
fn a_key_the_map_does_not_name_falls_through() {
    let (outcome, sent) = routed("x", true);
    assert_eq!(outcome, None, "the map claimed a key it does not name");
    assert_eq!(sent, None, "a key the map does not name sent an act");
}

/// The row width the fixture's grid fits its tiles into, in logical pixels: two
/// 192 px tiles with the 16 px gap between them.
const ROW_WIDTH: f32 = 400.0;

/// The height one tile row paints at, in logical pixels (design D9): the 192 px
/// tile's 2:3 video art, the 36 px title band under it, and the 16 px gap below
/// it.
const TILE_ROW_HEIGHT: f32 = 340.0;

/// The viewport the fixture's Thumbnails list measured, in logical pixels: tall
/// enough that a tile-row step stays inside the list's range.
const VIEWPORT_HEIGHT: f32 = 300.0;

/// One video tile keyed `key`, its art still loading, so its box takes the 2:3
/// video shape design D9 gives it.
fn tile(key: &str) -> GuiListRowFrame {
    let mut frame = row_frame();
    frame.key = GuiRowKey::new(key);
    frame.cells.title = key.to_owned();
    frame.art = Some(GuiRowThumbFrame::Loading(GuiRowMediaKind::Video));
    frame
}

/// The fixture's Thumbnails list: four video tiles, which [`ROW_WIDTH`] fits
/// two to a tile row. The first tile is the row the pointer marks.
fn thumbnails_section() -> GuiLibrarySection {
    let mut section = section(false);
    section.list.header.layout = Some(GuiListLayout::Thumbnails);
    section.list.rows = Arc::from([tile(ROW), tile("row-2"), tile("row-3"), tile("row-4")]);
    section
}

/// The props the Thumbnails fixture's mounted scope takes: the core link's
/// sender, the cells the routed key writes its answer and the list's offset
/// into, and the key to route.
#[derive(Clone)]
struct RouteProps {
    tx: mpsc::Sender<CoreInput>,
    outcome: Rc<Cell<Option<KeyOutcome>>>,
    top: Rc<Cell<f32>>,
    key: &'static str,
}

/// Route one key over the fixture's Thumbnails list, published and measured the
/// way the view publishes it, and report the map's outcome, the act the core
/// link received, and the list's scroll offset afterwards.
fn routed_thumbnails(key: &'static str) -> (Option<KeyOutcome>, Option<GuiListAct>, f32) {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let outcome: Rc<Cell<Option<KeyOutcome>>> = Rc::new(Cell::new(None));
    let top: Rc<Cell<f32>> = Rc::new(Cell::new(0.0));
    let props = RouteProps {
        tx,
        outcome: Rc::clone(&outcome),
        top: Rc::clone(&top),
        key,
    };
    let mut vdom = VirtualDom::new_with_props(
        |props: RouteProps| {
            let RouteProps {
                tx,
                outcome,
                top,
                key,
            } = props;
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let section = thumbnails_section();
            let id = section.list.id.clone();
            let rows = library_rows(&section.list, "", ROW_WIDTH);
            let layout = RowLayout::new(&rows, library_heights(&section.list));
            states.publish_painted(
                &id,
                PaintedLayout {
                    layout: layout.clone(),
                    keys: None,
                    open: None,
                    parents: None,
                },
            );
            states.measure(&id, &rows, &layout, None, ROW_WIDTH, VIEWPORT_HEIGHT);
            outcome.set(route_library_list_key(
                &dom(key),
                &pointer(true),
                Some(&section),
                &states,
                &link,
                false,
            ));
            top.set(states.scroll(&id).scroll_top);
            rsx! {}
        },
        props,
    );
    vdom.rebuild_in_place();
    (outcome.get(), sent_act(&rx), top.get())
}

/// Contract (gui-library-first-layout design D9, task 6.3): Down over a
/// Thumbnails list steps by the display row at the top edge, which is a whole
/// tile row — the tile row's height, not one 56 px item row — and sends no act,
/// so the Hero does not change.
#[test]
fn a_down_key_scrolls_a_thumbnails_list_by_one_tile_row() {
    let (outcome, sent, top) = routed_thumbnails("ArrowDown");

    assert_eq!(
        outcome,
        Some(KeyOutcome::Handled),
        "the map left the movement key to the router"
    );
    assert_eq!(
        sent, None,
        "a movement key over a Thumbnails list sent an act"
    );
    assert!(
        (top - TILE_ROW_HEIGHT).abs() < 0.01,
        "Down scrolled to {top} px, not one {TILE_ROW_HEIGHT} px tile row"
    );
}

/// Contract (gui-library-first-layout design D9, task 6.3): Right over a
/// Thumbnails tile does nothing — no Toggle act, no open or close — and the key
/// is unconsumed, so it falls through to the router instead of being swallowed
/// as a handled no-op.
#[test]
fn a_right_key_over_thumbnails_sends_no_act_and_is_unconsumed() {
    let (outcome, sent, top) = routed_thumbnails("ArrowRight");

    assert_eq!(
        outcome, None,
        "the map claimed a Thumbnails list's Right key"
    );
    assert_eq!(sent, None, "Right over a Thumbnails tile sent an act");
    assert_eq!(top, 0.0, "Right over a Thumbnails list scrolled it");
}
