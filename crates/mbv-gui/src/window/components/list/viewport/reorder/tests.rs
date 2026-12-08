//! Headless tests of the LIST BASE reorder drop (`gui-component-architecture`
//! design D9): a drop resolves to the anchor row and the side it lands on, and
//! the act it sends names the dragged row and the anchor row by key, never by
//! position. The ghost card, the insertion line, and the active fill are the
//! stylesheet's work, so no test here paints a row, opens a window, or waits.

use rstest::rstest;

use super::drop_at;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::{GuiListAct, GuiRowAnchor};
use crate::window::components::list_drag::resolve::RowBox;

/// One row's box, `height` tall, starting at `top`, naming its own key for a
/// drop on the row: the table a `Between` target resolves against.
fn row_box(key: &str, top: f32, height: f32) -> RowBox {
    let key = GuiRowKey::new(key);
    RowBox::new(key.clone(), top, height, Some(key))
}

/// Three rows of equal height, in paint order: `a` on top, then `b`, then `c`.
fn boxes() -> Vec<RowBox> {
    vec![
        row_box("a", 0.0, 40.0),
        row_box("b", 40.0, 40.0),
        row_box("c", 80.0, 40.0),
    ]
}

/// Contract (task 13.28): a drop over a row sends `Reorder` with the dragged
/// row's key and the anchor row's key on the side the pointer's half names, so
/// the core moves the rows the user meant and not the positions they saw.
#[rstest]
#[case::upper_half(50.0, GuiRowAnchor::Before(GuiRowKey::new("b")))]
#[case::lower_half(70.0, GuiRowAnchor::After(GuiRowKey::new("b")))]
fn a_drop_sends_the_dragged_row_and_the_anchor_row(
    #[case] content_y: f32,
    #[case] anchor: GuiRowAnchor,
) {
    let dragged = GuiRowKey::new("dragged");
    let rows = boxes();

    let act = drop_at(&rows, content_y).map(|drop| drop.act(&dragged));

    assert_eq!(act, Some(GuiListAct::Reorder(vec![dragged], anchor)));
}

/// Contract (task 13.28): a drop that names no row sends nothing, so a release
/// outside the list's rows never reorders a list it cannot address.
#[test]
fn a_drop_that_names_no_row_sends_nothing() {
    let dragged = GuiRowKey::new("dragged");

    let act = drop_at(&[], 10.0).map(|drop| drop.act(&dragged));

    assert_eq!(act, None);
}
