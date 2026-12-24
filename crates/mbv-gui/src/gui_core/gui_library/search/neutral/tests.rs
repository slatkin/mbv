//! Tests of the Search results' neutral frame (design D6 of
//! `gui-component-architecture`, change `expand-global-search-services` design
//! D2): each Service's hits paint under their own heading, a `Spacer` separates
//! two Groups, a Service holding no hit paints no heading, and the list's one
//! notice follows the load, the failure, then the empty landing. The fixtures
//! build the projection the frame reads, so no Service, worker, or mock
//! transport runs.

use super::super::GuiSearchGroup;
use super::*;
use crate::bridge::frame::list::GuiListNoticeKind;
use mbv_ui_model::context_menu::FindInLibraryRequest;
use rstest::rstest;

/// One hit keyed by its own key, landing on the Emby item that key names.
fn hit(key: &str) -> GlobalSearchHit {
    GlobalSearchHit {
        key: key.to_owned(),
        title: "Blue Train".to_owned(),
        subtitle: String::new(),
        target: FindInLibraryRequest::Emby {
            item_id: key.to_owned(),
            item_type: "Movie".to_owned(),
        },
        menu_item: None,
    }
}

/// One Service's Group of hits, in the Service's own order.
fn group(service: SearchService, keys: &[&str]) -> GuiSearchGroup {
    GuiSearchGroup {
        service,
        rows: keys.iter().map(|key| hit(key)).collect(),
    }
}

/// The projection a landed query holds: the Groups in the canonical order and
/// no line of its own.
fn landed(groups: Vec<GuiSearchGroup>) -> GuiSearchProjection {
    GuiSearchProjection {
        query: "blue".to_owned(),
        groups,
        loading: false,
        failed: false,
    }
}

/// Each row's role and key, in paint order.
fn painted(frame: &GuiListFrame) -> Vec<(GuiRowRole, &str)> {
    frame
        .rows
        .iter()
        .map(|row| (row.role, row.key.as_str()))
        .collect()
}

/// Contract (design D2): each Service's hits paint under their own `Heading`,
/// with a `Spacer` between two Groups and none before the first, and every hit
/// is a flat `Leaf` keyed by its own key rather than a row position.
#[test]
fn each_service_group_paints_a_heading_then_its_hits() {
    let frame = list_frame(
        &landed(vec![
            group(SearchService::Emby, &["emby:m-1", "emby:s-1"]),
            group(SearchService::Feeds, &["feed:sub:news"]),
        ]),
        None,
    );

    assert_eq!(
        painted(&frame),
        [
            (GuiRowRole::Heading, "heading:emby"),
            (GuiRowRole::Leaf, "emby:m-1"),
            (GuiRowRole::Leaf, "emby:s-1"),
            (GuiRowRole::Spacer, "spacer:feeds"),
            (GuiRowRole::Heading, "heading:feeds"),
            (GuiRowRole::Leaf, "feed:sub:news"),
        ]
    );
    assert!(
        frame.rows.iter().all(|row| row.depth == 0),
        "the results are one flat list at depth zero"
    );
    assert!(
        !frame
            .rows
            .iter()
            .any(|row| row.role == GuiRowRole::Heading && row.expandable),
        "a Group heading is structural, so it opens nothing"
    );
}

/// Contract (design D2): a heading paints its Service's own user-facing name,
/// and `Feeds` is never `RSS`.
#[test]
fn a_heading_paints_the_services_display_name() {
    let frame = list_frame(
        &landed(vec![group(SearchService::Feeds, &["feed:sub:news"])]),
        None,
    );

    assert_eq!(frame.rows[0].cells.title, "Feeds");
}

/// Contract (design D2): a Service that found no hit paints no heading, so a
/// heading never stands over an empty Group.
#[test]
fn a_service_holding_no_hit_paints_no_heading() {
    let frame = list_frame(
        &landed(vec![group(SearchService::Subsonic, &["sub:album:f:1"])]),
        None,
    );

    assert_eq!(
        painted(&frame),
        [
            (GuiRowRole::Heading, "heading:subsonic"),
            (GuiRowRole::Leaf, "sub:album:f:1"),
        ],
        "the Group that answered alone paints, and no Spacer precedes it"
    );
}

/// Contract (design D6): the list carries one notice in the order load, then
/// failure, then empty landing, and none over a landing that holds a Group.
#[rstest]
#[case::loading_over_every_other_line(
    GuiSearchProjection {
        loading: true,
        failed: true,
        ..landed(Vec::new())
    },
    Some(GuiListNoticeKind::Loading)
)]
#[case::loading_only_while_no_hit_landed(
    GuiSearchProjection {
        loading: true,
        ..landed(Vec::new())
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
#[case::landed_group_paints_no_line(
    landed(vec![group(SearchService::Emby, &["emby:m-1"])]),
    None
)]
fn the_one_notice_follows_load_then_failure_then_empty(
    #[case] projection: GuiSearchProjection,
    #[case] expected: Option<GuiListNoticeKind>,
) {
    let frame = list_frame(&projection, None);

    assert_eq!(frame.notice.map(|notice| notice.kind), expected);
}
