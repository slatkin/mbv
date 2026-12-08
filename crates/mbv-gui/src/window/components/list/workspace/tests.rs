//! Headless tests of WORKSPACE's contract (`gui-component-architecture` design
//! D3, D4, D7): the table's data rows act as data rows — a press sends `Press`
//! for the row's identity, and a double-click sends `Activate` — while the
//! roles that paint no control take no press. The column grid, the playing
//! bars, and the zebra stripe are the stylesheet's and the painter's work, so
//! no test here paints a row, opens a window, or waits.

use std::rc::Rc;
use std::sync::mpsc;

use dioxus_native::prelude::dioxus_html::geometry::{
    ClientPoint, ElementPoint, PagePoint, ScreenPoint,
};
use dioxus_native::prelude::dioxus_html::input_data::{
    MouseButton, MouseButtonSet, decode_mouse_button_set,
};
use dioxus_native::prelude::*;
use rstest::rstest;

use super::fit::WorkspaceFit;
use super::source::WorkspaceCells;
use crate::bridge::frame::list::{
    GuiListId, GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::window::components::list::host::RowHandlers;
use crate::window::components::list::{ListRow, ListSink, RowState, role_takes_press};

/// The list the fixture paints.
const LIST: &str = "workspace-list";

/// The data row the fixture presses.
const ROW: &str = "episode";

/// The list instance the fixture's table names.
fn list_id() -> GuiListId {
    GuiListId::new(LIST)
}

/// The data row's key.
fn key() -> GuiRowKey {
    GuiRowKey::new(ROW)
}

/// A bare mouse press: the table's press reads only the click's modifiers, so
/// the point stands at its zero and the press names the primary button.
struct Press;

impl InteractionLocation for Press {
    fn client_coordinates(&self) -> ClientPoint {
        ClientPoint::new(0.0, 0.0)
    }

    fn screen_coordinates(&self) -> ScreenPoint {
        ScreenPoint::new(0.0, 0.0)
    }

    fn page_coordinates(&self) -> PagePoint {
        PagePoint::new(0.0, 0.0)
    }
}

impl InteractionElementOffset for Press {
    fn element_coordinates(&self) -> ElementPoint {
        ElementPoint::new(0.0, 0.0)
    }
}

impl ModifiersInteraction for Press {
    fn modifiers(&self) -> Modifiers {
        Modifiers::default()
    }
}

impl PointerInteraction for Press {
    fn trigger_button(&self) -> Option<MouseButton> {
        Some(MouseButton::Primary)
    }

    fn held_buttons(&self) -> MouseButtonSet {
        decode_mouse_button_set(0)
    }
}

impl HasMouseData for Press {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// A press with no modifier held, as a bare click hands one to the row.
fn press() -> MouseEvent {
    MouseEvent::new(Rc::new(MouseData::new(Press)), true)
}

/// The table's data row: one leaf of the body's table.
fn data_row() -> ListRow<GuiRowKey, WorkspaceCells> {
    ListRow::from_frame(
        GuiListRowFrame {
            key: key(),
            role: GuiRowRole::Leaf,
            depth: 0,
            cells: GuiRowCellsFrame {
                number: Some("1".to_owned()),
                title: "Pilot".to_owned(),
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
        },
        WorkspaceCells::new(WorkspaceFit::Whole),
    )
}

/// The row's three acts, sent to the test's channel.
fn row_handlers(tx: &mpsc::Sender<GuiListIntent>) -> RowHandlers {
    let tx = tx.clone();
    let sink = ListSink::new(
        list_id(),
        Callback::new(move |intent: GuiListIntent| {
            tx.send(intent).expect("the test's channel is alive");
        }),
        Callback::new(|key: GuiRowKey| key),
    );
    RowHandlers::new(&data_row(), RowState::default(), &sink.sender())
}

/// The one intent the row sent, if any.
fn sent(rx: &mpsc::Receiver<GuiListIntent>) -> Option<GuiListIntent> {
    rx.try_recv().ok()
}

/// Contract (task 13.32): a heading row and a spacer take no press, so the
/// table's section headings are not press targets; a data row takes one.
#[rstest]
#[case::heading(GuiRowRole::Heading, false)]
#[case::spacer(GuiRowRole::Spacer, false)]
#[case::field(GuiRowRole::Field, false)]
#[case::data(GuiRowRole::Leaf, true)]
fn the_row_role_decides_whether_a_row_takes_a_press(
    #[case] role: GuiRowRole,
    #[case] takes_press: bool,
) {
    assert_eq!(role_takes_press(role), takes_press);
}

/// Contract (task 2.8): the table drops the resume run first and the duration
/// next, so a narrow Hero pane keeps the number and the title (design D12).
#[rstest]
#[case::wide(320.0, WorkspaceFit::Whole)]
#[case::middle(228.0, WorkspaceFit::NoRun)]
#[case::narrow(180.0, WorkspaceFit::TitleOnly)]
fn the_measured_width_decides_which_columns_the_table_paints(
    #[case] width: f32,
    #[case] fit: WorkspaceFit,
) {
    assert_eq!(WorkspaceFit::of(width), fit);
}

/// Contract (task 13.32): a press on a data row sends `Press` for that row's
/// identity, so the core picks the row the user pressed.
#[test]
fn a_press_on_a_data_row_sends_press_for_its_row() {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |tx: mpsc::Sender<GuiListIntent>| {
            let handlers = row_handlers(&tx);
            handlers.press.call(press());
            rsx! {}
        },
        tx,
    );
    vdom.rebuild_in_place();

    assert_eq!(
        sent(&rx),
        Some(GuiListIntent::new(list_id(), GuiListAct::Press(key()))),
        "the press sent the wrong act"
    );
}

/// Contract (task 13.32): a double-click on a data row sends `Activate` for
/// that row, so the core runs the row's own destination behaviour.
#[test]
fn a_double_click_on_a_data_row_activates_it() {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |tx: mpsc::Sender<GuiListIntent>| {
            let handlers = row_handlers(&tx);
            handlers.double.call(());
            rsx! {}
        },
        tx,
    );
    vdom.rebuild_in_place();

    assert_eq!(
        sent(&rx),
        Some(GuiListIntent::new(list_id(), GuiListAct::Activate(key()))),
        "the double-click sent the wrong act"
    );
}
