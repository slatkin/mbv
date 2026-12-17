//! Headless test of a Library list's painted pick (design D6, D11 of
//! `gui-component-architecture`; design D7 of `library-summary-panel`): the row
//! the list fills from the window's own pick, and the summary panel's pick that
//! takes the fill away from it. The rule is one function over the frame and the
//! list state, so no test paints a list, opens a window, or waits.

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListShape, GuiRowKey,
};
use crate::window::list_states::ListState;

use super::painted_pick;

/// The row the fixture's main-list press picked.
const ROW: &str = "row-1";

/// The fixture's row key.
fn row() -> GuiRowKey {
    GuiRowKey::new(ROW)
}

/// The fixture's list: a flat list the core picks no row of, so the window's
/// own pick is what it would fill.
fn list() -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("library-list"),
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
        rows: Vec::new().into(),
        letters: None,
        notice: None,
        open_seed: None,
    }
}

/// The list state after a main-list press: the window cached the row it picked.
fn pressed() -> ListState {
    ListState {
        selected: Some(row()),
        ..ListState::default()
    }
}

/// Contract (design D7 of `library-summary-panel`): the main list fills the row
/// its own press picked, and fills none while the summary panel holds a pick —
/// only the clicked surface highlights, so a summary press leaves no ghost row
/// in the list behind it.
#[test]
fn a_summary_pick_leaves_the_main_list_with_no_filled_row() {
    let state = pressed();
    let frame = list();

    assert_eq!(
        painted_pick(&frame, &state, None),
        Some(row()),
        "the main list dropped the row its own press picked"
    );
    assert_eq!(
        painted_pick(&frame, &state, Some(&row())),
        None,
        "the main list filled a row beside the summary panel's pick"
    );
}
