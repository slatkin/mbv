//! The Shows destination's neutral frames (`gui-component-architecture` task
//! 13.2, design D6 and D5; change `library-summary-panel` design D4). These
//! tests hold functionality alone: the keys the rows are addressed by, the
//! summary tabs the panel offers, and the state a frame maps onto them. Labels,
//! cell layout, and row shape are the window's look, which changes often, so no
//! test pins them. The fixtures seed a stub `App` alone, so no Service, worker,
//! or mock transport runs.

use super::*;
use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::list::{GuiListFrame, GuiRowKey, GuiRowRole};
use crate::bridge::frame::summary::GuiSummaryTab;
use crate::bridge::intent::GuiListAct;
use crate::gui_core::gui_library::GuiSectionRequest;
use crate::gui_core::test_support::{
    apply_gui_library_command, gui_tv_select_series, stub_gui_state, with_stub_gui,
};
use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_queue::ServiceKind;
use mbv_ui_model::browse::{BrowseLevel, BrowseResting, SeriesDetail, ServerRows};
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;
use rstest::rstest;

/// The Shows section frame over the stub `App` a test holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, |core| section(core, 0, Some("Shows")))
}

/// A series row of the series list, with its sort name.
fn series_item(id: &str, name: &str, sort_name: &str) -> EmbyItem {
    let mut item = make_item(name, "Series");
    item.id = id.to_string();
    item.sort_name = sort_name.to_string();
    item
}

/// One Recent row's episode, its `date_added` as the payload carries it.
fn new_episode(id: &str, name: &str, date_added: &str) -> EmbyItem {
    let mut item = make_item(name, "Episode");
    item.id = id.to_string();
    item.series_name = "Show".into();
    item.date_added = date_added.into();
    item
}

use crate::gui_core::test_support::date_added_secs_ago;

/// A browse level over `items`, as the series list's root level.
fn level(items: Vec<EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: "lib-tv".to_string(),
        title: "Shows".to_string(),
        items,
        rows: ServerRows::new(0),
        resting: BrowseResting::new(0, 0),
        item_types: None,
        unplayed_only: false,
        sort_by: "SortName".to_string(),
        sort_order: "Ascending".to_string(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: None,
    }
}

/// A stub `App` whose Shows library is the active destination, with no root
/// level yet.
fn empty_shows_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = "lib-tv".into();
    library.collection_type = "tvshows".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// A stub `App` whose Shows library is the active destination, with the
/// series list's root level.
fn shows_app(items: Vec<EmbyItem>) -> App {
    let mut app = empty_shows_app();
    app.edit_library_for_test(0, |library| library.nav_stack.push(level(items)));
    app
}

/// The Hero of the first series once it is picked: no series is picked on open,
/// so the Hero paints only after a pick.
fn series_hero_of(app: &mut App) -> GuiHeroFrame {
    gui_tv_select_series(app, 0, "series-a");
    section_of(app).hero.expect("the series Hero paints")
}

/// The All view's fixture: two root series, the first with a cached detail
/// whose first season has loaded episodes and whose second season has not.
fn series_tree_app() -> App {
    let first = series_item("series-a", "Alfred", "Alfred");
    let second = series_item("series-b", "Bridgerton", "Bridgerton");
    let mut app = shows_app(vec![first, second]);
    let mut played = make_item("Pilot", "Episode");
    played.id = "ep-1".into();
    played.index_number = 1;
    played.played = true;
    let mut resumed = make_item("Second", "Episode");
    resumed.id = "ep-2".into();
    resumed.index_number = 2;
    resumed.playback_position_ticks = 300 * mbv_emby_model::TICKS_PER_SECOND;
    resumed.runtime_ticks = 1200 * mbv_emby_model::TICKS_PER_SECOND;
    let mut season = make_item("Season 1", "Season");
    season.id = "season-1".into();
    let mut later = make_item("Season 2", "Season");
    later.id = "season-2".into();
    let detail = SeriesDetail {
        seasons: vec![season, later],
        episodes: [("season-1".to_string(), vec![played, resumed])]
            .into_iter()
            .collect(),
    };
    app.seed_series_detail_for_test("series-a", detail);
    app
}

/// One episode of a cached detail, named by the number it holds in the detail.
fn episode_item(number: usize) -> EmbyItem {
    let mut episode = make_item("Episode", "Episode");
    episode.id = format!("ep-{number}");
    episode
}

