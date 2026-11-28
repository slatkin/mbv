//! Tests of the Library Search results' list-act resolution
//! (`gui-component-architecture` design D7, task 3.6): the acts the results
//! accept, each asserting the `SearchActivate` command the window's press path
//! sends today, and the explicit no-op of every act they carry no control for.

use rstest::rstest;

use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::GuiListHeaderAct;
use crate::gui_core::GuiListSort;

use super::*;

/// One result row's frame over `id`, typed `item_type`.
fn row(id: &str, item_type: &str) -> GuiSearchRowFrame {
    GuiSearchRowFrame {
        id: id.to_owned(),
        item_type: item_type.to_owned(),
        title: id.to_owned(),
        subtitle: String::new(),
    }
}

/// The results frame a test addresses: one movie and one episode.
fn frame() -> GuiSearchFrame {
    GuiSearchFrame {
        query: "lighthouse".to_owned(),
        loading: false,
        failed: false,
        results: vec![row("mov-1", "Movie"), row("ep-1", "Episode")],
    }
}

/// A press and a double-click both activate the result the row names, carrying
/// the id and the item type the row painted; a key the frame no longer holds
/// runs nothing.
#[rstest]
#[case::press(GuiListAct::Press(GuiRowKey::new("ep-1")))]
#[case::activate(GuiListAct::Activate(GuiRowKey::new("ep-1")))]
fn a_press_activates_the_result(#[case] act: GuiListAct) {
    let command = resolve(&frame(), &act);

    assert_eq!(
        command,
        Some(GuiLibraryCommand::SearchActivate {
            id: "ep-1".to_owned(),
            item_type: "Episode".to_owned(),
        })
    );
}

/// A key the frame no longer holds names no row, so its press and its
/// double-click run nothing.
#[rstest]
#[case::press(GuiListAct::Press(GuiRowKey::new("gone")))]
#[case::activate(GuiListAct::Activate(GuiRowKey::new("gone")))]
fn a_stale_key_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve(&frame(), &act);

    assert_eq!(command, None);
}

/// The results carry no control for these acts, so each runs nothing.
#[rstest]
#[case::toggle(GuiListAct::Toggle(GuiRowKey::new("mov-1"), true))]
#[case::menu(GuiListAct::Menu(GuiRowKey::new("mov-1")))]
#[case::row_action(GuiListAct::RowAction(GuiRowKey::new("mov-1"), GuiRowActionId::Play))]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("mov-1"), "New".to_owned()))]
#[case::header_refresh(GuiListAct::Header(GuiListHeaderAct::Refresh))]
#[case::header_sort(GuiListAct::Header(GuiListHeaderAct::Sort(GuiListSort::Title)))]
#[case::choose(GuiListAct::Choose(GuiChoiceId::new("view"), GuiChoiceKey::new("all")))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("mov-1")]))]
fn an_act_the_results_carry_no_control_for_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve(&frame(), &act);

    assert_eq!(command, None);
}
