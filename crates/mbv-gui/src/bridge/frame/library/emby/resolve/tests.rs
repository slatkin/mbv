//! Tests of the plain Emby library's list-act resolution
//! (`gui-component-architecture` design D7, task 3.3): one case per act the
//! destination accepts, each asserting the command the window's own press, key,
//! hover, and header paths send today, and the explicit no-op the acts the
//! window runs itself resolve to.

use rstest::rstest;

use crate::bridge::frame::library::{ALL_KEY, GuiRowArtFrame, GuiRowMediaKindFrame};
use crate::bridge::frame::list::GuiHomeRowStateFrame;
use crate::gui_core::{
    GuiCollectionEntry, GuiCollectionNoun, GuiCollectionTarget, GuiCollections, GuiListSort,
    GuiListSortFrame, GuiSortTarget,
};

use super::*;

/// The library index the fixtures' commands name.
const LIB_IDX: usize = 4;

/// One Emby row of the fixture list.
fn row(id: &str, kind: GuiEmbyRowKindFrame) -> GuiEmbyRowFrame {
    GuiEmbyRowFrame {
        id: id.to_owned(),
        title: id.to_owned(),
        subtitle: None,
        date: None,
        sort_letter: Some('A'),
        kind,
        state: GuiHomeRowStateFrame::Ordinary,
        art: GuiRowArtFrame::NoSource,
        media: GuiRowMediaKindFrame::Video,
    }
}

/// The feed-group mode's folder selector the fixture list carries.
fn collections() -> GuiCollections {
    GuiCollections {
        target: GuiCollectionTarget::EmbyFeed(LIB_IDX),
        all: true,
        entries: vec![GuiCollectionEntry {
            key: "folder-1".to_owned(),
            name: "Folder 1".to_owned(),
            checked: false,
        }],
        noun: GuiCollectionNoun::Folders,
    }
}

/// The All view's sort control the fixture list carries.
fn sort() -> GuiListSortFrame {
    GuiListSortFrame {
        target: GuiSortTarget::Library(LIB_IDX),
        active: GuiListSort::Title,
        choices: vec![GuiListSort::Title, GuiListSort::Newest, GuiListSort::Oldest],
    }
}

/// The list the cases resolve over: a playable row, a collection row, the
/// folder selector, and the All view's sort control.
fn list() -> GuiEmbyList {
    GuiEmbyList {
        lib_idx: LIB_IDX,
        library_name: "Films".to_owned(),
        collections: Some(collections()),
        collection_names: Vec::new(),
        feed_group: true,
        view: GuiLibraryView::All,
        loading: false,
        failed: false,
        rows: vec![
            row("media-1", GuiEmbyRowKindFrame::Media),
            row("collection-1", GuiEmbyRowKindFrame::Collection),
        ],
        sort: Some(sort()),
        favourites: None,
    }
}

/// A press selects the row (row 8.1). A letter heading and a stale key name no
/// row.
#[rstest]
#[case::media_row(
    "media-1",
    Some(GuiLibraryCommand::EmbySelect {
        lib_idx: LIB_IDX,
        row: "media-1".to_owned(),
    })
)]
#[case::collection_row(
    "collection-1",
    Some(GuiLibraryCommand::EmbySelect {
        lib_idx: LIB_IDX,
        row: "collection-1".to_owned(),
    })
)]
#[case::letter_heading("emby-letter:A", None)]
#[case::stale_row("gone", None)]
fn a_press_sends_the_rows_pick(#[case] key: &str, #[case] expected: Option<GuiLibraryCommand>) {
    let command = resolve(&list(), &GuiListAct::Press(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// A double-click plays the row (row 8.1): every row is playable, because the
/// folder-play rule expands a collection row.
#[rstest]
#[case::media_row(
    "media-1",
    Some(GuiLibraryCommand::EmbyPlay {
        lib_idx: LIB_IDX,
        item_id: "media-1".to_owned(),
    })
)]
#[case::collection_row(
    "collection-1",
    Some(GuiLibraryCommand::EmbyPlay {
        lib_idx: LIB_IDX,
        item_id: "collection-1".to_owned(),
    })
)]
#[case::letter_heading("emby-letter:A", None)]
fn activating_a_row_plays_it(#[case] key: &str, #[case] expected: Option<GuiLibraryCommand>) {
    let command = resolve(&list(), &GuiListAct::Activate(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// The context menu's press names the row's item (design D8); a letter heading
/// names no item.
#[rstest]
#[case::media_row(
    "media-1",
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("media-1".to_owned()),
    })
)]
#[case::collection_row(
    "collection-1",
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("collection-1".to_owned()),
    })
)]
#[case::letter_heading("emby-letter:A", None)]
fn a_menu_press_names_the_rows_item(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::Menu(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// A hover control's press runs the command the row's keys run
/// (gui-row-hover-actions design D3, D4), and Shuffle runs the row's own menu
/// entry — which only a `Collection` row's menu carries.
#[rstest]
#[case::play(
    "media-1",
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::EmbyPlay {
        lib_idx: LIB_IDX,
        item_id: "media-1".to_owned(),
    })
)]
#[case::enqueue(
    "media-1",
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::EmbyQueue {
        lib_idx: LIB_IDX,
        item_id: "media-1".to_owned(),
    })
)]
#[case::collection_shuffle(
    "collection-1",
    GuiRowActionId::Shuffle,
    Some(GuiLibraryCommand::Shuffle {
        row: GuiLibraryMenuRow::Item("collection-1".to_owned()),
    })
)]
#[case::media_shuffle("media-1", GuiRowActionId::Shuffle, None)]
#[case::letter_heading_play("emby-letter:A", GuiRowActionId::Play, None)]
fn a_row_action_runs_the_rows_control(
    #[case] key: &str,
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::RowAction(GuiRowKey::new(key), action));

    assert_eq!(command, expected);
}

