//! The list drag's resolution (design D5, D6): the position a pointer names, the
//! hysteresis that holds it steady, the positions a reorder changes nothing at,
//! and the row an `Onto` pointer names. Each is a pure function over plain data,
//! so a test builds the boxes, calls once, and asserts the anchor.

use rstest::rstest;

use super::{ListBox, RowBox, between, is_no_op, onto};
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiRowAnchor;
use crate::window::components::gesture::DragPoint;

/// One 40 px row, its top edge at `top` and its own key as its drop key.
fn row(key: &str, top: f32) -> RowBox {
    let key = GuiRowKey::new(key);
    RowBox::new(key.clone(), top, 40.0, Some(key))
}

/// Three rows of equal height, in paint order: `a` on top, then `b`, then `c`.
fn boxes() -> Vec<RowBox> {
    vec![row("a", 0.0), row("b", 40.0), row("c", 80.0)]
}

/// Contract (task 6.1): a pointer whose nearest edge beats the shown position's
/// edge by 6 px or less keeps the shown position, and a pointer past that moves
/// there (design D5), so a pointer that rests on a boundary shows one steady
/// position.
#[rstest]
#[case::holds(61.0, GuiRowAnchor::Before(GuiRowKey::new("b")))]
#[case::switches(66.0, GuiRowAnchor::Before(GuiRowKey::new("c")))]
fn the_position_holds_until_another_edge_is_nearer_by_more_than_the_hysteresis(
    #[case] content_y: f32,
    #[case] expected: GuiRowAnchor,
) {
    let shown = GuiRowAnchor::Before(GuiRowKey::new("b"));

    let anchor = between(&boxes(), Some(&shown), content_y);

    assert_eq!(anchor, expected);
}

/// Contract (task 6.1): a point below the last row names the last row's end
/// (design D5), so a drop past the bottom of the rows lands after every row.
#[test]
fn a_point_below_the_last_row_names_the_last_rows_end() {
    let anchor = between(&boxes(), None, 500.0);

    assert_eq!(anchor, GuiRowAnchor::After(GuiRowKey::new("c")));
}

/// Contract (task 6.1): an empty list has one position, the list's end (design
/// D5), so the whole scroller of an empty Queue is one target.
#[test]
fn an_empty_list_has_one_position() {
    let anchor = between(&[], None, 10.0);

    assert_eq!(anchor, GuiRowAnchor::End);
}

/// Contract (task 6.1): a one-row reorder changes nothing on either edge of its
/// own row — above it and below it — and does change the order above another row
/// (design D6), so exactly those two positions show nothing.
#[rstest]
#[case::above_itself(GuiRowAnchor::Before(GuiRowKey::new("b")), true)]
#[case::below_itself(GuiRowAnchor::Before(GuiRowKey::new("c")), true)]
#[case::above_the_first_row(GuiRowAnchor::Before(GuiRowKey::new("a")), false)]
fn a_one_row_run_has_no_op_positions_on_both_of_its_edges(
    #[case] anchor: GuiRowAnchor,
    #[case] expected: bool,
) {
    let carried = vec![GuiRowKey::new("b")];

    assert_eq!(is_no_op(&boxes(), &carried, &anchor), expected);
}

/// Contract (task 6.1): a marked set that is not one contiguous run has no no-op
/// position, because every drop gathers it (design D6), so a split set shows its
/// position wherever the pointer is.
#[rstest]
#[case::between_the_marked_rows(GuiRowAnchor::Before(GuiRowKey::new("b")))]
#[case::below_the_last_marked(GuiRowAnchor::Before(GuiRowKey::new("c")))]
fn a_split_marked_set_has_no_no_op_position(#[case] anchor: GuiRowAnchor) {
    let carried = vec![GuiRowKey::new("a"), GuiRowKey::new("c")];

    assert!(!is_no_op(&boxes(), &carried, &anchor));
}

/// Contract (task 6.1): an `Onto` pointer names the row under it, and that row's
/// drop key — the group it stands for — and a row that takes no drop names
/// nothing (design D5), so a stream row inside a group is no target.
#[test]
fn an_onto_pointer_names_the_row_under_it_and_nothing_over_a_stream_row() {
    let rows = vec![
        RowBox::new(
            GuiRowKey::new("group"),
            0.0,
            40.0,
            Some(GuiRowKey::new("group")),
        ),
        RowBox::new(GuiRowKey::new("stream"), 40.0, 40.0, None),
    ];

    assert_eq!(onto(&rows, 10.0), Some(GuiRowKey::new("group")));
    assert_eq!(onto(&rows, 50.0), None);
}

/// Contract (design D4): a box the shell has not measured contains no point,
/// so an unmeasured list is no target and a release there cancels rather than
/// dropping at a position no row backs. A measured box holds its own points.
#[test]
fn an_unmeasured_box_contains_no_point() {
    let unmeasured = ListBox::default();
    assert!(
        !unmeasured.contains(DragPoint { x: 0.0, y: 0.0 })
            && !unmeasured.contains(DragPoint { x: 200.0, y: 200.0 }),
        "an unmeasured box holds no point, not every point"
    );

    let measured = ListBox::new(10.0, 20.0, 100.0, 50.0);
    assert!(
        measured.contains(DragPoint { x: 60.0, y: 45.0 }),
        "a measured box holds a point inside it"
    );
    assert!(
        !measured.contains(DragPoint { x: 60.0, y: 75.0 }),
        "and no point below it"
    );
}
