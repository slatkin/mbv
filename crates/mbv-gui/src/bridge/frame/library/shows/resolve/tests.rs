//! Tests of the Shows destination's list-act resolution
//! (`gui-component-architecture` design D7, task 3.2): one case per act the
//! destination accepts, each asserting the command the window's own press, key,
//! hover, and header paths send today, and the explicit no-op the acts the
//! window runs itself and the display-only Upcoming rows resolve to.

use rstest::rstest;

use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame};
use crate::bridge::frame::list::GuiHomeRowStateFrame;
use crate::gui_core::{GuiLibraryView, GuiListSort, GuiListSortFrame, GuiSortTarget};

use super::*;

/// The library index the fixtures' commands name.
const LIB_IDX: usize = 4;

/// One episode row of a season or of the Hero's body.
fn frame_episode(id: &str) -> GuiShowsEpisodeRowFrame {
    GuiShowsEpisodeRowFrame {
        episode_id: id.to_owned(),
        number: 1,
        name: id.to_owned(),
        duration: "42:00".to_owned(),
        state: GuiHomeRowStateFrame::Ordinary,
    }
}

/// One season row, with `episodes` as the carried episode load.
fn frame_season(id: &str, episodes: Option<Vec<GuiShowsEpisodeRowFrame>>) -> GuiShowsSeasonFrame {
    GuiShowsSeasonFrame {
        id: id.to_owned(),
        name: id.to_owned(),
        episodes,
    }
}

/// One series row with `seasons` under it.
fn frame_series(id: &str, seasons: Vec<GuiShowsSeasonFrame>) -> GuiShowsSeriesFrame {
    GuiShowsSeriesFrame {
        id: id.to_owned(),
        title: id.to_owned(),
        sort_letter: 'B',
        expandable: true,
        seasons,
        art: GuiRowArtFrame::NoSource,
        media: GuiRowMediaKindFrame::Video,
    }
}

/// One flat New or Upcoming row.
fn frame_flat(id: &str, display_only: bool) -> GuiShowsRowFrame {
    GuiShowsRowFrame {
        id: id.to_owned(),
        title: id.to_owned(),
        subtitle: None,
        date: None,
        sort_letter: Some('B'),
        display_only,
        art: GuiRowArtFrame::NoSource,
        media: GuiRowMediaKindFrame::Video,
    }
}

/// The All list: one series with a landed season and a season whose episode
/// load has not landed.
fn all_list() -> GuiShowsList {
    GuiShowsList {
        lib_idx: LIB_IDX,
        view: GuiLibraryView::All,
        loading: false,
        series: vec![frame_series(
            "series-1",
            vec![
                frame_season("season-1", Some(vec![frame_episode("ep-1")])),
                frame_season("season-2", None),
            ],
        )],
        upcoming_failed: false,
        rows: Vec::new(),
        sort: None,
        favourites: None,
    }
}

/// The New list: one playable flat row and the sort control its header paints.
fn new_list() -> GuiShowsList {
    GuiShowsList {
        lib_idx: LIB_IDX,
        view: GuiLibraryView::New,
        loading: false,
        series: Vec::new(),
        upcoming_failed: false,
        rows: vec![frame_flat("new-ep", false)],
        sort: Some(GuiListSortFrame {
            target: GuiSortTarget::ShowsNew(LIB_IDX),
            active: GuiListSort::Title,
            choices: vec![GuiListSort::Title, GuiListSort::Newest, GuiListSort::Oldest],
        }),
        favourites: None,
    }
}

/// The Upcoming list: one display-only flat row and no sort control.
fn upcoming_list() -> GuiShowsList {
    GuiShowsList {
        lib_idx: LIB_IDX,
        view: GuiLibraryView::Upcoming,
        loading: false,
        series: Vec::new(),
        upcoming_failed: false,
        rows: vec![frame_flat("up-pending", true)],
        sort: None,
        favourites: None,
    }
}

