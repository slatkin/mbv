//! Tests of the GUI Library's Shows data path (add-gui-library-panel design
//! D12, row 7.1): the All series mode's root load lands the series rows, a
//! selected series' detail and a selected season's episodes land in the
//! series cache, and the Latest and Upcoming modes land their snapshots
//! through the App-side event arms. The Emby boundary is the in-memory mock
//! transport, so no request leaves the process and no worker outlives the
//! assertion.

use super::*;
use mbv_queue::ServiceKind;

use crate::gui_core::gui_library::GuiSectionRequest;
use mbv_net::mock_http::MockHttp;
use mbv_queue::TvContentMode;
use mbv_ui_model::browse::{BrowseResting, ServerRows};

const TV_ID: &str = "lib-tv";

/// A series row of the All series root level.
fn series_item(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Series");
    item.id = id.to_string();
    item
}

/// A browse level over `items`, hanging off `parent_id`.
fn level(parent_id: &str, title: &str, items: Vec<EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: parent_id.to_string(),
        title: title.to_string(),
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

/// A stub `App` whose Emby runtime holds a client over `http`, with a Shows
/// library active: the root level exists and is empty, as a first open finds
/// it before its mode's load lands, with no resolved TV mode yet.
fn tv_app(http: &MockHttp) -> App {
    let mut app = make_app_stub();
    let mut config = app.config_for_test(|config| config.clone());
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .cached_emby_client_for_test()
        .expect("the installed setup holds a client")
        .with_test_agent(http.agent());
    app.adopt_ready_emby_client_for_test(client);
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = TV_ID.into();
    library.collection_type = "tvshows".into();
    let mut tab = LibraryTab::new(library);
    tab.library_total = Some(0);
    tab.nav_stack.push(level(TV_ID, "Shows", Vec::new()));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// Mark the library's section lists as already requested, so an open starts the
/// series root fetch alone and the scripted answer and the one lib event are its.
fn hold_section_fetches(app: &mut App) {
    app.seed_tv_upcoming_snapshot_for_test(TV_ID, Vec::new());
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.shows_new.insert(
            TV_ID.to_string(),
            crate::gui_core::gui_library::GuiSectionRequest::Landed(Vec::new()),
        );
        gui.favourites.insert(
            TV_ID.to_string(),
            crate::gui_core::gui_library::GuiSectionRequest::Requesting,
        );
    });
}

/// Drain one fetch completion, the Client drain's own path: the event rides
/// the lib channel exactly as the fetch worker sends it, and
/// `App::drain_lib_event`'s handler applies the App-side half.
fn land(app: &mut App) {
    let event = app
        .recv_lib_event_within_for_test(Duration::from_secs(2))
        .expect("the fetch completed");
    app.handle_lib_event(event, None);
}

/// The root level's item ids, in order.
fn root_ids(app: &App) -> Vec<String> {
    app.libs_for_test()[0]
        .nav_stack
        .last()
        .expect("the root level exists")
        .items
        .iter()
        .map(|item| item.id.clone())
        .collect()
}

/// Opening the Shows library lands the series list on the App (row 7.1,
/// contract a; gui-collection-dropdown design D8): the GUI's one view mode is
/// the TUI's own `apply_tv_letter_mode` load of All, whatever the TUI's default
/// resolution or a restored position chose, and the mocked transport answers
/// its refresh.
#[test]
fn opening_shows_in_all_mode_lands_the_series_root_rows() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(
        200,
        r#"{"Items":[{"Id":"series-a","Name":"Alfred","Type":"Series"},{"Id":"series-b","Name":"Bridgerton","Type":"Series"}],"TotalRecordCount":2}"#,
    );
    let mut app = tv_app(&http);

    hold_section_fetches(&mut app);
    gui_tv_open(&mut app, 0);
    land(&mut app);

    assert_eq!(
        root_ids(&app),
        ["series-a".to_string(), "series-b".to_string()],
        "the series root rows land on the App"
    );
    let root = &app.libs_for_test()[0].nav_stack[0];
    assert!(!root.loading);
    assert_eq!(
        root.tv_content_mode.as_ref(),
        Some(&TvContentMode::All),
        "the GUI Shows destination opens on the series list"
    );
}

