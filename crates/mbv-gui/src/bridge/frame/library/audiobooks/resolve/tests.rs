//! Tests of the Audiobooks destination's list-act resolution
//! (`gui-component-architecture` design D7, task 3.4): one case per act the
//! destination accepts, each asserting the command the window's own press, key,
//! hover, and header paths send today, and the explicit no-op the acts the
//! window runs itself and the destination does not accept resolve to.

use rstest::rstest;

use crate::bridge::frame::library::{ALL_KEY, GuiRowArtFrame, GuiRowMediaKindFrame};
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::{GuiLibraryMenuRow, GuiListSort, GuiListSortFrame, GuiSortTarget};

use super::*;

/// The library index the fixtures' commands name.
const LIB_IDX: usize = 6;

/// One book row of the fixture list.
fn row(id: &str) -> GuiAudiobooksRowFrame {
    GuiAudiobooksRowFrame {
        id: id.to_owned(),
        title: id.to_owned(),
        subtitle: Some("Ursula K. Le Guin".to_owned()),
        duration: "9:12:00".to_owned(),
        sort_letter: Some('T'),
        art: GuiRowArtFrame::NoSource,
        media: GuiRowMediaKindFrame::Audio,
    }
}

/// The list the cases resolve over: one book and the book library's sort
/// control.
fn list() -> GuiAudiobooksList {
    GuiAudiobooksList {
        lib_idx: LIB_IDX,
        loading: false,
        failed: false,
        rows: vec![row("book-1")],
        sort: Some(GuiListSortFrame {
            target: GuiSortTarget::Audiobooks(LIB_IDX),
            active: GuiListSort::Author,
            choices: vec![
                GuiListSort::Author,
                GuiListSort::Title,
                GuiListSort::Newest,
                GuiListSort::Oldest,
            ],
        }),
    }
}

/// A press selects the book (design D12). A letter heading and a stale key name
/// no book.
#[rstest]
#[case::book_row(
    "book-1",
    Some(GuiLibraryCommand::AbsSelect {
        lib_idx: LIB_IDX,
        row: "book-1".to_owned(),
    })
)]
#[case::letter_heading("abs-letter:T", None)]
#[case::stale_row("gone", None)]
fn a_press_sends_the_rows_pick(#[case] key: &str, #[case] expected: Option<GuiLibraryCommand>) {
    let command = resolve(&list(), &GuiListAct::Press(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// A double-click plays the book (design D12). A letter heading names no book,
/// so it plays nothing.
#[rstest]
#[case::book_row(
    "book-1",
    Some(GuiLibraryCommand::AbsPlay {
        lib_idx: LIB_IDX,
        item_id: "book-1".to_owned(),
    })
)]
#[case::letter_heading("abs-letter:T", None)]
fn activating_a_row_plays_the_book(#[case] key: &str, #[case] expected: Option<GuiLibraryCommand>) {
    let command = resolve(&list(), &GuiListAct::Activate(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// The context menu's press names the row's item (design D8, D15). A letter
/// heading names no item, so it opens no menu.
#[rstest]
#[case::book_row(
    "book-1",
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("book-1".to_owned()),
    })
)]
#[case::letter_heading("abs-letter:T", None)]
fn a_menu_press_names_the_rows_item(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::Menu(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// A hover control's press runs the command the row's keys run
/// (gui-row-hover-actions design D3, D4). A book is no collection, so its hover
/// offers no Shuffle and the act runs nothing.
#[rstest]
#[case::play(
    "book-1",
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::AbsPlay {
        lib_idx: LIB_IDX,
        item_id: "book-1".to_owned(),
    })
)]
#[case::enqueue(
    "book-1",
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::AbsQueue {
        lib_idx: LIB_IDX,
        item_id: "book-1".to_owned(),
    })
)]
#[case::shuffle("book-1", GuiRowActionId::Shuffle, None)]
#[case::letter_heading_play("abs-letter:T", GuiRowActionId::Play, None)]
fn a_row_action_runs_the_rows_control(
    #[case] key: &str,
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::RowAction(GuiRowKey::new(key), action));

    assert_eq!(command, expected);
}

/// The header's Sort sets the book list's sort through the target its control
/// carries (gui-flat-list-sort design D5, D7).
#[rstest]
#[case::author(GuiListSort::Author)]
#[case::title(GuiListSort::Title)]
fn the_header_sort_sets_the_book_lists_sort(#[case] sort: GuiListSort) {
    let command = resolve(&list(), &GuiListAct::Header(GuiListHeaderAct::Sort(sort)));

    assert_eq!(
        command,
        Some(GuiLibraryCommand::ListSort {
            target: GuiSortTarget::Audiobooks(LIB_IDX),
            sort,
        })
    );
}

/// The header's Refresh reloads the catalog in place (gui-list-header-buttons
/// design D7): the flat list names no album id.
#[test]
fn the_header_refresh_reloads_the_catalog_in_place() {
    let command = resolve(&list(), &GuiListAct::Header(GuiListHeaderAct::Refresh));

    assert_eq!(
        command,
        Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        })
    );
}

/// Expand all and Collapse all change only the window's open nodes, so they run
/// no core command (gui-list-header-buttons design D4).
#[rstest]
#[case::expand_all(GuiListHeaderAct::ExpandAll)]
#[case::collapse_all(GuiListHeaderAct::CollapseAll)]
fn the_headers_tree_acts_send_no_command(#[case] act: GuiListHeaderAct) {
    let command = resolve(&list(), &GuiListAct::Header(act));

    assert_eq!(command, None);
}

/// The acts Audiobooks does not accept run nothing: it is flat, so it carries no
/// open control and no rename draft, it paints no collection selector, and the
/// rows-in-view report belongs to LIST BASE (design D3).
#[rstest]
#[case::toggle(GuiListAct::Toggle(GuiRowKey::new("book-1"), true))]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("book-1"), "New".to_owned()))]
#[case::collections_choice(GuiListAct::Choose(
    GuiChoiceId::new("collections"),
    GuiChoiceKey::new(ALL_KEY),
))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("book-1")]))]
fn an_act_the_list_does_not_accept_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve(&list(), &act);

    assert_eq!(command, None);
}
