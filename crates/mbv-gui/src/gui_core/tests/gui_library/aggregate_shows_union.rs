//! Tests of an aggregate TV Shows destination's All series union (change
//! `aggregate-libraries` design D4, tasks 5.2 and 5.3): the checked members'
//! series roots form one list in the single-library name order, the All list
//! carries the member selector, checking a member narrows the tree, and a
//! series of a non-lead member selects and loads through the destination. The
//! member roots are seeded as landed levels, so the union tests leave the
//! process; the selection tests answer their one fetch over the in-memory mock
//! transport.

use super::*;
use crate::gui_core::gui_library::GuiSectionRequest;
use mbv_queue::TvContentMode;

/// A series row of a member's All series root.
fn series_item(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Series");
    item.id = id.to_string();
    item
}

/// A browse level over `items` resting in the All series mode, hanging off
/// `parent_id`.
fn all_level(parent_id: &str, title: &str, items: Vec<EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: parent_id.to_string(),
        title: title.to_string(),
        items,
        rows: ServerRows::new(0),
        resting: BrowseResting::new(0, 0),
        item_types: Some("Series".to_string()),
        unplayed_only: false,
        sort_by: "SortName".to_string(),
        sort_order: "Ascending".to_string(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: Some(TvContentMode::All),
        music_grouping: None,
    }
}

/// A stub `App` whose catalog holds two Shows libraries that aggregate at
/// index 0.
fn app_with_tv_members() -> App {
    let mut app = make_app_stub();
    for (id, name) in [("lib-tv-a", "First"), ("lib-tv-b", "Second")] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.to_string();
        library.collection_type = "tvshows".to_string();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app.seed_active_tab_for_test(TabSelection::EmbyLibrary(0));
    app
}

/// Land both members' All series roots, each in its own order, so the union's
/// own order is the assertion: the first member holds Beta and Delta, the
/// second Alpha and Charlie.
fn seed_member_roots(app: &mut App) {
    app.edit_library_for_test(0, |library| {
        library.tv_content_mode = Some(TvContentMode::All);
        library.nav_stack.push(all_level(
            "lib-tv-a",
            "First",
            vec![
                series_item("series-b", "Beta"),
                series_item("series-d", "Delta"),
            ],
        ));
    });
    app.edit_library_for_test(1, |library| {
        library.tv_content_mode = Some(TvContentMode::All);
        library.nav_stack.push(all_level(
            "lib-tv-b",
            "Second",
            vec![
                series_item("series-a", "Alpha"),
                series_item("series-c", "Charlie"),
            ],
        ));
    });
}

/// The tree's series ids, in paint order.
fn tree_ids(projection: &GuiShowsProjection) -> Vec<&str> {
    projection
        .series
        .iter()
        .map(|series| series.id.as_str())
        .collect()
}

/// Under All, the two members' series roots merge into one list in the
/// single-library name order, never concatenated in library order.
#[test]
fn two_members_series_roots_merge_into_one_name_order() {
    let mut app = app_with_tv_members();
    seed_member_roots(&mut app);

    let projection = gui_shows_projection(&mut app, 0);

    assert_eq!(
        tree_ids(&projection),
        ["series-a", "series-b", "series-c", "series-d"],
        "the union is one list in name order"
    );
    assert!(!projection.loading, "both members' roots landed");
}

/// The aggregate All list carries the member selector over the destination's
/// lead, starting on All.
#[test]
fn an_aggregate_shows_list_carries_the_member_selector() {
    let mut app = app_with_tv_members();
    seed_member_roots(&mut app);

    let projection = gui_shows_projection(&mut app, 0);

    let collections = projection
        .collections
        .expect("the aggregate destination carries the member selector");
    assert_eq!(collections.target, GuiCollectionTarget::EmbyLibraries(0));
    assert!(collections.all, "the aggregate starts on All");
}

