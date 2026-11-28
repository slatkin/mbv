//! Tests of the Search results' neutral frame (design D6): each inline result
//! becomes one flat `Leaf` row keyed by its Emby id, and the list's one notice
//! follows the load, the failure, then the empty landing. The fixtures build
//! the projection the frame reads, so no Service, worker, or mock transport
//! runs.

use super::*;
use crate::bridge::frame::list::GuiListNoticeKind;
use rstest::rstest;

/// One result the projection holds: an Emby item of `item_type`.
fn result(id: &str, item_type: &str) -> GuiSearchRow {
    GuiSearchRow {
        id: id.to_owned(),
        item_type: item_type.to_owned(),
        title: "Blue Train".to_owned(),
        subtitle: None,
    }
}

/// The projection a landed query holds: the rows in the provider's order and
/// no line of its own.
fn landed(rows: Vec<GuiSearchRow>) -> GuiSearchProjection {
    GuiSearchProjection {
        query: "blue".to_owned(),
        loading: false,
        failed: false,
        rows,
    }
}

/// Contract (design D6): each result is one flat `Leaf` row at depth zero,
/// keyed by the Emby id rather than a row position, so an act names the item
/// the paint showed.
#[test]
fn each_result_becomes_a_flat_leaf_row_keyed_by_its_emby_id() {
    let frame = list_frame(&landed(vec![
        result("m-1", "Movie"),
        result("s-1", "Series"),
    ]));

    let keys: Vec<&str> = frame.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        ["m-1", "s-1"],
        "the row's key is the Emby item id the activate command names"
    );
    assert!(
        frame
            .rows
            .iter()
            .all(|row| row.role == GuiRowRole::Leaf && row.depth == 0),
        "every result is a flat leaf at depth zero"
    );
}

/// Contract (design D6): the list carries one notice in the order load, then
/// failure, then empty landing, and none over a landed result holding a row.
#[rstest]
#[case::loading_over_every_other_line(
    GuiSearchProjection {
        loading: true,
        failed: true,
        ..landed(Vec::new())
    },
    Some(GuiListNoticeKind::Loading)
)]
#[case::loading_over_a_landed_row(
    GuiSearchProjection {
        loading: true,
        ..landed(vec![result("m-1", "Movie")])
    },
    Some(GuiListNoticeKind::Loading)
)]
#[case::failure_over_an_empty_landing(
    GuiSearchProjection {
        failed: true,
        ..landed(Vec::new())
    },
    Some(GuiListNoticeKind::Failed)
)]
#[case::empty_landing(landed(Vec::new()), Some(GuiListNoticeKind::Empty))]
#[case::landed_row_paints_no_line(landed(vec![result("m-1", "Movie")]), None)]
fn the_one_notice_follows_load_then_failure_then_empty(
    #[case] projection: GuiSearchProjection,
    #[case] expected: Option<GuiListNoticeKind>,
) {
    let frame = list_frame(&projection);

    assert_eq!(frame.notice.map(|notice| notice.kind), expected);
}
