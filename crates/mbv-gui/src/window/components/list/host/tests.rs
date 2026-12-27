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
use crate::bridge::intent::{GuiListAct, GuiListIntent, GuiPressMode};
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

/// A right-press: the row's context act reads the click's point and its
/// modifiers, and names the secondary button.
struct RightPress;

impl InteractionLocation for RightPress {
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

impl InteractionElementOffset for RightPress {
    fn element_coordinates(&self) -> ElementPoint {
        ElementPoint::new(0.0, 0.0)
    }
}

impl ModifiersInteraction for RightPress {
    fn modifiers(&self) -> Modifiers {
        Modifiers::default()
    }
}

impl PointerInteraction for RightPress {
    fn trigger_button(&self) -> Option<MouseButton> {
        Some(MouseButton::Secondary)
    }

    fn held_buttons(&self) -> MouseButtonSet {
        decode_mouse_button_set(0)
    }
}

impl HasMouseData for RightPress {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// A right-press with no modifier held, as a bare context click hands one to
/// the row.
fn right_press() -> MouseEvent {
    MouseEvent::new(Rc::new(MouseData::new(RightPress)), true)
}

/// The pressed row: one top-level row of `role`.
fn row_of(role: GuiRowRole) -> ListRow<GuiRowKey, ()> {
    ListRow::from_frame(
        GuiListRowFrame {
            key: key(),
            role,
            depth: 0,
            cells: GuiRowCellsFrame {
                number: None,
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
            letter_group: false,
            date_added: None,
            hover_actions: GuiRowActionsFrame {
                actions: Vec::new(),
                toggle: false,
            },
        },
        (),
    )
}

/// The row's acts, sent to the test's channel.
fn row_handlers(tx: &mpsc::Sender<GuiListIntent>, role: GuiRowRole) -> RowHandlers {
    let tx = tx.clone();
    let sink = ListSink::new(
        list_id(),
        Callback::new(move |intent: GuiListIntent| {
            tx.send(intent).expect("the test's channel is alive");
        }),
        Callback::new(|key: GuiRowKey| key),
    );
    RowHandlers::new(&row_of(role), RowState::default(), &sink.sender())
}

/// The next intent the row sent, if any.
fn sent(rx: &mpsc::Receiver<GuiListIntent>) -> Option<GuiListIntent> {
    rx.try_recv().ok()
}

/// Contract (task 13.27, spec `media-list-multi-select`, "Context menu acts on
/// the whole multi-selection"): a right-press on a row picks that row in the
/// context press mode — the pick keeps a mark set that already holds the row —
/// and then asks for its menu, both keyed by the row's own identity, so the
/// core opens the menu the row the user pressed resolves.
#[test]
fn a_context_press_on_a_row_picks_it_then_asks_for_its_menu() {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |tx: mpsc::Sender<GuiListIntent>| {
            let handlers = row_handlers(&tx, GuiRowRole::Leaf);
            handlers.context.call(right_press());
            rsx! {}
        },
        tx,
    );
    vdom.rebuild_in_place();

    assert_eq!(
        sent(&rx),
        Some(GuiListIntent {
            list: list_id(),
            act: GuiListAct::Press(key()),
            press: GuiPressMode::Context,
        }),
        "the right-press did not pick the row in the context press mode"
    );
    assert_eq!(
        sent(&rx),
        Some(GuiListIntent::new(list_id(), GuiListAct::Menu(key()))),
        "the right-press asked for the wrong row's menu"
    );
    assert_eq!(sent(&rx), None, "the right-press sent an extra act");
}

/// Contract (`tree-accordion-library-roots` design D5, spec "A collection row
/// SHALL open no right-click menu"): a right-press on a collection row sends
/// nothing at all — it picks nothing and asks for no menu.
#[test]
fn a_context_press_on_a_collection_row_sends_nothing() {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |tx: mpsc::Sender<GuiListIntent>| {
            let handlers = row_handlers(&tx, GuiRowRole::Collection);
            handlers.context.call(right_press());
            rsx! {}
        },
        tx,
    );
    vdom.rebuild_in_place();

    assert_eq!(sent(&rx), None, "the collection row opened a menu");
}