/// Checking one member narrows the tree to that member's series.
#[test]
fn checking_one_member_narrows_the_tree() {
    let mut app = app_with_tv_members();
    seed_member_roots(&mut app);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: "lib-tv-b".to_string(),
        },
    );
    let projection = gui_shows_projection(&mut app, 0);

    assert_eq!(
        tree_ids(&projection),
        ["series-a", "series-c"],
        "only the checked member's series remain"
    );
}

/// A stub `App` whose two Shows libraries aggregate over a client the mock
/// transport answers, so a selection's detail fetch lands nowhere real.
fn app_with_tv_members_and_client(http: &MockHttp) -> App {
    let mut app = app_with_tv_members();
    let mut config = app.config_for_test(|config| config.clone());
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .cached_emby_client_for_test()
        .expect("the installed setup holds a client")
        .with_test_agent(http.agent());
    app.adopt_ready_emby_client_for_test(client);
    app
}

/// A series row of a non-lead member selects and starts its detail fetch
/// (task 5.2): the union's row is as live as the lead's.
#[test]
fn a_non_lead_series_select_starts_its_detail_fetch() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(
        "ParentId=series-a",
        200,
        r#"{"Items":[],"TotalRecordCount":0}"#,
    );
    let mut app = app_with_tv_members_and_client(&http);
    seed_member_roots(&mut app);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Row {
            dest: GuiRowDestination::Shows { lib_idx: 0 },
            verb: GuiRowVerb::Select,
            id: "series-a".to_string(),
        },
    );

    assert!(
        app.series_detail_loading("series-a"),
        "the non-lead member's series starts its detail load"
    );
}

/// A season of a non-lead member's selected series starts its episode fetch
/// (task 5.2): the dependent load follows the union's selection.
#[test]
fn a_non_lead_series_season_select_starts_its_episode_fetch() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(
        "ParentId=season-a",
        200,
        r#"{"Items":[],"TotalRecordCount":0}"#,
    );
    let mut app = app_with_tv_members_and_client(&http);
    seed_member_roots(&mut app);
    let mut season = make_item("Season 1", "Season");
    season.id = "season-a".to_string();
    app.seed_series_detail_for_test(
        "series-a",
        SeriesDetail {
            seasons: vec![season],
            episodes: std::collections::HashMap::new(),
        },
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Row {
            dest: GuiRowDestination::Shows { lib_idx: 0 },
            verb: GuiRowVerb::Select,
            id: "series-a".to_string(),
        },
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowsSelectSeason {
            lib_idx: 0,
            season_id: "season-a".to_string(),
        },
    );

    assert!(
        app.series_season_loading("series-a", "season-a"),
        "the non-lead member's season starts its episode load"
    );
}

/// One episode of a member's New shelf, dated by `date_added` as the TV
/// Latest fetch returns it.
fn new_episode(id: &str, series: &str, date_added: &str) -> EmbyItem {
    let mut item = make_item("Episode", "Episode");
    item.id = id.to_string();
    item.series_name = series.to_string();
    item.date_added = date_added.to_string();
    item
}

/// One premiere of a member's Upcoming shelf.
fn premiere(series_id: &str, series_name: &str, date: &str) -> mbv_emby_model::UpcomingPremiere {
    mbv_emby_model::UpcomingPremiere {
        series_id: mbv_ids::ItemId::new(series_id),
        series_name: series_name.into(),
        season: Some(1),
        episode: Some(1),
        title: "Pilot".into(),
        premiere_date: date.into(),
    }
}

/// Seed each member's New shelf with one episode, dated so the union's order
/// is the assertion.
fn seed_member_new_shelves() {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.shows_new.insert(
            "lib-tv-a".into(),
            GuiSectionRequest::Landed(vec![new_episode(
                "ep-a",
                "Alpha",
                "2026-11-10T00:00:00.0000000Z",
            )]),
        );
        gui.shows_new.insert(
            "lib-tv-b".into(),
            GuiSectionRequest::Landed(vec![new_episode(
                "ep-b",
                "Beta",
                "2026-11-05T00:00:00.0000000Z",
            )]),
        );
    });
}

