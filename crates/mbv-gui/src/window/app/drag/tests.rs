//! Headless tests of the window root's list drag (`gui-native-drag-and-drop`
//! design D7): the cursor a started drag shows over the target under the
//! pointer. The render itself is the root's, which no test opens; the choice is
//! a pure function, so the table covers it directly.

use rstest::rstest;

use super::{cursor, cursor_style};
use crate::window::components::list_drag::DragKind;

/// Contract (design D7): a started `Reorder` drag shows `grabbing` over its
/// own list's target, a started `Enqueue` drag shows `copy` over the Queue, a
/// pointer that names no target shows `no-drop`, and a drag that has not
/// started shows no cursor at all.
#[rstest]
#[case::no_started_drag(false, None, false, None)]
#[case::reorder_over_its_own_target(true, Some(DragKind::Reorder), true, Some("grabbing"))]
#[case::enqueue_over_the_queue(true, Some(DragKind::Enqueue), true, Some("copy"))]
#[case::no_target(true, Some(DragKind::Reorder), false, Some("no-drop"))]
fn the_cursor_names_the_target_of_the_started_drag(
    #[case] started: bool,
    #[case] kind: Option<DragKind>,
    #[case] over_target: bool,
    #[case] expected: Option<&'static str>,
) {
    let style = expected.map_or_else(String::new, |value| format!("cursor: {value};"));

    assert_eq!(cursor(started, kind, over_target), expected);
    assert_eq!(
        cursor_style(started, kind, over_target),
        style,
        "the root's inline style carries the drag's cursor, and no declaration otherwise"
    );
}