/// Selecting a series lands its seasons in `series_detail_cache`, and the
/// detail's landing starts the in-view loader, whose loads bring the seasons'
/// episodes (row 7.1, contract b; change `shows-hero-season-sections` D8): the
/// detail trigger the presenting Client's workspace push owns starts App-side,
/// and the episodes follow it with no further press. A tree season press starts
/// no load of its own (design D9).
#[test]
fn selecting_a_series_lands_its_seasons_and_their_episodes_through_the_loader() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(
        "ParentId=series-a",
        200,
        r#"{"Items":[{"Id":"season-1","Name":"Season 1","Type":"Season"},{"Id":"season-2","Name":"Season 2","Type":"Season"}],"TotalRecordCount":2}"#,
    );
    http.respond_when(
        "ParentId=season-1",
        200,
        r#"{"Items":[{"Id":"ep-1a","Name":"Episode one","Type":"Episode"},{"Id":"ep-1b","Name":"Episode two","Type":"Episode"}],"TotalRecordCount":2}"#,
    );
    http.respond_when(
        "ParentId=season-2",
        200,
        r#"{"Items":[{"Id":"ep-2a","Name":"Episode three","Type":"Episode"}],"TotalRecordCount":1}"#,
    );
    let mut app = tv_app(&http);
    app.edit_library_for_test(0, |library| {
        library.nav_stack[0].items = vec![series_item("series-a", "Alfred")];
    });
    // The series list is already the library's mode, so the select asks for no
    // root load and the scripted answers belong to the detail fetch alone.
    app.edit_library_for_test(0, |library| {
        library.tv_content_mode = Some(TvContentMode::All);
    });

    gui_tv_select_series(&mut app, 0, "series-a");
    // The quiet detail completion, whose landing starts both seasons' fetches.
    land_through_gui(&mut app);
    land(&mut app);
    land(&mut app);

    let detail = app
        .series_detail("series-a")
        .expect("the series detail landed");
    let seasons: Vec<&str> = detail
        .seasons
        .iter()
        .map(|season| season.id.as_str())
        .collect();
    assert_eq!(seasons, ["season-1", "season-2"]);
    let episodes: Vec<&str> = detail.episodes["season-1"]
        .iter()
        .map(|episode| episode.id.as_str())
        .collect();
    assert_eq!(
        episodes,
        ["ep-1a", "ep-1b"],
        "the first season's episodes load with no further press"
    );
    let second: Vec<&str> = detail.episodes["season-2"]
        .iter()
        .map(|episode| episode.id.as_str())
        .collect();
    assert_eq!(
        second,
        ["ep-2a"],
        "every season the loader started brings its own episodes"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| {
            gui.tv_shows[&0].series_id.saved().cloned()
        })
        .as_deref(),
        Some("series-a")
    );
}

/// A TV app on the All root with `series-a` selected and its detail cached: the
/// named seasons, none with a landed episode list.
fn selected_series_app(http: &MockHttp, season_ids: &[&str]) -> App {
    let mut app = tv_app(http);
    // The destination's settled root mode: the open step forces All before
    // any frame pass runs, so the frame ensure starts no root reload here.
    app.edit_library_for_test(0, |library| {
        library.tv_content_mode = Some(TvContentMode::All);
        library.nav_stack[0].items = vec![series_item("series-a", "Alfred")];
    });
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.tv_shows
            .entry(0)
            .or_default()
            .series_id
            .set("series-a".into());
    });
    let seasons = season_ids
        .iter()
        .map(|id| {
            let mut season = make_item(id, "Season");
            season.id = (*id).into();
            season
        })
        .collect();
    app.seed_series_detail_for_test(
        "series-a",
        SeriesDetail {
            seasons,
            episodes: std::collections::HashMap::new(),
        },
    );
    app
}