/// A press picks the row (design D12): a series selects the series, a season
/// selects the season, and an episode leaf picks nothing. A letter heading and
/// a stale key of the other view name no row, and an Upcoming row takes no
/// select at all.
#[rstest]
#[case::series(
    all_list(),
    GuiRowKey::new("shows-series:series-1"),
    Some(GuiLibraryCommand::ShowsSelect {
        lib_idx: LIB_IDX,
        row: "series-1".to_owned(),
    })
)]
#[case::season(
    all_list(),
    GuiRowKey::new("shows-season:series-1:season-1"),
    Some(GuiLibraryCommand::ShowsSelectSeason {
        lib_idx: LIB_IDX,
        season_id: "season-1".to_owned(),
    })
)]
#[case::episode(all_list(), GuiRowKey::new("shows-episode:ep-1"), None)]
#[case::letter_heading(all_list(), GuiRowKey::new("shows-letter:B"), None)]
#[case::stale_series_key(new_list(), GuiRowKey::new("shows-series:series-1"), None)]
#[case::new_flat_row(
    new_list(),
    GuiRowKey::new("new-ep"),
    Some(GuiLibraryCommand::ShowsSelect {
        lib_idx: LIB_IDX,
        row: "new-ep".to_owned(),
    })
)]
#[case::upcoming_flat_row(upcoming_list(), GuiRowKey::new("up-pending"), None)]
fn a_press_sends_the_rows_pick(
    #[case] list: GuiShowsList,
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list, &GuiListAct::Press(key));

    assert_eq!(command, expected);
}

/// A double-click plays an episode leaf and a flat New row, and a series or
/// season node flips its open node, which the window owns, so it sends nothing.
/// An Upcoming row is display-only, so it plays nothing.
#[rstest]
#[case::episode(
    all_list(),
    GuiRowKey::new("shows-episode:ep-1"),
    Some(GuiLibraryCommand::ShowsPlay {
        lib_idx: LIB_IDX,
        item_id: "ep-1".to_owned(),
    })
)]
#[case::new_flat_row(
    new_list(),
    GuiRowKey::new("new-ep"),
    Some(GuiLibraryCommand::ShowsPlay {
        lib_idx: LIB_IDX,
        item_id: "new-ep".to_owned(),
    })
)]
#[case::series_node(all_list(), GuiRowKey::new("shows-series:series-1"), None)]
#[case::season_node(all_list(), GuiRowKey::new("shows-season:series-1:season-2"), None)]
#[case::upcoming_flat_row(upcoming_list(), GuiRowKey::new("up-pending"), None)]
fn activating_a_row_runs_its_own_path(
    #[case] list: GuiShowsList,
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list, &GuiListAct::Activate(key));

    assert_eq!(command, expected);
}

/// The open control's press paints the node's children, which is the window's
/// open-node state (design D11): a series or season whose children have not
/// landed asks the core for them through the select its press already sends, so
/// the open itself sends no command.
#[rstest]
#[case::series_opened(GuiRowKey::new("shows-series:series-1"), true)]
#[case::loaded_season_opened(GuiRowKey::new("shows-season:series-1:season-1"), true)]
#[case::unloaded_season_opened(GuiRowKey::new("shows-season:series-1:season-2"), true)]
#[case::season_closed(GuiRowKey::new("shows-season:series-1:season-1"), false)]
fn a_toggle_sends_no_command(#[case] key: GuiRowKey, #[case] open: bool) {
    let list = all_list();

    let command = resolve(&list, &GuiListAct::Toggle(key, open));

    assert_eq!(command, None);
}

/// The context menu's press names the row's item. A letter heading and an
/// Upcoming row name no item, so they open no menu.
#[rstest]
#[case::series(
    all_list(),
    GuiRowKey::new("shows-series:series-1"),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("series-1".to_owned()),
    })
)]
#[case::season(
    all_list(),
    GuiRowKey::new("shows-season:series-1:season-1"),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("season-1".to_owned()),
    })
)]
#[case::episode(
    all_list(),
    GuiRowKey::new("shows-episode:ep-1"),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("ep-1".to_owned()),
    })
)]
#[case::letter_heading(all_list(), GuiRowKey::new("shows-letter:B"), None)]
#[case::new_flat_row(
    new_list(),
    GuiRowKey::new("new-ep"),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("new-ep".to_owned()),
    })
)]
#[case::upcoming_flat_row(upcoming_list(), GuiRowKey::new("up-pending"), None)]
fn a_menu_press_names_the_rows_item(
    #[case] list: GuiShowsList,
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list, &GuiListAct::Menu(key));

    assert_eq!(command, expected);
}

