//! The mark range rules: one owner of the plain press, the toggle, the
//! extension, the box, and the refresh.

use mbv_surfaces::list::MarkRange;

/// The five rows a list paints, in paint order.
fn order() -> [u8; 5] {
    [1, 2, 3, 4, 5]
}

/// A range with no marks.
fn range() -> MarkRange<u8> {
    MarkRange::new()
}

/// A range a plain press on row 3 left.
fn pressed() -> MarkRange<u8> {
    let mut range = range();
    range.select(&3);
    range
}

/// A range the Ctrl presses on rows 1 and 4 left, anchored at row 4.
fn toggled() -> MarkRange<u8> {
    let mut range = range();
    range.toggle(&1, &order());
    range.toggle(&4, &order());
    range
}

/// A range a drag box over rows 2 and 4 left, anchored at row 2.
fn boxed() -> MarkRange<u8> {
    let mut range = range();
    range.set(&[4, 2, 9], &order());
    range
}

#[test]
fn a_plain_press_clears_the_marks_and_anchors_the_row_it_names() {
    let mut range = toggled();
    range.select(&3);
    assert!(range.is_empty());
    assert_eq!(range.anchor(), Some(&3));
}

#[test]
fn a_toggle_marks_the_row_it_names_and_anchors_it() {
    let mut range = range();
    range.toggle(&4, &order());
    assert_eq!(range.marks(), [4]);
    assert_eq!(range.anchor(), Some(&4));
}

#[test]
fn a_toggle_unmarks_the_row_it_names() {
    let mut range = boxed();
    range.toggle(&4, &order());
    assert_eq!(range.marks(), [2]);
}

#[test]
fn a_toggle_ignores_a_row_the_list_does_not_paint() {
    let mut range = pressed();
    range.toggle(&9, &order());
    assert!(range.is_empty());
    assert_eq!(range.anchor(), Some(&3));
}

#[test]
fn the_toggle_that_empties_the_marks_clears_the_anchor() {
    let mut range = toggled();
    range.toggle(&1, &order());
    range.toggle(&4, &order());
    assert_eq!(range.anchor(), None);
}

#[test]
fn an_extension_keeps_the_frozen_rows_in_display_order() {
    let mut range = toggled();
    range.extend_to(&2, &order(), None);
    assert_eq!(range.marks(), [1, 2, 3, 4]);
}

#[test]
fn an_extension_from_a_vanished_anchor_restarts_at_the_row_it_names() {
    let mut range = pressed();
    range.retain(&[1, 2, 4, 5], None);
    range.extend_to(&2, &order(), None);
    assert_eq!(range.marks(), [2]);
    assert_eq!(range.anchor(), Some(&2));
}

#[test]
fn an_extension_without_an_anchor_starts_at_the_fallback_row() {
    let mut range = range();
    range.extend_to(&4, &order(), Some(&2));
    assert_eq!(range.marks(), [2, 3, 4]);
    assert_eq!(range.anchor(), Some(&2));
}

#[test]
fn a_box_replaces_the_marks_with_the_rows_it_names_in_display_order() {
    let mut range = toggled();
    range.set(&[4, 2, 9], &order());
    assert_eq!(range.marks(), [2, 4]);
    assert_eq!(range.anchor(), Some(&2));
}

#[test]
fn a_refresh_drops_the_marks_and_the_anchor_the_list_no_longer_paints() {
    let mut range = toggled();
    range.retain(&[1, 2, 3], None);
    assert_eq!(range.marks(), [1]);
    assert_eq!(range.anchor(), None);
}

#[test]
fn a_refresh_reanchors_the_anchor_the_list_no_longer_paints() {
    let mut range = toggled();
    range.retain(&[1, 2, 3], Some(&1));
    assert_eq!(range.anchor(), Some(&1));
}