/// A stub `App` whose only series is "Alfred", with a cached detail of the
/// seasons a case names: each is its name, the child count its listing gives,
/// and how many of its episodes have landed.
fn one_series_app(seasons: &[(&str, Option<u32>, usize)]) -> App {
    let mut app = shows_app(vec![series_item("series-a", "Alfred", "Alfred")]);
    let mut items = Vec::new();
    let mut landed: Vec<(String, Vec<EmbyItem>)> = Vec::new();
    let mut number = 0;
    for (name, child_count, episodes) in seasons {
        let mut season = make_item(name, "Season");
        season.id = format!("season-{}", items.len() + 1);
        season.child_count = *child_count;
        let mut loaded = Vec::new();
        for _ in 0..*episodes {
            number += 1;
            loaded.push(episode_item(number));
        }
        if !loaded.is_empty() {
            landed.push((season.id.clone(), loaded));
        }
        items.push(season);
    }
    let detail = SeriesDetail {
        seasons: items,
        episodes: landed.into_iter().collect(),
    };
    app.seed_series_detail_for_test("series-a", detail);
    app
}

/// The rows a section frame holds under its own top rows, as each row's key and
/// depth in paint order.
fn painted_rows(list: &GuiListFrame) -> Vec<(&str, usize)> {
    list.rows
        .iter()
        .filter(|row| !matches!(row.role, GuiRowRole::Collection | GuiRowRole::Spacer))
        .map(|row| (row.key.as_str(), row.depth))
        .collect()
}

/// The stub's Shows destination identity: the summary panel's stores key by
/// it.
fn shows_identity() -> mbv_config::TabIdentity {
    mbv_config::TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: "lib-tv".to_string(),
    }
}

/// Open one of the stub's summary tabs, as the panel's tab bar does.
fn open_summary_tab(tab: GuiSummaryTab) {
    stub_gui_state(|gui| gui.set_summary_tab(shows_identity(), tab));
}

/// The press the summary panel's row sends: the destination resolves it to its
/// command and runs it, as the main list's own press does (design D7).
fn press_row(app: &mut App, key: &str) {
    let command = with_stub_gui(app, |core| {
        core.resolve_library_list(&GuiListAct::Press(GuiRowKey::new(key)))
    })
    .expect("the pressed summary row resolves a command");
    apply_gui_library_command(app, command);
}

/// One premiere of the stub's Shows library.
fn premiere(series_id: &str, series_name: &str) -> mbv_emby_model::UpcomingPremiere {
    mbv_emby_model::UpcomingPremiere {
        series_id: mbv_ids::ItemId::new(series_id),
        series_name: series_name.into(),
        season: Some(1),
        episode: Some(2),
        title: "The Episode".into(),
        premiere_date: "2026-11-20T00:00:00.0000000Z".into(),
    }
}

/// A stub `App` whose Shows destination holds one Recent episode and one
/// Upcoming premiere, and — when `favourite` — one favourite series.
fn summary_app(favourite: bool) -> App {
    let mut app = empty_shows_app();
    stub_gui_state(|gui| {
        gui.shows_new.insert(
            "lib-tv".into(),
            GuiSectionRequest::Landed(vec![new_episode(
                "ep-new",
                "New",
                &date_added_secs_ago(3600),
            )]),
        );
        if favourite {
            gui.favourites.insert(
                "lib-tv".into(),
                GuiSectionRequest::Landed(vec![series_item("series-a", "Alfred", "Alfred")]),
            );
        }
    });
    app.seed_tv_upcoming_snapshot_for_test("lib-tv", vec![premiere("series-a", "Show A")]);
    app
}

/// Contract (change `library-summary-panel` design D4): the tree lists one row
/// for each non-empty three-letter group (`A-C` through `Y-Z`) with `#` last,
/// carries no summary band and no letter rail, opens no section by default, and
/// keeps a favourite out of the tree, where the summary panel holds it.
#[test]
fn the_tree_lists_only_three_letter_groups_with_no_section_open_and_no_rail() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();
    app.edit_library_for_test(0, |library| {
        library.nav_stack[0]
            .items
            .push(series_item("series-z", "Zorro", "Zorro"));
        library.nav_stack[0]
            .items
            .push(series_item("series-num", "1899", "1899"));
    });
    stub_gui_state(|gui| {
        gui.favourites.insert(
            "lib-tv".into(),
            GuiSectionRequest::Landed(vec![series_item("series-a", "Alpha", "Alpha")]),
        );
    });

    let list = section_of(&mut app).list;

    let keys: Vec<&str> = list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "shows-section:group-a-c",
            "shows-series:series-a",
            "shows-season:series-a:season-1",
            "shows-episode:ep-1",
            "shows-episode:ep-2",
            "shows-season:series-a:season-2",
            "shows-series:series-b",
            "shows-section:group-y-z",
            "shows-series:series-z",
            "shows-section:group-other",
            "shows-series:series-num",
        ]
    );
    let group_titles: Vec<&str> = list
        .rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Collection)
        .map(|row| row.cells.title.as_str())
        .collect();
    assert_eq!(group_titles, ["A-C", "Y-Z", "#"]);
    assert_eq!(list.letters, None, "the Shows tree paints no letter rail");
    assert_eq!(
        list.open_seed, None,
        "the Shows tree opens no section by default"
    );
}

