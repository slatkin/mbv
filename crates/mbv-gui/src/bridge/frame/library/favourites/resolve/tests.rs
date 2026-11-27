//! Tests of the Favourites view's list-act resolution
//! (`gui-component-architecture` design D7, task 3.3): one case per act the
//! view accepts, each asserting the command the window's own press, key,
//! hover, and header paths send today, and the explicit no-op the acts the
//! window runs itself resolve to.

use rstest::rstest;

use crate::bridge::frame::library::{ALL_KEY, GuiRowArtFrame, GuiRowMediaKindFrame};
use crate::bridge::frame::list::GuiHomeRowStateFrame;
use crate::gui_core::GuiListSort;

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
        sort_letter: None,
        kind,
        state: GuiHomeRowStateFrame::Ordinary,
        art: GuiRowArtFrame::NoSource,
        media: GuiRowMediaKindFrame::Video,
    }
}

/// The Favourites list the cases resolve over: a playable row and a collection
/// row.
fn list() -> GuiFavouritesList {
    GuiFavouritesList {
        loading: false,
        rows: vec![
            row("media-1", GuiEmbyRowKindFrame::Media),
            row("collection-1", GuiEmbyRowKindFrame::Collection),
        ],
        selected: Some("media-1".to_owned()),
        hero: None,
    }
}

/// The context of the plain Emby destination's Favourites view.
fn library_context(list: &GuiFavouritesList) -> GuiFavouritesListContext<'_> {
    GuiFavouritesListContext {
        list,
        lib_idx: LIB_IDX,
        destination: GuiDestinationKind::Library { lib_idx: LIB_IDX },
    }
}

/// The context of the Shows destination's Favourites view.
fn shows_context(list: &GuiFavouritesList) -> GuiFavouritesListContext<'_> {
    GuiFavouritesListContext {
        list,
        lib_idx: LIB_IDX,
        destination: GuiDestinationKind::Shows { lib_idx: LIB_IDX },
    }
}

/// A press picks the row for the Favourites Hero (design D6); a stale key names
/// no row.
#[rstest]
#[case::media_row(
    "media-1",
    Some(GuiLibraryCommand::ShowDetail {
        item_id: "media-1".to_owned(),
    })
)]
#[case::collection_row(
    "collection-1",
    Some(GuiLibraryCommand::ShowDetail {
        item_id: "collection-1".to_owned(),
    })
)]
#[case::stale_row("gone", None)]
fn a_press_sends_the_rows_pick(#[case] key: &str, #[case] expected: Option<GuiLibraryCommand>) {
    let list = list();
    let context = library_context(&list);

    let command = resolve(&context, &GuiListAct::Press(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// A double-click plays the row (design D6): the shared play command.
#[rstest]
#[case::media_row(
    "media-1",
    Some(GuiLibraryCommand::Play {
        item_id: "media-1".to_owned(),
    })
)]
#[case::collection_row(
    "collection-1",
    Some(GuiLibraryCommand::Play {
        item_id: "collection-1".to_owned(),
    })
)]
#[case::stale_row("gone", None)]
fn activating_a_row_plays_it(#[case] key: &str, #[case] expected: Option<GuiLibraryCommand>) {
    let list = list();
    let context = library_context(&list);

    let command = resolve(&context, &GuiListAct::Activate(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// The context menu's press names the row's item (design D6, D8).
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
#[case::stale_row("gone", None)]
fn a_menu_press_names_the_rows_item(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let list = list();
    let context = library_context(&list);

    let command = resolve(&context, &GuiListAct::Menu(GuiRowKey::new(key)));

    assert_eq!(command, expected);
}

/// A hover control's press runs the shared item commands the row's keys run
/// (gui-row-hover-actions design D3, D4), and Shuffle runs the row's own menu
/// entry — which only a `Collection` row's menu carries.
#[rstest]
#[case::play(
    "media-1",
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::Play {
        item_id: "media-1".to_owned(),
    })
)]
#[case::enqueue(
    "media-1",
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::AddToQueue {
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
#[case::stale_row_play("gone", GuiRowActionId::Play, None)]
fn a_row_action_runs_the_rows_control(
    #[case] key: &str,
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let list = list();
    let context = library_context(&list);

    let command = resolve(
        &context,
        &GuiListAct::RowAction(GuiRowKey::new(key), action),
    );

    assert_eq!(command, expected);
}

/// The header's Refresh reloads the destination in place (design D7).
#[test]
fn the_header_refresh_reloads_the_destination_in_place() {
    let list = list();
    let context = library_context(&list);

    let command = resolve(&context, &GuiListAct::Header(GuiListHeaderAct::Refresh));

    assert_eq!(
        command,
        Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        })
    );
}

/// The view paints no sort control and no tree control, so those header acts
/// run nothing.
#[rstest]
#[case::sort(GuiListHeaderAct::Sort(GuiListSort::Title))]
#[case::expand_all(GuiListHeaderAct::ExpandAll)]
#[case::collapse_all(GuiListHeaderAct::CollapseAll)]
fn the_headers_other_acts_send_no_command(#[case] act: GuiListHeaderAct) {
    let list = list();
    let context = library_context(&list);

    let command = resolve(&context, &GuiListAct::Header(act));

    assert_eq!(command, None);
}

/// The view dropdown selects one of the plain Emby destination's views
/// (emby-favourites design D5); a Shows-only view and an unknown key run
/// nothing.
#[rstest]
#[case::all("all", Some(GuiLibraryView::All))]
#[case::favourites("favourites", Some(GuiLibraryView::Favourites))]
#[case::shows_only_view("new", None)]
#[case::unknown_view("nope", None)]
fn a_view_choice_sets_the_emby_destinations_view(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryView>,
) {
    let list = list();
    let context = library_context(&list);

    let command = resolve(
        &context,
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

/// The same dropdown on the Shows destination offers the Shows views
/// (emby-favourites design D9).
#[rstest]
#[case::all("all", Some(GuiLibraryView::All))]
#[case::favourite_shows("favourite-shows", Some(GuiLibraryView::FavouriteShows))]
#[case::favourite_episodes("favourite-episodes", Some(GuiLibraryView::FavouriteEpisodes))]
#[case::plain_favourites("favourites", None)]
fn a_view_choice_sets_the_shows_destinations_view(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryView>,
) {
    let list = list();
    let context = shows_context(&list);

    let command = resolve(
        &context,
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

/// The list paints no collection selector, so a collections choice and a
/// choice id it carries no control for run nothing.
#[rstest]
#[case::collections("collections", ALL_KEY)]
#[case::unknown_control("seasons", "season-1")]
fn a_choice_id_the_list_carries_no_control_for_runs_nothing(#[case] id: &str, #[case] key: &str) {
    let list = list();
    let context = library_context(&list);

    let command = resolve(
        &context,
        &GuiListAct::Choose(GuiChoiceId::new(id), GuiChoiceKey::new(key)),
    );

    assert_eq!(command, None);
}

/// The acts the view does not accept run nothing: the list is flat, so it
/// carries no open control and no rename draft, and the rows-in-view report
/// belongs to LIST BASE (design D3).
#[rstest]
#[case::toggle(GuiListAct::Toggle(GuiRowKey::new("media-1"), true))]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("media-1"), "New".to_owned()))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("media-1")]))]
fn an_act_the_view_does_not_accept_runs_nothing(#[case] act: GuiListAct) {
    let list = list();
    let context = library_context(&list);

    let command = resolve(&context, &act);

    assert_eq!(command, None);
}