/// Answer `series-a`'s detail with one season row per id, in the order given.
fn respond_with_series_seasons(http: &MockHttp, season_ids: &[&str]) {
    let seasons: Vec<String> = season_ids
        .iter()
        .map(|id| format!(r#"{{"Id":"{id}","Name":"{id}","Type":"Season"}}"#))
        .collect();
    http.respond_when(
        "ParentId=series-a",
        200,
        &format!(
            r#"{{"Items":[{}],"TotalRecordCount":{}}}"#,
            seasons.join(","),
            seasons.len()
        ),
    );
}

/// Answer each season's own episode fetch with one episode.
fn respond_with_season_episodes(http: &MockHttp, season_ids: &[&str]) {
    for id in season_ids {
        http.respond_when(
            &format!("ParentId={id}"),
            200,
            r#"{"Items":[{"Id":"ep","Name":"Episode","Type":"Episode"}],"TotalRecordCount":1}"#,
        );
    }
}

/// A Shows app whose All list holds `series-a` and whose Hero shows it, with no
/// detail cached and no in-view report sent: the Hero alone is what the loader
/// has to start the seasons from.
fn shown_series_app(http: &MockHttp) -> App {
    let mut app = tv_app(http);
    app.edit_library_for_test(0, |library| {
        library.tv_content_mode = Some(TvContentMode::All);
        library.nav_stack[0].items = vec![series_item("series-a", "Alfred")];
    });
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.tv_shows
            .entry(0)
            .or_default()
            .series_id
            .set("series-a".into());
    });
    app
}

/// The seasons of `series-a` the loader runs a fetch for, in season order.
fn loading_seasons(app: &App, season_ids: &[&str]) -> Vec<String> {
    season_ids
        .iter()
        .filter(|id| app.series_season_loading("series-a", id))
        .map(|id| (*id).to_string())
        .collect()
}

/// The six seasons the limit test shows: more than `SHOWS_OPEN_LOAD_LIMIT`, so
/// the loader's bound shows.
const SIX_SEASONS: [&str; 6] = [
    "season-1", "season-2", "season-3", "season-4", "season-5", "season-6",
];

/// A shown series' seasons load through the in-view loader, and no more than its
/// limit runs at once (change `shows-hero-season-sections` D8, the requirement
/// "The series Hero body loads every season's episodes"): the quiet detail
/// landing starts the seasons with no press, in season order, and each landing
/// starts the next waiting season instead of the pass repeating on every frame.
/// The tree reports no open row here, so the Hero's own source is what starts
/// them.
#[test]
fn a_shown_series_seasons_load_within_the_loader_limit_and_each_landing_starts_the_next() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    respond_with_series_seasons(&http, &SIX_SEASONS);
    respond_with_season_episodes(&http, &SIX_SEASONS);
    let mut app = shown_series_app(&http);

    // The pass starts the Hero series' detail alone; its landing starts the
    // seasons.
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Shows { lib_idx: 0 },
    );
    land_through_gui(&mut app);

    assert_eq!(
        loading_seasons(&app, &SIX_SEASONS),
        ["season-1", "season-2", "season-3", "season-4"],
        "the detail landing starts the loader's limit of seasons, in season order"
    );
    assert!(
        !app.series_season_loading("series-a", "season-5"),
        "the seasons past the limit wait their turn"
    );

    land_through_gui(&mut app);

    assert_eq!(
        loading_seasons(&app, &SIX_SEASONS).len(),
        crate::gui_core::gui_library::shows_open_loads::SHOWS_OPEN_LOAD_LIMIT,
        "one landing frees one slot, so no more than the limit ever runs at once"
    );
    assert!(
        app.series_season_loading("series-a", "season-5"),
        "the landing starts the next waiting season"
    );
    assert!(
        !app.series_season_loading("series-a", "season-6"),
        "the season after it still waits its turn"
    );
}

