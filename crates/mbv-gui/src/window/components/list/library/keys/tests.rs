//! Headless tests of LIBRARY LIST's key map (design D4, D7): the acts a row
//! key raises through the core link, and the keys the map leaves to the
//! router. The scroll offset, the `/` filter, and the tree's open fact are the
//! window's list state and the level's own writes, so no test paints a list,
//! opens a window, or waits.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc;

use dioxus_native::prelude::*;
use rstest::rstest;

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowRole,
};
use crate::bridge::intent::GuiListAct;
use crate::bridge::keys::{DomKey, DomModifiers};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::input::KeyOutcome;
use crate::window::list_states::ListStates;
use crate::window::pointer_target::{PointerList, PointerTarget};

use super::route_library_list_key;

/// The list the fixture paints.
const LIST: &str = "library-list";

/// The one row the fixture's list holds.
const ROW: &str = "row-1";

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
                expand_all: false,
                collapse_all: false,
            }),
            rows: rows.into(),
            letters: None,
            notice: None,
        },
        hero: None,
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        location: Vec::new(),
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
            ));
            rsx! {}
        },
        (tx, Rc::clone(&outcome), key, with_row),
    );
    vdom.rebuild_in_place();
    (outcome.get(), sent_act(&rx))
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