/// Contract (change `library-summary-panel` design D4): the panel offers Recent
/// first and Upcoming next with their item counts, then Favourites while the
/// destination holds a favourite, and omits it while it holds none.
#[rstest]
#[case::with_a_favourite(
    true,
    &[
        (GuiSummaryTab::Recent, 1, true),
        (GuiSummaryTab::Upcoming, 1, false),
        (GuiSummaryTab::Favourites, 1, false),
    ]
)]
#[case::with_no_favourite(
    false,
    &[
        (GuiSummaryTab::Recent, 1, true),
        (GuiSummaryTab::Upcoming, 1, false),
    ]
)]
fn the_summary_panel_lists_the_shows_tabs_with_their_counts(
    #[case] favourite: bool,
    #[case] tabs: &[(GuiSummaryTab, usize, bool)],
) {
    let _guard = TestStateDirGuard::new();
    let mut app = summary_app(favourite);

    let summary = section_of(&mut app)
        .summary
        .expect("the Shows panel paints");

    let painted: Vec<(GuiSummaryTab, usize, bool)> = summary
        .tabs
        .iter()
        .map(|tab| (tab.tab, tab.count, tab.active))
        .collect();
    assert_eq!(painted, tabs);
}

/// Contract (change `library-summary-panel` design D4): the Upcoming tab is
/// display-only, so it offers no Hide played toggle and its premieres paint no
/// played state and no hover action.
#[test]
fn the_upcoming_tab_is_display_only() {
    let _guard = TestStateDirGuard::new();
    let mut app = summary_app(false);
    open_summary_tab(GuiSummaryTab::Upcoming);

    let summary = section_of(&mut app)
        .summary
        .expect("the Shows panel paints");

    assert_eq!(summary.rows.len(), 1, "the premiere paints as one row");
    assert_eq!(
        summary.hide_played, None,
        "the Upcoming tab offers no Hide played toggle"
    );
    let premiere_row = &summary.rows[0];
    assert_eq!(premiere_row.play, None, "a premiere paints no played state");
    assert_eq!(
        (
            premiere_row.hover_actions.actions.clone(),
            premiere_row.hover_actions.toggle
        ),
        (Vec::new(), false),
        "a premiere offers no hover action"
    );
}

/// Contract (change `library-summary-panel` design D4, D7): a favourite series
/// card selects the series, so the Hero paints the Series Hero and the card
/// carries the pick.
#[test]
fn a_favourite_series_card_selects_the_series_hero() {
    let _guard = TestStateDirGuard::new();
    let mut app = summary_app(true);
    press_row(&mut app, "shows-fav-series:series-a");
    open_summary_tab(GuiSummaryTab::Favourites);

    let section = section_of(&mut app);

    let summary = section.summary.expect("the Shows panel paints");
    assert_eq!(
        summary.selected,
        Some(GuiRowKey::new("shows-fav-series:series-a")),
        "the panel highlights the picked favourite series"
    );
    let hero = section.hero.expect("the Series Hero paints");
    assert_eq!(hero.title, "Alfred");
}