/// The header's Sort sets the All view's sort through the target its control
/// carries (gui-flat-list-sort design D5, D7).
#[rstest]
#[case::title(GuiListSort::Title)]
#[case::newest(GuiListSort::Newest)]
fn the_header_sort_sets_the_lists_sort(#[case] sort: GuiListSort) {
    let command = resolve(&list(), &GuiListAct::Header(GuiListHeaderAct::Sort(sort)));

    assert_eq!(
        command,
        Some(GuiLibraryCommand::ListSort {
            target: GuiSortTarget::Library(LIB_IDX),
            sort,
        })
    );
}

/// A list whose view paints no sort control resolves a Sort act to nothing.
#[test]
fn the_header_sort_without_a_sort_control_runs_nothing() {
    let mut list = list();
    list.sort = None;

    let command = resolve(
        &list,
        &GuiListAct::Header(GuiListHeaderAct::Sort(GuiListSort::Title)),
    );

    assert_eq!(command, None);
}

/// The header's Refresh reloads the library in place (gui-list-header-buttons
/// design D7): the flat list names no album id.
#[test]
fn the_header_refresh_reloads_the_library_in_place() {
    let command = resolve(&list(), &GuiListAct::Header(GuiListHeaderAct::Refresh));

    assert_eq!(
        command,
        Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        })
    );
}

/// Expand all and Collapse all change only the window's open nodes, which a
/// flat list does not have (gui-list-header-buttons design D4).
#[rstest]
#[case::expand_all(GuiListHeaderAct::ExpandAll)]
#[case::collapse_all(GuiListHeaderAct::CollapseAll)]
fn the_headers_tree_acts_send_no_command(#[case] act: GuiListHeaderAct) {
    let command = resolve(&list(), &GuiListAct::Header(act));

    assert_eq!(command, None);
}

/// A collection selector's press selects All or toggles its folder
/// (gui-collection-dropdown design D5).
#[rstest]
#[case::all(ALL_KEY, Some(GuiLibraryCommand::CollectionAll {
    target: GuiCollectionTarget::EmbyFeed(LIB_IDX),
}))]
#[case::folder("folder-1", Some(GuiLibraryCommand::CollectionToggle {
    target: GuiCollectionTarget::EmbyFeed(LIB_IDX),
    key: "folder-1".to_owned(),
}))]
fn a_collection_choice_selects_or_toggles(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(
        &list(),
        &GuiListAct::Choose(GuiChoiceId::new("collections"), GuiChoiceKey::new(key)),
    );

    assert_eq!(command, expected);
}

/// The plain mode carries no collection selector, so its choice runs nothing.
#[test]
fn a_collection_choice_without_a_selector_runs_nothing() {
    let mut list = list();
    list.collections = None;

    let command = resolve(
        &list,
        &GuiListAct::Choose(GuiChoiceId::new("collections"), GuiChoiceKey::new(ALL_KEY)),
    );

    assert_eq!(command, None);
}

/// A view dropdown's press selects one of the plain Emby destination's views
/// (emby-favourites design D5); a Shows-only view and an unknown key run
/// nothing.
#[rstest]
#[case::all("all", Some(GuiLibraryView::All))]
#[case::favourites("favourites", Some(GuiLibraryView::Favourites))]
#[case::shows_only_view("new", None)]
#[case::unknown_view("nope", None)]
fn a_view_choice_sets_the_destinations_view(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryView>,
) {
    let command = resolve(
        &list(),
        &GuiListAct::Choose(GuiChoiceId::new("view"), GuiChoiceKey::new(key)),
    );

    assert_eq!(
        command,
        expected.map(|view| GuiLibraryCommand::LibrarySetView {
            lib_idx: LIB_IDX,
            view,
        })
    );
}

/// A choice id the list carries no control for runs nothing.
#[test]
fn a_choice_id_the_list_carries_no_control_for_runs_nothing() {
    let command = resolve(
        &list(),
        &GuiListAct::Choose(GuiChoiceId::new("seasons"), GuiChoiceKey::new("season-1")),
    );

    assert_eq!(command, None);
}

/// The acts the plain Emby list does not accept run nothing: it is flat, so it
/// carries no open control and no rename draft, and the rows-in-view report
/// belongs to LIST BASE (design D3).
#[rstest]
#[case::toggle(GuiListAct::Toggle(GuiRowKey::new("media-1"), true))]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("media-1"), "New".to_owned()))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("media-1")]))]
fn an_act_the_list_does_not_accept_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve(&list(), &act);

    assert_eq!(command, None);
}