/// A hover control's press runs the command the row's keys run
/// (gui-row-hover-actions design D3, D4), and Shuffle runs the row's own menu
/// entry — which only a collection's menu, a series' or a season's, carries.
#[rstest]
#[case::series_play(
    all_list(),
    GuiRowKey::new("shows-series:series-1"),
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::ShowsPlay {
        lib_idx: LIB_IDX,
        item_id: "series-1".to_owned(),
    })
)]
#[case::season_enqueue(
    all_list(),
    GuiRowKey::new("shows-season:series-1:season-1"),
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::ShowsQueue {
        lib_idx: LIB_IDX,
        item_id: "season-1".to_owned(),
    })
)]
#[case::series_shuffle(
    all_list(),
    GuiRowKey::new("shows-series:series-1"),
    GuiRowActionId::Shuffle,
    Some(GuiLibraryCommand::Shuffle {
        row: GuiLibraryMenuRow::Item("series-1".to_owned()),
    })
)]
#[case::episode_shuffle(
    all_list(),
    GuiRowKey::new("shows-episode:ep-1"),
    GuiRowActionId::Shuffle,
    None
)]
#[case::new_flat_row_play(
    new_list(),
    GuiRowKey::new("new-ep"),
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::ShowsPlay {
        lib_idx: LIB_IDX,
        item_id: "new-ep".to_owned(),
    })
)]
#[case::upcoming_flat_row_play(
    upcoming_list(),
    GuiRowKey::new("up-pending"),
    GuiRowActionId::Play,
    None
)]
fn a_row_action_runs_the_rows_control(
    #[case] list: GuiShowsList,
    #[case] key: GuiRowKey,
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list, &GuiListAct::RowAction(key, action));

    assert_eq!(command, expected);
}

/// The header's Sort sets the New list's sort through the target its control
/// carries (gui-flat-list-sort design D5, D7), and the All tree paints no sort
/// control, so its Sort runs nothing.
#[rstest]
#[case::title(new_list(), GuiListSort::Title)]
#[case::newest(new_list(), GuiListSort::Newest)]
fn the_header_sort_sets_the_new_lists_sort(#[case] list: GuiShowsList, #[case] sort: GuiListSort) {
    let command = resolve(&list, &GuiListAct::Header(GuiListHeaderAct::Sort(sort)));

    assert_eq!(
        command,
        Some(GuiLibraryCommand::ListSort {
            target: GuiSortTarget::ShowsNew(LIB_IDX),
            sort,
        })
    );
}

/// The All tree carries no sort control, so a Sort act over it runs nothing.
#[test]
fn the_header_sort_over_the_all_tree_runs_nothing() {
    let list = all_list();

    let command = resolve(
        &list,
        &GuiListAct::Header(GuiListHeaderAct::Sort(GuiListSort::Title)),
    );

    assert_eq!(command, None);
}

/// The header's Refresh reloads the destination in place
/// (gui-list-header-buttons design D7): Shows reloads the children of the open
/// rows its in-view report holds, so the command names no album id.
#[test]
fn the_header_refresh_reloads_the_destination_in_place() {
    let list = all_list();

    let command = resolve(&list, &GuiListAct::Header(GuiListHeaderAct::Refresh));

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
fn the_headers_window_acts_send_no_command(#[case] act: GuiListHeaderAct) {
    let list = all_list();

    let command = resolve(&list, &GuiListAct::Header(act));

    assert_eq!(command, None);
}

/// A view dropdown's press selects the destination's view
/// (gui-collection-dropdown design D8; emby-favourites design D5), and a key
/// that names no view the Shows destination offers runs nothing.
#[rstest]
#[case::all("all", Some(GuiLibraryView::All))]
#[case::new("new", Some(GuiLibraryView::New))]
#[case::upcoming("upcoming", Some(GuiLibraryView::Upcoming))]
#[case::favourite_shows("favourite-shows", Some(GuiLibraryView::FavouriteShows))]
#[case::favourite_episodes("favourite-episodes", Some(GuiLibraryView::FavouriteEpisodes))]
#[case::not_a_shows_view("favourites", None)]
#[case::unknown_view("nope", None)]
fn a_view_choice_sets_the_destinations_view(
    #[case] key: &str,
    #[case] expected: Option<GuiLibraryView>,
) {
    let list = all_list();

    let command = resolve(
        &list,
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

/// The season dropdown is the Hero body's control, and the Hero acts are task
/// 3.6's, so this list resolves a choice id it carries no control for to
/// nothing.
#[test]
fn a_choice_id_the_list_carries_no_control_for_runs_nothing() {
    let list = all_list();

    let command = resolve(
        &list,
        &GuiListAct::Choose(GuiChoiceId::new("seasons"), GuiChoiceKey::new("season-1")),
    );

    assert_eq!(command, None);
}

/// The acts Shows does not accept run nothing: it carries no rename draft, and
/// the rows-in-view report belongs to LIST BASE (design D3).
#[rstest]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("shows-series:series-1"), "New".to_owned()))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("shows-series:series-1")]))]
fn an_act_shows_does_not_accept_runs_nothing(#[case] act: GuiListAct) {
    let list = all_list();

    let command = resolve(&list, &act);

    assert_eq!(command, None);
}