/// Contract (design D9): a series whose landed detail holds exactly one season
/// is flattened in the projection. The series row carries that season's episode
/// count, or the season count while no count is known, and its episodes hang
/// one depth under the series with no season row between them. A series with
/// two seasons keeps its season rows.
#[rstest]
#[case::one_season_with_a_known_count(
    &[("Season 1", Some(8), 8)],
    "8 episodes",
    &[
        ("shows-series:series-a", 1),
        ("shows-episode:ep-1", 2),
        ("shows-episode:ep-2", 2),
        ("shows-episode:ep-3", 2),
        ("shows-episode:ep-4", 2),
        ("shows-episode:ep-5", 2),
        ("shows-episode:ep-6", 2),
        ("shows-episode:ep-7", 2),
        ("shows-episode:ep-8", 2),
    ]
)]
#[case::one_season_with_an_unknown_count(
    &[("Season 1", None, 0)],
    "1 season",
    &[("shows-series:series-a", 1)]
)]
#[case::two_seasons(
    &[("Season 1", Some(8), 0), ("Season 2", None, 0)],
    "2 seasons",
    &[
        ("shows-series:series-a", 1),
        ("shows-season:series-a:season-1", 2),
        ("shows-season:series-a:season-2", 2),
    ]
)]
fn a_one_season_series_is_flattened_into_its_episodes(
    #[case] seasons: &[(&str, Option<u32>, usize)],
    #[case] trailing: &str,
    #[case] rows: &[(&str, usize)],
) {
    let _guard = TestStateDirGuard::new();
    let mut app = one_series_app(seasons);

    let list = section_of(&mut app).list;

    assert_eq!(painted_rows(&list), rows);
    let series = list
        .rows
        .iter()
        .find(|row| row.key.as_str() == "shows-series:series-a")
        .expect("the tree paints the series row");
    assert_eq!(
        series
            .cells
            .trailing
            .as_ref()
            .map(|cell| cell.text.as_str()),
        Some(trailing)
    );
}

/// Contract (change `library-summary-panel` design D4): the Recent tab holds
/// only the episodes added inside the rolling seven-day window, newest first,
/// and its count is the rows it paints.
#[test]
fn the_recent_tab_holds_episodes_from_the_last_seven_days() {
    let _guard = TestStateDirGuard::new();
    let mut app = empty_shows_app();
    stub_gui_state(|gui| {
        gui.shows_new.insert(
            "lib-tv".into(),
            GuiSectionRequest::Landed(vec![
                new_episode("ep-new", "New", &date_added_secs_ago(3600)),
                new_episode("ep-old", "Old", &date_added_secs_ago(6 * 86_400)),
                new_episode("ep-expired", "Expired", &date_added_secs_ago(8 * 86_400)),
            ]),
        );
    });

    let summary = section_of(&mut app)
        .summary
        .expect("the Shows panel paints");

    assert_eq!(
        summary.tabs[0].count, 2,
        "the Recent tab counts the last seven days' episodes"
    );
    let recent_rows: Vec<&str> = summary.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        recent_rows,
        ["shows-recent:ep-new", "shows-recent:ep-old"],
        "episodes older than seven days are omitted from Recent"
    );
}

/// Contract (design D5, D6; change `shows-hero-season-sections` design D3): the
/// series Hero's body is its seasons tracklist, one instance per series, and it
/// keys each episode leaf by the bare episode id, which is the value the body's
/// commands name.
#[test]
fn the_series_hero_body_keys_its_rows_by_the_bare_episode_id() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let hero = series_hero_of(&mut app);

    let GuiHeroBodyFrame::Tracklist { list, .. } = hero.body else {
        panic!("the series Hero paints its seasons body");
    };
    assert_eq!(list.id.to_string(), "shows-hero:series-a");
    let leaves: Vec<&str> = list
        .rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Leaf)
        .map(|row| row.key.as_str())
        .collect();
    assert_eq!(leaves, ["ep-1", "ep-2"]);
}

/// Contract (design D5): the body marks the row of the episode playing at the
/// playhead, and only that row.
#[test]
fn the_workspace_marks_the_playing_episode_row() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();
    let mut playing = make_item("Pilot", "Episode");
    playing.id = "ep-1".into();
    app.adopt_playing_queue_items_with_active_for_test(
        vec![mbv_queue::QueueItem::Emby(Box::new(playing))],
        0,
        0,
    );
    app.edit_player_status_for_test(|status| {
        status.active = true;
        status.current_idx = 0;
    });

    let hero = series_hero_of(&mut app);

    let GuiHeroBodyFrame::Tracklist { list, .. } = hero.body else {
        panic!("the series Hero paints its seasons body");
    };
    let marks: Vec<&str> = list
        .rows
        .iter()
        .filter(|row| row.playing)
        .map(|row| row.key.as_str())
        .collect();
    assert_eq!(
        marks,
        ["ep-1"],
        "the playing episode's row alone carries the mark"
    );
}

/// Contract (Hero look audit): a series Hero, which holds a Workspace of many
/// episodes, paints Shuffle between Play and Enqueue.
#[test]
fn the_series_hero_offers_shuffle_between_play_and_enqueue() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let hero = series_hero_of(&mut app);

    let ids: Vec<&str> = hero
        .actions
        .iter()
        .map(|action| action.id.as_str())
        .collect();
    assert_eq!(ids, ["play", "shuffle", "enqueue"]);
}