/// A failed season is neither cached as landed nor retried until a later
/// trigger (change `shows-hero-season-sections` D8): the failure stores no empty
/// episode list and raises no `SeriesContentChanged` effect, so a sustained
/// outage retries at nothing, and the next report's pump asks again.
#[test]
fn a_failed_season_is_not_cached_and_waits_for_the_next_report() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=season-1", 500, "Error");
    let mut app = selected_series_app(&http, &["season-1"]);

    report_open_series(&mut app, &["series-a"]);
    assert!(
        app.series_season_loading("series-a", "season-1"),
        "the report's pump starts the shown series' season"
    );

    land_through_gui(&mut app);

    assert!(
        !app.series_detail("series-a")
            .expect("the detail landed")
            .episodes
            .contains_key("season-1"),
        "a failed season caches no empty episode list"
    );
    assert!(
        !app.series_season_loading("series-a", "season-1"),
        "the failed load frees its slot"
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "the failure starts no retry of its own"
    );

    report_open_series(&mut app, &["series-a"]);

    assert!(
        app.series_season_loading("series-a", "season-1"),
        "the next report's pump asks for the failed season again"
    );
}

/// A failed Upcoming fetch clears the waiting root level's loading flag and
/// marks the request `Failed` (row 7.1, contract c): the event rides the lib
/// channel — no worker, and no live retry behind it — and the App-side arm
/// the GUI's drain runs applies it.
#[test]
fn a_failed_upcoming_fetch_clears_the_waiting_levels_loading_mark() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = tv_app(&MockHttp::new());
    app.edit_library_for_test(0, |library| {
        let root = &mut library.nav_stack[0];
        root.tv_content_mode = Some(TvContentMode::Upcoming);
        root.loading = true;
    });
    app.send_lib_event_for_test(LibEvent::ModelContent(
        ModelContentEvent::TvUpcomingSnapshotFailed {
            library_id: TV_ID.to_string(),
        },
    ));

    while app.drain_lib_event() {}

    assert!(
        app.tv_upcoming_fetch_failed(TV_ID),
        "the failed fetch is the retryable mark a later pill reselect retries"
    );
    assert!(
        !app.libs_for_test()[0].nav_stack[0].loading,
        "the waiting level's loading flag unsets"
    );
}

/// The shared landing path's default-mode resolution replaces the first
/// landed series root with the Latest episodes list (`resolve_tv_content_mode`'s
/// any-size Latest default), and the GUI Shows destination projects only
/// Series rows, so a launch restored onto Shows paints a blank tree until a
/// destination click forces the All list (the live defect of 2026-11-18: the
/// launch logged `browse.items.loaded` and `hero=false` until the first
/// `OpenDestination` click). The frame ensure must reload a settled root in
/// any other mode as the All series list, once.
#[test]
fn the_frame_ensure_reloads_a_latest_root_as_the_all_series_list() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(
        200,
        r#"{"Items":[{"Id":"series-a","Name":"Alfred","Type":"Series"},{"Id":"series-b","Name":"Bridgerton","Type":"Series"}],"TotalRecordCount":2}"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"ep-1a","Name":"Episode one","Type":"Episode"}],"TotalRecordCount":1}"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"series-a","Name":"Alfred","Type":"Series"},{"Id":"series-b","Name":"Bridgerton","Type":"Series"}],"TotalRecordCount":2}"#,
    );
    let mut app = tv_app(&http);
    // The live launch shape: no root level and no captured total, as the
    // destination opens before any browse fetch has run.
    app.edit_library_for_test(0, |library| {
        library.nav_stack.clear();
        library.library_total = None;
    });

    // The launch open step pushes the root and starts its fetch.
    app.activate_library_position(0);
    land(&mut app);

    // The landing's default-mode resolution swaps the landed series for the
    // Latest episodes list, and that fetch's completion settles it.
    assert_eq!(
        app.libs_for_test()[0].tv_content_mode.as_ref(),
        Some(&TvContentMode::Latest),
        "the first landing resolves the library's default TV mode"
    );
    land(&mut app);
    assert_eq!(
        crate::gui_core::test_support::gui_shows_projection(&mut app, 0).series,
        Vec::new(),
        "a settled Latest root projects no series row, the blank tree"
    );

    // The frame ensure reloads the root as the All series list, once: the
    // second pass finds the All list and starts no second request.
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Shows { lib_idx: 0 },
    );
    land(&mut app);
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Shows { lib_idx: 0 },
    );

    assert_eq!(
        crate::gui_core::test_support::gui_shows_projection(&mut app, 0)
            .series
            .iter()
            .map(|series| series.id.as_str())
            .collect::<Vec<_>>(),
        ["series-a", "series-b"],
        "the All series list the destination presents paints after the reload"
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "a settled All root starts no second request"
    );
}

