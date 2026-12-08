//! SNAPCAST LIST's pure row-act tests (`add-snapcast-service` task 7.7): the
//! rename a double-click starts and the move a drag drop sends, both resolved
//! against a fixture frame. Neither test builds a document: the two acts are
//! pure, so the command a gesture sends is asserted without a layout.

use rstest::rstest;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiRowAnchor;
use crate::gui_core::GuiSnapcastCommand;
use mbv_client_core::SnapcastMoveTarget;

use super::frame;
use crate::window::components::list::snapcast::acts::{drag_move, rename_start};

/// Contract (spec `gui-snapcast-screen` *Groups and Snapclients are renamed in
/// place*): a double-click opens the rename of a group row or a Snapclient row
/// with the name the row shows, and opens none on a row that keeps no name of
/// its own.
#[rstest]
#[case::group("group:office", Some("Office"))]
#[case::client("client:kitchen", Some("Kitchen"))]
#[case::stream("stream:default", None)]
#[case::heading("snapcast-streams-heading", None)]
fn a_double_click_opens_the_rows_rename(#[case] key: &str, #[case] name: Option<&str>) {
    let frame = frame();
    let draft = rename_start(&frame, &GuiRowKey::new(key));
    assert_eq!(draft.map(|draft| draft.draft), name.map(str::to_owned));
}

/// Contract (spec `gui-snapcast-screen` *Snapclients move between groups*): a
/// drag of a Snapclient row onto a group row moves it into that group, and a
/// marked dragged row takes every marked Snapclient with it.
#[rstest]
#[case::onto_a_group_row(
    "client:kitchen",
    GuiRowAnchor::Before(GuiRowKey::new("group:office")),
    &[],
    Some(GuiSnapcastCommand::MoveClients {
        ids: vec!["kitchen".to_owned()],
        target: SnapcastMoveTarget::Group("office".to_owned()),
    })
)]
#[case::onto_a_client_row(
    "client:desk",
    GuiRowAnchor::After(GuiRowKey::new("client:kitchen")),
    &[],
    Some(GuiSnapcastCommand::MoveClients {
        ids: vec!["desk".to_owned()],
        target: SnapcastMoveTarget::Group("downstairs".to_owned()),
    })
)]
#[case::with_marks(
    "client:kitchen",
    GuiRowAnchor::Before(GuiRowKey::new("group:office")),
    &["kitchen", "living"],
    Some(GuiSnapcastCommand::MoveClients {
        ids: vec!["kitchen".to_owned(), "living".to_owned()],
        target: SnapcastMoveTarget::Group("office".to_owned()),
    })
)]
#[case::onto_its_own_group(
    "client:kitchen",
    GuiRowAnchor::After(GuiRowKey::new("group:downstairs")),
    &[],
    None
)]
#[case::a_marked_set_onto_its_own_group(
    "client:kitchen",
    GuiRowAnchor::After(GuiRowKey::new("group:downstairs")),
    &["kitchen", "living"],
    None
)]
#[case::a_group_row_drags_nothing(
    "group:downstairs",
    GuiRowAnchor::Before(GuiRowKey::new("group:office")),
    &[],
    None
)]
#[case::onto_a_stream_row(
    "client:kitchen",
    GuiRowAnchor::Before(GuiRowKey::new("stream:default")),
    &[],
    None
)]
#[case::onto_a_client_row_of_another_group(
    "client:kitchen",
    GuiRowAnchor::Before(GuiRowKey::new("client:desk")),
    &[],
    Some(GuiSnapcastCommand::MoveClients {
        ids: vec!["kitchen".to_owned()],
        target: SnapcastMoveTarget::Group("office".to_owned())
    })
)]
fn a_drag_onto_a_group_row_moves_the_snapclients(
    #[case] dragged: &str,
    #[case] anchor: GuiRowAnchor,
    #[case] marked: &[&str],
    #[case] expected: Option<GuiSnapcastCommand>,
) {
    let marked: Vec<String> = marked.iter().map(|id| (*id).to_owned()).collect();
    let command = drag_move(&frame(), &GuiRowKey::new(dragged), &anchor, &marked);
    assert_eq!(command, expected);
}
