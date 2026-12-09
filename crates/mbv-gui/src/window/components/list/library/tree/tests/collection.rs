//! Headless tests of TREE's collection rows (`tree-accordion-library-roots`
//! design D5): the artist roots one depth under a collection stay the roots of
//! their own group, a filter keeps every collection it matches through, and a
//! closed collection paints no letter heading. The frames are the walk's own
//! input, so no test paints a list, opens a window, or waits.

use crate::bridge::frame::list::{GuiListFrame, GuiRowKey, GuiRowRole};
use crate::window::components::list::row::WellEdge;
use crate::window::list_states::ListState;

use super::super::TreeExtra;
use super::super::paint::{TreePaint, painted};
use super::{key, painted_siblings, painted_wells, role_row, tree_frame};

/// A Music destination's tree (`tree-accordion-library-roots` design D5): two
/// collections, each over one letter heading, one artist root, that artist's
/// album, and the album's two tracks.
fn collection_frame() -> GuiListFrame {
    tree_frame(vec![
        role_row("Jazz", GuiRowRole::Collection, 0, true),
        role_row("A", GuiRowRole::Heading, 1, false),
        role_row("Alice", GuiRowRole::Root, 1, true),
        role_row("Blue", GuiRowRole::Branch, 2, true),
        role_row("Blue 1", GuiRowRole::Leaf, 3, false),
        role_row("Blue 2", GuiRowRole::Leaf, 3, false),
        role_row("Soul", GuiRowRole::Collection, 0, true),
        role_row("B", GuiRowRole::Heading, 1, false),
        role_row("Bob", GuiRowRole::Root, 1, true),
        role_row("Gold", GuiRowRole::Branch, 2, true),
        role_row("Gold 1", GuiRowRole::Leaf, 3, false),
    ])
}

/// The painted rows' titles, in paint order.
fn painted_titles(paint: &TreePaint) -> Vec<String> {
    paint
        .rows
        .iter()
        .map(|row| row.cells.title.clone())
        .collect()
}

/// The extra facts of the painted row `key`.
fn painted_extra(paint: &TreePaint, key: &GuiRowKey) -> TreeExtra {
    paint
        .rows
        .iter()
        .find(|row| &row.key == key)
        .map(|row| row.extra.clone())
        .expect("the tree paints the row")
}

/// Contract (design D5, spec "The artist rows of an open Music collection SHALL
/// be the roots"): the tree's facts key by role and not by depth, so the artist
/// rows under an open collection are the roots of their own group — their album
/// takes the first swatch and their tracks paint one well — while the collection
/// row above them carries neither fact.
#[test]
fn a_collections_artist_roots_get_the_root_group_and_tray() {
    let state = ListState {
        open: vec![key("Jazz"), key("Alice"), key("Blue")],
        ..ListState::default()
    };
    let paint = painted(&collection_frame(), &state);
    assert_eq!(
        painted_siblings(&paint),
        vec![("Blue".to_owned(), 0)],
        "the artist under an open collection did not restart its group's swatches"
    );
    assert_eq!(
        painted_extra(&paint, &key("Jazz")),
        TreeExtra::None,
        "the collection row carried a swatch or a well"
    );
    assert_eq!(
        painted_wells(&paint),
        vec![WellEdge::First, WellEdge::Last],
        "the artist's tracks painted no well of their own"
    );
}

/// Contract (design D5, spec "A filter match under a closed collection opens
/// it"): the filter keeps every collection it matches through, so a match under
/// a collection the user never opened still paints.
#[test]
fn a_filter_match_under_a_closed_collection_opens_it() {
    let state = ListState {
        filter: "Blue 2".to_owned(),
        ..ListState::default()
    };
    let paint = painted(&collection_frame(), &state);
    assert_eq!(
        paint.open.get(&key("Jazz")),
        Some(&true),
        "the filter left the closed collection shut"
    );
    assert!(
        painted_titles(&paint).contains(&"Blue 2".to_owned()),
        "the matching track did not paint under its collection"
    );
}

/// Contract (design D5): a collection row drops a pending letter heading, so the
/// last letter of a closed collection never paints above the next collection
/// row.
#[test]
fn closed_collections_paint_no_letter_heading() {
    let paint = painted(&collection_frame(), &ListState::default());
    assert_eq!(
        painted_titles(&paint),
        vec!["Jazz".to_owned(), "Soul".to_owned()],
        "a closed collection's letter heading painted above the next collection row"
    );
}
