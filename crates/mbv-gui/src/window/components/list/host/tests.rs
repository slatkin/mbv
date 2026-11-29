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
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListId, GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::window::components::list::host::RowHandlers;
use crate::window::components::list::{ListRow, ListSink, RowState};

use super::branch::facts_line;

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

/// The row's acts, sent to the test's channel.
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

/// The next intent the row sent, if any.
fn sent(rx: &mpsc::Receiver<GuiListIntent>) -> Option<GuiListIntent> {
    rx.try_recv().ok()
}

/// An album row's cells: the subtitle the fixture paints, and the track total's
/// count, plain word, and time segments, which touch in the frame.
fn facts_cells(subtitle: Option<&str>) -> GuiRowCellsFrame {
    GuiRowCellsFrame {
        number: None,
        title: "Kid A".to_owned(),
        subtitle: subtitle.map(str::to_owned),
        facts: vec![
            GuiMetaSegmentFrame {
                text: "13".to_owned(),
                kind: GuiMetaKindFrame::Count,
            },
            GuiMetaSegmentFrame {
                text: " tracks".to_owned(),
                kind: GuiMetaKindFrame::Plain,
            },
            GuiMetaSegmentFrame {
                text: "44:25".to_owned(),
                kind: GuiMetaKindFrame::Time,
            },
        ],
        trailing: None,
    }
}

/// Contract (design D5): the branch row's facts line paints the subtitle, and
/// the typed facts only while the row is open, joined with ` · `; the count and
/// time segments touch, so they take the separator too.
#[rstest]
#[case(Some("1984"), false, "1984")]
#[case(Some("1984"), true, "1984 · 13 tracks · 44:25")]
#[case(None, true, "13 tracks · 44:25")]
#[case(None, false, "")]
fn the_facts_line_joins_the_subtitle_and_the_open_facts(
    #[case] subtitle: Option<&str>,
    #[case] open: bool,
    #[case] expected: &str,
) {
    assert_eq!(facts_line(&facts_cells(subtitle), open), expected);
}

/// Contract (task 13.27): a right-press on a row picks that row and then asks
/// for its menu, both keyed by the row's own identity, so the core opens the
/// menu of the row the user pressed.
#[test]
fn a_context_press_on_a_row_picks_it_then_asks_for_its_menu() {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |tx: mpsc::Sender<GuiListIntent>| {
            let handlers = row_handlers(&tx);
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
