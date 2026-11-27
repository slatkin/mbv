//! Tests of the Library Search results' neutral list frame
//! (`gui-component-architecture` design D6, task 2.11): the inline results
//! become one flat `GuiListFrame`, with a `Leaf` row per found item and the one
//! notice the query's state paints. The tests read the frame the projection
//! mints from `App` data, so they guard the mapping and not a hand-built frame.

use super::*;
use crate::bridge::frame::library::GuiSearchFrame;
use crate::bridge::frame::list::{GuiListFrame, GuiListNoticeKind, GuiListShape, GuiRowRole};

/// The results' neutral list frame over `core`'s projection, as the window's
/// Search section carries it.
fn list_frame(core: &GuiCore) -> GuiListFrame {
    GuiSearchFrame::from_projection(projected(core)).list_frame()
}

/// A found row (design D6): a flat `Leaf` at depth zero, keyed by the Emby item
/// id the activate command names, whose title and subtitle paint the two
/// labels and which carries no art, no play state, and no hover control.
#[test]
fn a_result_paints_a_leaf_row_with_its_two_labels() {
    let core = landed_app(
        "blue",
        vec![
            searchable("m-1", "Blue Train", "Movie"),
            searchable("a-1", "Blue Album", "MusicAlbum"),
        ],
    );

    let frame = list_frame(&core);

    assert_eq!(frame.shape, GuiListShape::Flat);
    let keys: Vec<&str> = frame.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["m-1", "a-1"], "the rows keep the provider's order");
    let result = &frame.rows[0];
    assert_eq!(result.role, GuiRowRole::Leaf);
    assert_eq!(result.depth, 0);
    assert_eq!(result.cells.title, "Blue Train");
    assert_eq!(result.cells.subtitle.as_deref(), Some("Movie"));
    assert_eq!(result.cells.trailing, None);
    assert_eq!(result.art, None, "a result row paints no art");
    assert_eq!(result.play, None, "a result carries no play state");
    assert!(!result.expandable);
    assert_eq!(result.hover_actions.actions, Vec::new());
}

/// A query that landed holding no row paints the empty line, in place of the
/// rows, as the results paint it today (design D6).
#[test]
fn an_empty_result_paints_the_empty_notice() {
    let core = queried_app("blue");

    let frame = list_frame(&core);

    assert!(frame.rows.is_empty());
    let notice = frame.notice.expect("an empty result paints a line");
    assert_eq!(notice.kind, GuiListNoticeKind::Empty);
    assert_eq!(notice.text, "No results");
}
