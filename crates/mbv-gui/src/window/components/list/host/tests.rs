//! Headless tests of LIST BASE's row acts (`gui-component-architecture` design
//! D7, task 13.27): a right-press on a row picks that row and then asks the core
//! for its menu, both keyed by the row's own identity, so the popover names the
//! row the user pressed. The popover's anchor, the hover controls, and the
//! notice that replaces a row are the painter's and the stylesheet's work, so no
//! test here paints a row, opens a window, or waits.
//!
//! A `Heading` and a `Spacer` paint no row acts at all — the host's role match
//! builds no handlers for them — so their half of the contract has no seam to
//! press; `role_takes_press` owns that fact and its test lives with the row
//! role's contract.

use std::rc::Rc;
use std::sync::mpsc;

use dioxus_native::prelude::dioxus_html::geometry::{
    ClientPoint, ElementPoint, PagePoint, ScreenPoint,
};
use dioxus_native::prelude::dioxus_html::input_data::{
    MouseButton, MouseButtonSet, decode_mouse_button_set,
};
use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiListId, GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::window::components::list::host::RowHandlers;
use crate::window::components::list::{ListRow, ListSink, RowState};

/// The list the fixture paints.
const LIST: &str = "library-list";

/// The data row the fixture presses.
const ROW: &str = "episode";

/// The list instance the fixture's row names.
fn list_id() -> GuiListId {
    GuiListId::new(LIST)
}

/// The data row's key.
fn key() -> GuiRowKey {
    GuiRowKey::new(ROW)
}

/// A pointer press: the row's acts read the click's point and its modifiers,
/// and name the button the press carries.
struct Pointer {
    button: MouseButton,
}

impl InteractionLocation for Pointer {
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

impl InteractionElementOffset for Pointer {
    fn element_coordinates(&self) -> ElementPoint {
        ElementPoint::new(0.0, 0.0)
    }
}

impl ModifiersInteraction for Pointer {
    fn modifiers(&self) -> Modifiers {
        Modifiers::default()
    }
}

impl PointerInteraction for Pointer {
    fn trigger_button(&self) -> Option<MouseButton> {
        Some(self.button)
    }

    fn held_buttons(&self) -> MouseButtonSet {
        decode_mouse_button_set(0)
    }
}

impl HasMouseData for Pointer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// A press with `button` and no modifier held, as a bare click hands one to
/// the row.
fn press_with(button: MouseButton) -> MouseEvent {
    MouseEvent::new(Rc::new(MouseData::new(Pointer { button })), true)
}

/// A right-press with no modifier held, as a bare context click hands one to
/// the row.
fn right_press() -> MouseEvent {
    press_with(MouseButton::Secondary)
}

/// A left press with no modifier held, as a bare click hands one to the row.
fn left_press() -> MouseEvent {
    press_with(MouseButton::Primary)
}

/// The pressed row: one top-level leaf.
fn data_row() -> ListRow<GuiRowKey, ()> {
    ListRow::from_frame(
        GuiListRowFrame {
            key: key(),
            role: GuiRowRole::Leaf,
            depth: 0,
            cells: GuiRowCellsFrame {
                number: None,
                title: "Pilot".to_owned(),
                subtitle: None,
                facts: Vec::new(),
                trailing: None,
            },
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
        (),
    )
}

/// A tree parent row: one top-level row that opens to show children.
fn parent_row() -> ListRow<GuiRowKey, ()> {
    ListRow::from_frame(
        GuiListRowFrame {
            key: key(),
            role: GuiRowRole::Root,
            depth: 0,
            cells: GuiRowCellsFrame {
                number: None,
                title: "Kid A".to_owned(),
                subtitle: None,
                facts: Vec::new(),
                trailing: None,
            },
            play: None,
            playing: false,
            span: None,
            art: None,
            expandable: true,
            hover_actions: GuiRowActionsFrame {
                actions: Vec::new(),
                toggle: true,
            },
        },
        (),
    )
}

/// The window's facts about a closed tree parent.
fn closed_parent() -> RowState {
    RowState {
        open: Some(false),
        ..RowState::default()
    }
}

/// The row's acts, sent to the test's channel.
fn row_handlers(
    tx: &mpsc::Sender<GuiListIntent>,
    row: &ListRow<GuiRowKey, ()>,
    state: RowState,
) -> RowHandlers {
    let tx = tx.clone();
    let sink = ListSink::new(
        list_id(),
        Callback::new(move |intent: GuiListIntent| {
            tx.send(intent).expect("the test's channel is alive");
        }),
        Callback::new(|key: GuiRowKey| key),
    );
    RowHandlers::new(row, state, &sink.sender())
}

/// The next intent the row sent, if any.
fn sent(rx: &mpsc::Receiver<GuiListIntent>) -> Option<GuiListIntent> {
    rx.try_recv().ok()
}

/// Every intent a closed tree parent's `act` sends, in order.
fn parent_acts(act: fn(&RowHandlers)) -> Vec<GuiListIntent> {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |(tx, act): (mpsc::Sender<GuiListIntent>, fn(&RowHandlers))| {
            let handlers = row_handlers(&tx, &parent_row(), closed_parent());
            act(&handlers);
            rsx! {}
        },
        (tx, act),
    );
    vdom.rebuild_in_place();
    rx.try_iter().collect()
}

/// Contract (task 13.27): a right-press on a row picks that row and then asks
/// for its menu, both keyed by the row's own identity, so the core opens the
/// menu of the row the user pressed.
#[test]
fn a_context_press_on_a_row_picks_it_then_asks_for_its_menu() {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |tx: mpsc::Sender<GuiListIntent>| {
            let handlers = row_handlers(&tx, &data_row(), RowState::default());
            handlers.context.call(right_press());
            rsx! {}
        },
        tx,
    );
    vdom.rebuild_in_place();

    assert_eq!(
        sent(&rx),
        Some(GuiListIntent::new(list_id(), GuiListAct::Press(key()))),
        "the right-press did not pick the row"
    );
    assert_eq!(
        sent(&rx),
        Some(GuiListIntent::new(list_id(), GuiListAct::Menu(key()))),
        "the right-press asked for the wrong row's menu"
    );
    assert_eq!(sent(&rx), None, "the right-press sent an extra act");
}

/// Contract (design D7): a tree parent's press picks it and then toggles it, so
/// one click opens a closed parent and the Hero follows the pressed row.
#[test]
fn a_press_on_a_tree_parent_picks_it_then_toggles_it() {
    let acts = parent_acts(|handlers| {
        handlers.press.call(left_press());
    });
    assert_eq!(
        acts,
        vec![
            GuiListIntent::new(list_id(), GuiListAct::Press(key())),
            GuiListIntent::new(list_id(), GuiListAct::Toggle(key(), true)),
        ],
        "the press did not pick and open the tree parent"
    );
}

/// Contract (design D7): a tree parent's press owns the toggle, so its
/// double-click sends nothing and a double click cannot flip it twice.
#[test]
fn a_double_click_on_a_tree_parent_sends_nothing() {
    let acts = parent_acts(|handlers| {
        handlers.double.call(());
    });
    assert_eq!(acts, Vec::new(), "the double-click sent an act");
}