/// The six open series a Shows in-view loader test reports, in paint order:
/// more rows than `SHOWS_OPEN_LOAD_LIMIT`, so the loader's bound shows.
const SIX_OPEN_SERIES: [&str; 6] = [
    "series-1", "series-2", "series-3", "series-4", "series-5", "series-6",
];

/// Answer every fetch of `series_ids` with one empty detail: each request
/// carries its series as its `ParentId`, so the answers follow their own path
/// whatever order the workers arrive in.
fn respond_with_empty_detail(http: &MockHttp, series_ids: &[&str]) {
    for series_id in series_ids {
        http.respond_when(
            &format!("ParentId={series_id}"),
            200,
            r#"{"Items":[],"TotalRecordCount":0}"#,
        );
    }
}

/// Report `series` as the open rows the Shows list paints in view (design D5),
/// with every season row closed.
fn report_open_series(app: &mut App, series: &[&str]) {
    apply_gui_library_command(
        app,
        GuiLibraryCommand::ShowsOpenInView {
            lib_idx: 0,
            series: series.iter().map(|id| (*id).to_string()).collect(),
            seasons: Vec::new(),
        },
    );
}

/// Land one queued series event through the GUI core's own drain
/// (`GuiCore::drain_lib_event`): the App-side half and the store effect the
/// landing raises both apply, as the GUI tick's drain does. The event rides
/// the lib channel exactly as the fetch worker sends it.
fn land_through_gui(app: &mut App) {
    let event = app
        .recv_lib_event_within_for_test(Duration::from_secs(2))
        .expect("the detail fetch completed");
    stub_gui_state(|gui| app.handle_lib_event(event, Some(gui)));
}

/// A six-series report starts the loader's limit of detail fetches and no more
/// (design D5): the fifth and sixth open rows wait for a landing, so their
/// seasons arrive only once a slot frees.
#[test]
fn a_six_series_report_starts_exactly_four_detail_fetches() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    respond_with_empty_detail(&http, &SIX_OPEN_SERIES);
    let mut app = tv_app(&http);

    report_open_series(&mut app, &SIX_OPEN_SERIES);

    assert!(app.series_detail_loading("series-1"));
    assert!(app.series_detail_loading("series-2"));
    assert!(app.series_detail_loading("series-3"));
    assert!(app.series_detail_loading("series-4"));
    assert!(
        !app.series_detail_loading("series-5"),
        "the fifth open row waits for a landing"
    );
    assert!(
        !app.series_detail_loading("series-6"),
        "the sixth open row waits for a landing"
    );
}

/// One detail landing frees its slot and the loader starts the next open row
/// (design D5): the report's order decides which row waits, and the landing
/// reaches the loader through the GUI's own store seam.
#[test]
fn one_detail_landing_through_the_gui_drain_starts_the_fifth() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    respond_with_empty_detail(&http, &SIX_OPEN_SERIES);
    let mut app = tv_app(&http);
    report_open_series(&mut app, &SIX_OPEN_SERIES);

    land_through_gui(&mut app);

    assert!(
        app.series_detail_loading("series-5"),
        "the landing frees its slot for the next open row in report order"
    );
}

/// A row the next report drops never starts, even after a landing frees a slot
/// (spec "A row scrolled past"): the report, not the earlier one, decides what
/// the loader starts, so the row that scrolled out of view loads nothing.
#[test]
fn a_series_dropped_from_the_report_before_its_fetch_starts_never_starts() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    respond_with_empty_detail(&http, &SIX_OPEN_SERIES);
    let mut app = tv_app(&http);
    report_open_series(&mut app, &SIX_OPEN_SERIES);

    report_open_series(
        &mut app,
        &["series-1", "series-2", "series-3", "series-4", "series-6"],
    );

    assert!(
        !app.series_detail_loading("series-5"),
        "the row the newer report dropped starts nothing while the loader is full"
    );

    land_through_gui(&mut app);

    assert!(
        app.series_detail_loading("series-6"),
        "the newer report's next row takes the freed slot"
    );
    assert!(
        !app.series_detail_loading("series-5"),
        "the dropped row never starts"
    );
}

