//! Headless test of a Library list's painted pick (design D6, D11 of
//! `gui-component-architecture`; design D7 of `library-summary-panel`): the row
//! the list fills from the core's pick on the frame, and from the window's own
//! press where the core picks no row. The rule is one function over the frame and
//! the list state, so no test paints a list, opens a window, or waits.

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListShape, GuiRowKey,
};
use crate::window::list_states::ListState;

use super::painted_pick;

/// The row the fixture's main-list press picked.
const ROW: &str = "row-1";

/// The key of a summary panel card the fixture's destination picked.
const CARD: &str = "summary-card-1";

/// The fixture's row key.
fn row() -> GuiRowKey {
    GuiRowKey::new(ROW)
}

/// The fixture's card key.
fn card() -> GuiRowKey {
    GuiRowKey::new(CARD)
}

/// The fixture's list: a flat list that holds [`row`], and the core's pick of it
/// while `selected` names one.
fn list(selected: Option<GuiRowKey>) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("library-list"),
        shape: GuiListShape::Flat,
        selected,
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
        rows: Vec::new().into(),
        letters: None,
        notice: None,
        open_seed: None,
        reveal: None,
    }
}

/// The list state after a main-list press: the window cached the row it picked.
fn pressed() -> ListState {
    ListState {
        selected: Some(row()),
        ..ListState::default()
    }
}

/// Contract (design D6, D7 of `library-summary-panel`): the list fills the
/// core's pick on the frame, and that one pick names the panel's card while the
/// panel holds it — no row of the list, so a summary press leaves no ghost row
/// highlighted behind it. The window's own press fills only a list the core
/// picks no row of.
#[test]
fn the_frame_pick_wins_over_the_window_press() {
    let state = pressed();

    assert_eq!(
        painted_pick(&list(Some(row())), &state),
        Some(row()),
        "the list dropped the core's pick"
    );
    assert_eq!(
        painted_pick(&list(Some(card())), &state),
        Some(card()),
        "the list dropped the core's pick for the panel's card"
    );
    assert_ne!(
        painted_pick(&list(Some(card())), &state),
        Some(row()),
        "the list kept the window's press beside the panel's pick"
    );
    assert_eq!(
        painted_pick(&list(None), &state),
        Some(row()),
        "the list dropped the row its own press picked"
    );
}
