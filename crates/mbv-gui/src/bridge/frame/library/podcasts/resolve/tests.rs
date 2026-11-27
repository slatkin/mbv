//! Tests of the Podcasts destination's list-act resolution
//! (`gui-component-architecture` design D7, task 3.4): one case per act the
//! destination accepts, each asserting the command the window's own press, key,
//! hover, and header paths send today, and the explicit no-op the acts the
//! window runs itself and the destination does not accept resolve to.

use rstest::rstest;

use crate::bridge::frame::library::{ALL_KEY, GuiRowArtFrame, GuiRowMediaKindFrame};
use crate::bridge::frame::list::{GuiHomeRowStateFrame, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::{
    GuiCollectionEntry, GuiCollectionNoun, GuiCollectionTarget, GuiCollections, GuiLibraryMenuRow,
    GuiListSort, GuiListSortFrame, GuiSortTarget,
};

use super::*;

/// The library index the fixtures' commands name.
const LIB_IDX: usize = 7;

/// One episode row of the fixture list.
fn row(id: &str) -> GuiEntryRowFrame {
    GuiEntryRowFrame {
        id: id.to_owned(),
        title: id.to_owned(),
        subtitle: Some("The Long Road".to_owned()),
        date: Some("08 Oct".to_owned()),
        sort_letter: Some('T'),
        state: GuiHomeRowStateFrame::Ordinary,
        art: GuiRowArtFrame::NoSource,
        media: GuiRowMediaKindFrame::Audio,
    }
}

/// The show selector the fixture list carries.
fn collections() -> GuiCollections {
    GuiCollections {
        target: GuiCollectionTarget::Podcasts(LIB_IDX),
        all: true,
        entries: vec![GuiCollectionEntry {
            key: "show-1".to_owned(),
            name: "Show 1".to_owned(),
            checked: false,
        }],
        noun: GuiCollectionNoun::Shows,
    }
}

/// The list the cases resolve over: one episode, the show selector, and the
/// episode list's sort control.
fn list() -> GuiPodcastsList {
    GuiPodcastsList {
        lib_idx: LIB_IDX,
        collections: collections(),
        loading: false,
        failed: false,
        rows: vec![row("show-1:ep-1")],
        sort: Some(GuiListSortFrame {
            target: GuiSortTarget::Podcasts(LIB_IDX),
            active: GuiListSort::Newest,
            choices: vec![GuiListSort::Title, GuiListSort::Newest, GuiListSort::Oldest],
        }),
    }
}

/// A press selects the episode (design D12). A letter heading and a stale key
/// name no episode.
#[rstest]
#[case::episode_row(
    "show-1:ep-1",
    Some(GuiLibraryCommand::PodcastsSelect {
        lib_idx: LIB_IDX,
        row: "show-1:ep-1".to_owned(),
    })
)]
#[case::letter_heading("podcasts-letter:T", None)]
#[case::stale_row("gone", None)]
fn a_press_sends_the_rows_pick(#[case] key: &str, #[case] expected: Option<GuiLibraryCommand>) {
    let command = resolve(&list(), &GuiListAct::Press(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// A double-click plays the episode (design D12). A letter heading names no
/// episode, so it plays nothing.
#[rstest]
#[case::episode_row(
    "show-1:ep-1",
    Some(GuiLibraryCommand::PodcastsPlay {
        lib_idx: LIB_IDX,
        item_id: "show-1:ep-1".to_owned(),
    })
)]
#[case::letter_heading("podcasts-letter:T", None)]
fn activating_a_row_plays_the_episode(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::Activate(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// The context menu's press names the row's item (design D8, D15). A letter
/// heading names no item, so it opens no menu.
#[rstest]
#[case::episode_row(
    "show-1:ep-1",
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("show-1:ep-1".to_owned()),
    })
)]
#[case::letter_heading("podcasts-letter:T", None)]
fn a_menu_press_names_the_rows_item(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::Menu(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// A hover control's press runs the command the row's keys run
/// (gui-row-hover-actions design D3, D4). An episode is no collection, so its
/// hover offers no Shuffle and the act runs nothing.
#[rstest]
#[case::play(
    "show-1:ep-1",
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::PodcastsPlay {
        lib_idx: LIB_IDX,
        item_id: "show-1:ep-1".to_owned(),
    })
)]
#[case::enqueue(
    "show-1:ep-1",
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::PodcastsQueue {
        lib_idx: LIB_IDX,
        item_id: "show-1:ep-1".to_owned(),
    })
)]
#[case::shuffle("show-1:ep-1", GuiRowActionId::Shuffle, None)]
#[case::letter_heading_play("podcasts-letter:T", GuiRowActionId::Play, None)]
fn a_row_action_runs_the_rows_control(
    #[case] key: &str,
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::RowAction(GuiRowKey::new(key), action));

    assert_eq!(command, expected);
}

/// The header's Sort sets the episode list's sort through the target its control
/// carries (gui-flat-list-sort design D5, D7).
#[rstest]
#[case::title(GuiListSort::Title)]
#[case::newest(GuiListSort::Newest)]
fn the_header_sort_sets_the_episode_lists_sort(#[case] sort: GuiListSort) {
    let command = resolve(&list(), &GuiListAct::Header(GuiListHeaderAct::Sort(sort)));

    assert_eq!(
        command,
        Some(GuiLibraryCommand::ListSort {
            target: GuiSortTarget::Podcasts(LIB_IDX),
            sort,
        })
    );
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

/// Expand all and Collapse all change only the window's open nodes, so they run
/// no core command (gui-list-header-buttons design D4).
#[rstest]
#[case::expand_all(GuiListHeaderAct::ExpandAll)]
#[case::collapse_all(GuiListHeaderAct::CollapseAll)]
fn the_headers_tree_acts_send_no_command(#[case] act: GuiListHeaderAct) {
    let command = resolve(&list(), &GuiListAct::Header(act));

    assert_eq!(command, None);
}

/// A show selector's press selects All or toggles its show
/// (gui-collection-dropdown design D5).
#[rstest]
#[case::all(ALL_KEY, Some(GuiLibraryCommand::CollectionAll {
    target: GuiCollectionTarget::Podcasts(LIB_IDX),
}))]
#[case::show("show-1", Some(GuiLibraryCommand::CollectionToggle {
    target: GuiCollectionTarget::Podcasts(LIB_IDX),
    key: "show-1".to_owned(),
}))]
fn a_collection_choice_selects_all_or_toggles_its_show(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(
        &list(),
        &GuiListAct::Choose(GuiChoiceId::new("collections"), GuiChoiceKey::new(key)),
    );

    assert_eq!(command, expected);
}

/// A choice id the list carries no control for runs nothing: Podcasts paints no
/// view dropdown.
#[test]
fn a_choice_id_the_list_carries_no_control_for_runs_nothing() {
    let command = resolve(
        &list(),
        &GuiListAct::Choose(GuiChoiceId::new("view"), GuiChoiceKey::new("all")),
    );

    assert_eq!(command, None);
}

/// The acts Podcasts does not accept run nothing: it is flat, so it carries no
/// open control and no rename draft, and the rows-in-view report belongs to LIST
/// BASE (design D3).
#[rstest]
#[case::toggle(GuiListAct::Toggle(GuiRowKey::new("show-1:ep-1"), true))]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("show-1:ep-1"), "New".to_owned()))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("show-1:ep-1")]))]
fn an_act_the_list_does_not_accept_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve(&list(), &act);

    assert_eq!(command, None);
}