/// An open season whose series detail is cached and whose episodes are missing
/// starts its episode fetch through the loader (design D5): the season needs no
/// detail fetch first, and no pick precedes it.
#[test]
fn an_open_season_of_a_cached_series_starts_its_episode_fetch() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(
        "ParentId=season-1",
        200,
        r#"{"Items":[],"TotalRecordCount":0}"#,
    );
    let mut app = tv_app(&http);
    let mut season = make_item("Season 1", "Season");
    season.id = "season-1".into();
    app.seed_series_detail_for_test(
        "series-1",
        SeriesDetail {
            seasons: vec![season],
            episodes: std::collections::HashMap::new(),
        },
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowsOpenInView {
            lib_idx: 0,
            series: Vec::new(),
            seasons: vec![("series-1".to_string(), "season-1".to_string())],
        },
    );

    assert!(
        app.series_season_loading("series-1", "season-1"),
        "the open season's episodes load without a pick"
    );
}

/// A report naming only a one-season series starts that season's episode load
/// once the detail lands (change `tree-list-visual-hierarchy` design D9): the
/// tree flattens such a series into the season's episodes, so no season row is
/// painted to report, and the landing's own pump starts the season.
#[test]
fn a_report_naming_a_one_season_series_starts_its_season_after_the_detail_lands() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    respond_with_series_seasons(&http, &["season-1"]);
    respond_with_season_episodes(&http, &["season-1"]);
    let mut app = tv_app(&http);

    report_open_series(&mut app, &["series-a"]);
    land_through_gui(&mut app);

    assert!(
        app.series_season_loading("series-a", "season-1"),
        "the flattened series' one season loads when its detail lands"
    );
}

/// A failed in-view detail load caches nothing and starts no retry until the
/// next report (PR 1065 review, finding 1): the failure raises no
/// `SeriesContentChanged` effect, so a sustained outage retries no open row
/// without backoff, and the cache never holds the empty detail the pick path's
/// first-load fallback would store. The next report's pump restarts the load.
#[test]
fn a_failed_in_view_detail_load_caches_nothing_and_waits_for_the_next_report() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=series-1", 500, "Error");
    let mut app = tv_app(&http);
    report_open_series(&mut app, &["series-1"]);

    land_through_gui(&mut app);

    assert!(
        app.series_detail_snapshot("series-1").is_none(),
        "a failed in-view load stores no empty detail"
    );
    assert!(
        !app.series_detail_loading("series-1"),
        "the failed load frees its loader slot"
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "the failure starts no retry until the next report or landing"
    );

    report_open_series(&mut app, &["series-1"]);

    assert!(
        app.series_detail_loading("series-1"),
        "the next report's pump restarts the failed load"
    );
}

/// A failed Recent refetch keeps the landed rows (gui-list-header-buttons design
/// D8): the store keeps the list it already held, so a refresh that fails
/// never empties the painted rows. The Emby boundary is the mock transport and
/// the result lands through the GUI's own client-event drain.
#[test]
fn a_failed_recent_refetch_keeps_the_landed_rows() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = tv_app(&http);
    let mut episode = make_item("Episode one", "Episode");
    episode.id = "ep-old".into();
    episode.date_added = crate::gui_core::test_support::date_added_secs_ago(3600);
    stub_gui_state(|gui| {
        gui.shows_new
            .insert(TV_ID.to_string(), GuiSectionRequest::Landed(vec![episode]));
    });
    http.fail(std::io::ErrorKind::ConnectionRefused);

    stub_gui_state(|gui| {
        crate::gui_core::gui_library::refetch_shows_new(&mut app, gui, TV_ID.to_string());
    });
    crate::gui_core::test_support::wait_for_client_event(&mut app);

    assert_eq!(
        crate::gui_core::test_support::gui_shows_projection(&mut app, 0)
            .recent
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        ["ep-old"],
        "the failed refetch keeps the rows the store landed"
    );
}