/// Set the aggregate destination's active view.
fn set_view(app: &mut App, view: GuiLibraryView) {
    apply_gui_library_command(app, GuiLibraryCommand::LibrarySetView { lib_idx: 0, view });
}

/// The projection's flat row ids, in paint order.
fn row_ids(projection: &GuiShowsProjection) -> Vec<&str> {
    projection.rows.iter().map(|row| row.id.as_str()).collect()
}

/// Under All, the two members' New rows appear in one list (task 5.3), and the
/// selector that narrows them paints beside the view dropdown.
#[test]
fn two_members_new_rows_appear_in_one_list_under_all() {
    let mut app = app_with_tv_members();
    seed_member_new_shelves();
    set_view(&mut app, GuiLibraryView::New);

    let projection = gui_shows_projection(&mut app, 0);

    assert_eq!(row_ids(&projection), ["ep-a", "ep-b"]);
    assert!(
        projection.collections.is_some(),
        "the aggregate New list carries the member selector"
    );
}

/// Checking one member removes the other member's New rows (task 5.3).
#[test]
fn checking_one_member_removes_the_others_new_rows() {
    let mut app = app_with_tv_members();
    seed_member_new_shelves();
    set_view(&mut app, GuiLibraryView::New);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: "lib-tv-b".to_string(),
        },
    );

    let projection = gui_shows_projection(&mut app, 0);

    assert_eq!(row_ids(&projection), ["ep-b"]);
}

/// Under All, the two members' Upcoming rows appear in one list, and checking
/// one member narrows them (task 5.3); the selector paints beside the view
/// dropdown.
#[test]
fn two_members_upcoming_rows_appear_under_all_and_checking_narrows_them() {
    let mut app = app_with_tv_members();
    app.seed_tv_upcoming_snapshot_for_test(
        "lib-tv-a",
        vec![premiere(
            "series-a",
            "Alpha",
            "2026-12-01T00:00:00.0000000Z",
        )],
    );
    app.seed_tv_upcoming_snapshot_for_test(
        "lib-tv-b",
        vec![premiere("series-b", "Beta", "2026-12-02T00:00:00.0000000Z")],
    );
    set_view(&mut app, GuiLibraryView::Upcoming);

    let all = gui_shows_projection(&mut app, 0);
    let titles: Vec<&str> = all.rows.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(titles, ["Alpha", "Beta"]);
    assert!(
        all.collections.is_some(),
        "the aggregate Upcoming list carries the member selector"
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: "lib-tv-b".to_string(),
        },
    );
    let checked = gui_shows_projection(&mut app, 0);
    let titles: Vec<&str> = checked.rows.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Beta"],
        "only the checked member's premiere remains"
    );
}

/// A row the checked set filtered out never resolves as current (task 5.3):
/// the New row of an unchecked member names no item, so no play or select
/// treats it as live.
#[test]
fn an_unchecked_members_new_row_does_not_resolve_as_current() {
    let mut app = app_with_tv_members();
    seed_member_new_shelves();
    set_view(&mut app, GuiLibraryView::New);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: "lib-tv-b".to_string(),
        },
    );

    let filtered = crate::gui_core::test_support::stub_gui_state(|gui| {
        crate::gui_core::gui_library::shows_projection::shows_item(&app, gui, 0, "ep-a")
    });
    let kept = crate::gui_core::test_support::stub_gui_state(|gui| {
        crate::gui_core::gui_library::shows_projection::shows_item(&app, gui, 0, "ep-b")
    });

    assert!(
        filtered.is_none(),
        "the unchecked member's row resolves nothing"
    );
    assert!(kept.is_some(), "the checked member's row still resolves");
}
