//! The Shows destination's neutral frames (`gui-component-architecture` task
//! 13.2, design D6 and D5). These tests hold functionality alone: the keys the
//! rows are addressed by, and the state a frame maps onto them. Labels, cell
//! layout, and row shape are the window's look, which changes often, so no test
//! pins them. The fixtures seed a stub `App` alone, so no Service, worker, or
//! mock transport runs.

use super::*;
use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::list::{GuiRowKey, GuiRowRole};
use crate::gui_core::test_support::{gui_tv_select_series, with_stub_gui};
use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_queue::ServiceKind;
use mbv_ui_model::browse::{BrowseLevel, BrowseResting, SeriesDetail, ServerRows};
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;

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

/// Contract: the tree lists Recent, Upcoming, and Favourites and then one row
/// for each series letter, with Recent seeded open. It addresses every row by
/// the id it stands for, never by its position.
#[test]
fn the_tree_lists_the_sections_before_the_letters_with_recent_open() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let list = section_of(&mut app).list;

    let keys: Vec<&str> = list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "shows-section:recent",
            "shows-section:upcoming",
            "shows-section:favourites",
            "shows-section:letter-A",
            "shows-series:series-a",
            "shows-season:series-a:season-1",
            "shows-episode:ep-1",
            "shows-episode:ep-2",
            "shows-season:series-a:season-2",
            "shows-section:letter-B",
            "shows-series:series-b",
        ]
    );
    assert_eq!(
        list.open_seed.as_ref().map(GuiRowKey::as_str),
        Some("shows-section:recent")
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
