//! Tests of the GUI Library's refresh dispatcher (gui-list-header-buttons
//! design D7, row 6.2): one `Refresh` command, one site per destination kind,
//! and the observable mark each site leaves. A destination whose refresh keeps
//! a loaded value records the key it refetches in its in-flight set, so a
//! second press while that fetch runs starts nothing (design D8). A Shows
//! refresh marks stale the open rows the last in-view report names, so their
//! children reload in place, and starts no load for a row the report does not
//! name (spec "A tree refresh reloads the children of the open rows in view").
//! The Emby boundary is the in-memory mock transport, so no request leaves the
//! process.

use super::*;
use mbv_queue::ServiceKind;

use crate::bridge::frame::summary::GuiSummaryTab;
use crate::gui_core::gui_library::GuiSectionRequest;
use mbv_net::mock_http::MockHttp;
use mbv_ui_model::browse::{BrowseResting, ServerRows};

const MUSIC_ID: &str = "lib-music";
const MOVIES_ID: &str = "lib-movies";
const TV_ID: &str = "lib-tv";
const TV_B_ID: &str = "lib-tv-b";
const MOVIES_B_ID: &str = "lib-movies-b";
const MOVIES_C_ID: &str = "lib-movies-c";
const HIPHOP: &str = "grp-hiphop";

/// One destination whose refresh leaves a mark of its own (design D7, D8): the
/// destinations whose refetch records a key in an in-flight set, or marks a
/// fetch running.
#[derive(Clone, Copy, Debug)]
enum RefreshCase {
    /// A Music destination with a loaded group: the group key joins
    /// `music_albums_refreshing`.
    MusicGroup,
    /// A plain Emby library with a loaded root list: the library index joins
    /// `emby_roots_refreshing`.
    PlainEmbyRoot,
    /// A Shows destination: the library id joins `shows_new_refreshing`.
    ShowsRecent,
    /// A Shows destination: the Upcoming fetch is in flight.
    ShowsUpcoming,
    /// A Shows destination: the series root level the refresh refetches is
    /// loading.
    ShowsSeries,
}

impl RefreshCase {
    /// The mark this destination's refresh leaves, for the assertion message.
    const fn label(self) -> &'static str {
        match self {
            Self::MusicGroup => "the refreshed group's albums are in flight",
            Self::PlainEmbyRoot => "the refreshed root list is in flight",
            Self::ShowsRecent => "the refreshed Recent list is in flight",
            Self::ShowsUpcoming => "the Upcoming snapshot fetch is in flight",
            Self::ShowsSeries => "the refreshed root level is in flight",
        }
    }
}

/// A browse level hanging off `parent_id` over `items`.
fn level(parent_id: &str, items: Vec<EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: parent_id.to_string(),
        title: parent_id.to_string(),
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

/// A stub `App` whose Emby runtime holds a client over `http`.
fn app_with_emby_client(http: &MockHttp) -> App {
    let mut app = make_app_stub();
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

/// Script the library catalog that a Refresh reads first. `refresh_library_catalog`
/// fetches it on the test thread before the destination's own refetch, so an
/// unscripted request would block the test (the mock stalls it for an hour). The
/// answer names the `(id, name, collection type)` libraries the fixture pushed, in
/// the same order, so the rebuild keeps every tab and its index. The Continue
/// Watching half is answered empty.
fn script_library_catalog(http: &MockHttp, libraries: &[(&str, &str, &str)]) {
    let folders: Vec<serde_json::Value> = libraries
        .iter()
        .map(|(id, name, collection_type)| {
            serde_json::json!({"ItemId": id, "Name": name, "CollectionType": collection_type})
        })
        .collect();
    http.respond_when(
        "/Library/VirtualFolders",
        200,
        &serde_json::Value::Array(folders).to_string(),
    );
    http.respond_when("/Views", 200, r#"{"Items":[]}"#);
    http.respond_when("/Items/Resume", 200, r#"{"Items":[]}"#);
}

/// One item of `name` and `kind` with the stable id `id`.
fn item(id: &str, name: &str, kind: &str) -> EmbyItem {
    let mut item = make_item(name, kind);
    item.id = id.to_string();
    item
}

/// The Music destination of design D7: one group level over one group, the
/// group selected, and the group's album list landed.
fn music_app(http: &MockHttp) -> App {
    let mut app = app_with_emby_client(http);
    script_library_catalog(http, &[(MUSIC_ID, "Music", "music")]);
    app.seed_music_levels_for_test(&["group", "album"]);
    let mut library = make_item("Music", "CollectionFolder");
    library.id = MUSIC_ID.into();
    library.collection_type = "music".into();
    let mut group = item(HIPHOP, "Hip-Hop", "MusicArtist");
    group.is_folder = true;
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(MUSIC_ID, vec![group]));
    tab.nav_stack.push(level(HIPHOP, Vec::new()));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.seed_gui_music_albums_for_test(0, HIPHOP, &[("alb-one", "Album One")]);
    app
}

/// The plain Emby destination of design D7: a movies library whose root list
/// store holds one landed row.
fn plain_emby_app(http: &MockHttp) -> App {
    let mut app = app_with_emby_client(http);
    script_library_catalog(http, &[(MOVIES_ID, "Movies", "movies")]);
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = MOVIES_ID.into();
    library.collection_type = "movies".into();
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(MOVIES_ID, Vec::new()));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.seed_gui_emby_roots_for_test(0, vec![item("movie-one", "Movie One", "Movie")]);
    app
}

/// The plain Emby destination whose summary panel paints its favourites: a
/// `musicvideos` library, its root list and its favourites list both landed.
const SUMMARY_PLAIN_ID: &str = "lib-mixed";

/// The root listing's answer, as the root refetch lands it: one dated movie.
const ROOT_ONE_DATED_MOVIE: &str = r#"{"Items":[{"Id":"movie-one","Name":"Movie One","Type":"Movie","DateCreated":"2026-01-01T10:00:00.0000000Z"}],"TotalRecordCount":1}"#;

/// The favourites listing's answer: the same movie.
const FAVOURITES_ONE_MOVIE: &str =
    r#"{"Items":[{"Id":"movie-one","Name":"Movie One","Type":"Movie"}],"TotalRecordCount":1}"#;

/// The plain Emby destination of design D4 of `library-summary-panel`: a
/// `musicvideos` library whose root list and favourites list both landed, so its
/// summary panel paints Recent and Favourites.
fn summary_plain_app(http: &MockHttp) -> App {
    let mut app = app_with_emby_client(http);
    script_library_catalog(http, &[(SUMMARY_PLAIN_ID, "Mixed", "musicvideos")]);
    let mut library = make_item("Mixed", "CollectionFolder");
    library.id = SUMMARY_PLAIN_ID.into();
    library.collection_type = "musicvideos".into();
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(SUMMARY_PLAIN_ID, Vec::new()));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    let mut seeded = item("movie-one", "Movie One", "Movie");
    seeded.date_added = date_added_secs_ago(0);
    app.seed_gui_emby_roots_for_test(0, vec![seeded]);
    stub_gui_state(|gui| {
        gui.favourites.insert(
            SUMMARY_PLAIN_ID.to_string(),
            GuiSectionRequest::Landed(vec![item("movie-one", "Movie One", "Movie")]),
        );
    });
    app
}

/// The plain Emby summary panel's tabs, in paint order: the category and the
/// count its label trails.
fn panel_tabs(app: &mut App) -> Vec<(GuiSummaryTab, usize)> {
    with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the library paints its section")
        .summary
        .expect("the plain library paints its summary panel")
        .tabs
        .iter()
        .map(|tab| (tab.tab, tab.count))
        .collect()
}

/// An aggregate Movies destination over three member libraries, at index 0.
fn aggregate_movies_app(http: &MockHttp) -> App {
    let mut app = app_with_emby_client(http);
    script_library_catalog(
        http,
        &[
            (MOVIES_ID, "Movies", "movies"),
            (MOVIES_B_ID, "Movies B", "movies"),
            (MOVIES_C_ID, "Movies C", "movies"),
        ],
    );
    for (id, name) in [
        (MOVIES_ID, "Movies"),
        (MOVIES_B_ID, "Movies B"),
        (MOVIES_C_ID, "Movies C"),
    ] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.into();
        library.collection_type = "movies".into();
        let mut tab = LibraryTab::new(library);
        tab.nav_stack.push(level(id, Vec::new()));
        app.push_library_for_test(tab);
    }
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// An aggregate Shows destination over two member libraries, at index 0.
fn aggregate_shows_app(http: &MockHttp) -> App {
    let mut app = app_with_emby_client(http);
    script_library_catalog(
        http,
        &[(TV_ID, "Shows", "tvshows"), (TV_B_ID, "Shows B", "tvshows")],
    );
    for (id, name) in [(TV_ID, "Shows"), (TV_B_ID, "Shows B")] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.into();
        library.collection_type = "tvshows".into();
        let mut tab = LibraryTab::new(library);
        tab.nav_stack.push(level(id, Vec::new()));
        app.push_library_for_test(tab);
    }
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// Check one member of the aggregate destination at lead 0.
fn check_member(app: &mut App, library_id: &str) {
    apply_gui_library_command(
        app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: library_id.to_string(),
        },
    );
}

/// A Shows destination whose root level exists and is empty, as a first open
/// finds it.
fn shows_app(http: &MockHttp) -> App {
    let mut app = app_with_emby_client(http);
    script_library_catalog(http, &[(TV_ID, "Shows", "tvshows")]);
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = TV_ID.into();
    library.collection_type = "tvshows".into();
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(TV_ID, Vec::new()));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// A Shows destination with its Recent list and its Upcoming snapshot as the
/// last fetches left them.
fn loaded_shows_app(http: &MockHttp) -> App {
    let mut app = shows_app(http);
    stub_gui_state(|gui| {
        gui.shows_new
            .insert(TV_ID.to_string(), GuiSectionRequest::Landed(Vec::new()));
    });
    app.send_lib_event_for_test(LibEvent::ModelContent(
        ModelContentEvent::TvUpcomingSnapshotFetched {
            library_id: TV_ID.to_string(),
            items: Vec::new(),
        },
    ));
    while app.drain_lib_event() {}
    app
}

/// The destination `case` names, with the store its refresh refetches loaded.
fn refreshed_destination_app(case: RefreshCase, http: &MockHttp) -> App {
    match case {
        RefreshCase::MusicGroup => music_app(http),
        RefreshCase::PlainEmbyRoot => plain_emby_app(http),
        RefreshCase::ShowsRecent | RefreshCase::ShowsUpcoming | RefreshCase::ShowsSeries => {
            loaded_shows_app(http)
        }
    }
}

/// Whether the mark `case`'s refresh leaves is set.
fn refresh_running(app: &App, case: RefreshCase) -> bool {
    match case {
        RefreshCase::MusicGroup => stub_gui_state(|gui| {
            gui.music_albums_refreshing
                .contains(&(MusicDestination::emby(0), HIPHOP.to_string()))
        }),
        RefreshCase::PlainEmbyRoot => stub_gui_state(|gui| gui.emby_roots_refreshing.contains(&0)),
        RefreshCase::ShowsRecent => stub_gui_state(|gui| gui.shows_new_refreshing.contains(TV_ID)),
        RefreshCase::ShowsUpcoming => app.tv_upcoming_fetch_in_flight_for_test(TV_ID),
        RefreshCase::ShowsSeries => app.emby_library_level(0).is_some_and(|level| level.loading),
    }
}

/// One `Refresh` command leaves each destination's own in-flight mark (design
/// D7, D8): the refresh keeps the loaded content it paints and records the key
/// it refetches, so a second press while that fetch runs starts nothing.
#[rstest::rstest]
#[case::music_group(RefreshCase::MusicGroup)]
#[case::plain_emby_root(RefreshCase::PlainEmbyRoot)]
#[case::shows_recent(RefreshCase::ShowsRecent)]
#[case::shows_upcoming(RefreshCase::ShowsUpcoming)]
#[case::shows_series(RefreshCase::ShowsSeries)]
fn a_refresh_leaves_the_destinations_own_in_flight_mark(#[case] case: RefreshCase) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = refreshed_destination_app(case, &http);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    assert!(refresh_running(&app, case), "{}", case.label());
}

/// The header's refresh busy fact (design D7): each destination's own mark
/// makes the active destination report refreshing, so the header's refresh
/// glyph spins while that fetch runs.
#[rstest::rstest]
#[case::music_group(RefreshCase::MusicGroup)]
#[case::plain_emby_root(RefreshCase::PlainEmbyRoot)]
#[case::shows(RefreshCase::ShowsSeries)]
fn a_refresh_makes_the_active_destination_report_refreshing(#[case] case: RefreshCase) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = refreshed_destination_app(case, &http);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    let refreshing = with_stub_gui(&mut app, |core| core.gui_destination_refreshing());
    assert!(refreshing, "{}", case.label());
}

/// A Shows refresh marks stale the series the last in-view report names and
/// leaves a cached series the report does not name alone (design D7, D9, spec
/// "A tree refresh reloads the children of the open rows in view"): the open
/// rows reload their children in place, and a row that is not in view starts no
/// load.
#[test]
fn a_shows_refresh_marks_the_reported_series_stale_and_no_other() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = shows_app(&http);
    app.seed_series_detail_for_test(
        "series-open",
        SeriesDetail {
            seasons: vec![item("season-one", "Season 1", "Season")],
            episodes: std::collections::HashMap::new(),
        },
    );
    app.seed_series_detail_for_test(
        "series-elsewhere",
        SeriesDetail {
            seasons: Vec::new(),
            episodes: std::collections::HashMap::new(),
        },
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowsOpenInView {
            lib_idx: 0,
            series: vec!["series-open".to_string()],
            seasons: vec![("series-open".to_string(), "season-one".to_string())],
        },
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    assert!(
        app.series_detail_stale("series-open"),
        "the open series in the report reloads its detail"
    );
    assert!(
        app.series_season_stale("series-open", "season-one"),
        "the open season in the report reloads its episodes"
    );
    assert!(
        !app.series_detail_stale("series-elsewhere"),
        "a cached series the report does not name starts no load"
    );
}

/// A Shows refresh reloads the detail and the one season of a series whose
/// season landed with no episode (design D9, spec "A series whose one season is
/// known to hold no episode SHALL show no open control"): the tree flattens
/// that series into its season and paints no open control, so the row is never
/// open and no in-view report names it, and the refresh is the only path that
/// can reveal a second season or a new episode. A one-season series whose list
/// has not landed keeps its open control, so the report path reloads it and the
/// refresh leaves it alone.
#[test]
fn a_shows_refresh_reloads_a_flattened_series_whose_one_season_landed_empty() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = shows_app(&http);
    app.edit_library_level_for_test(0, 0, |level| {
        level.items = vec![
            item("series-empty", "Empty Season", "Series"),
            item("series-unlanded", "Unlanded Season", "Series"),
        ];
    });
    app.seed_series_detail_for_test(
        "series-empty",
        SeriesDetail {
            seasons: vec![item("season-empty", "Season 1", "Season")],
            episodes: std::collections::HashMap::from([("season-empty".to_string(), Vec::new())]),
        },
    );
    app.seed_series_detail_for_test(
        "series-unlanded",
        SeriesDetail {
            seasons: vec![item("season-unlanded", "Season 1", "Season")],
            episodes: std::collections::HashMap::new(),
        },
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    assert!(
        app.series_detail_stale("series-empty"),
        "the flattened series reloads its detail, so a second season can appear"
    );
    assert!(
        app.series_season_stale("series-empty", "season-empty"),
        "the flattened series reloads its only season, so a new episode can appear"
    );
    assert!(
        app.series_detail_loading("series-empty")
            && app.series_season_loading("series-empty", "season-empty"),
        "the flattened series' reload starts on the refresh"
    );
    assert!(
        !app.series_detail_stale("series-unlanded"),
        "a one-season series whose list has not landed keeps its open control and starts no load here"
    );
}

/// An aggregate plain Library refresh refetches each checked member's root
/// store and leaves an unchecked member alone (change `aggregate-libraries`
/// design D4): the visible union is kept current for every member it paints.
#[test]
fn an_aggregate_library_refresh_refetches_each_checked_member() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = aggregate_movies_app(&http);
    for member in 0..3 {
        app.seed_gui_emby_roots_for_test(member, vec![item("movie", "Movie", "Movie")]);
    }
    check_member(&mut app, MOVIES_B_ID);
    check_member(&mut app, MOVIES_C_ID);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    assert!(
        stub_gui_state(|gui| gui.emby_roots_refreshing.contains(&1)),
        "the first checked non-lead member refetches"
    );
    assert!(
        stub_gui_state(|gui| gui.emby_roots_refreshing.contains(&2)),
        "the second checked non-lead member refetches"
    );
    assert!(
        !stub_gui_state(|gui| gui.emby_roots_refreshing.contains(&0)),
        "the unchecked lead member does not refetch"
    );
}

/// An aggregate Library's busy state follows a non-lead member (change
/// `aggregate-libraries` design D4): the header spins while any checked
/// member's refresh is in flight, even when the lead is not refreshed.
#[test]
fn an_aggregate_library_busy_state_follows_a_non_lead_member() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = aggregate_movies_app(&http);
    app.seed_gui_emby_roots_for_test(1, vec![item("movie", "Movie", "Movie")]);
    check_member(&mut app, MOVIES_B_ID);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    assert!(
        !stub_gui_state(|gui| gui.emby_roots_refreshing.contains(&0)),
        "the lead member is not refreshed"
    );
    assert!(
        with_stub_gui(&mut app, |core| core.gui_destination_refreshing()),
        "the non-lead member's in-flight refresh makes the destination busy"
    );
}

/// An aggregate Shows refresh refetches every checked member's Recent shelf
/// (change `aggregate-libraries` design D4), so the union the section paints is
/// kept current.
#[test]
fn an_aggregate_shows_refresh_refetches_each_checked_members_recent() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = aggregate_shows_app(&http);
    stub_gui_state(|gui| {
        gui.shows_new
            .insert(TV_ID.to_string(), GuiSectionRequest::Landed(Vec::new()));
        gui.shows_new
            .insert(TV_B_ID.to_string(), GuiSectionRequest::Landed(Vec::new()));
    });

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    assert!(
        stub_gui_state(|gui| gui.shows_new_refreshing.contains(TV_ID)),
        "the lead member's Recent shelf refetches"
    );
    assert!(
        stub_gui_state(|gui| gui.shows_new_refreshing.contains(TV_B_ID)),
        "the non-lead member's Recent shelf refetches"
    );
}

/// Contract (change `library-summary-panel` design D4): a Refresh on a plain
/// Emby library refetches the panel's favourites list in place, once, and the
/// panel keeps painting it while that fetch runs. Nothing empties the favourites
/// store the way a feed-view refresh's root reload empties the feed cache, so
/// the press starts the one request and no later pass repeats it.
#[test]
fn a_plain_refresh_fetches_the_panels_favourites_once_and_keeps_it_painted() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("Filters=IsFavorite", 200, FAVOURITES_ONE_MOVIE);
    http.respond_when("SortBy=SortName", 200, ROOT_ONE_DATED_MOVIE);
    let mut app = summary_plain_app(&http);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    assert!(
        stub_gui_state(|gui| gui.favourites_refreshing.contains(SUMMARY_PLAIN_ID)),
        "the press refetches the panel's favourites list"
    );
    assert_eq!(
        panel_tabs(&mut app),
        [(GuiSummaryTab::Recent, 1), (GuiSummaryTab::Favourites, 1)],
        "the panel keeps both lists while the refetch runs"
    );

    wait_for_client_event(&mut app);
    wait_for_client_event(&mut app);

    let favourites_requests = http
        .requests()
        .iter()
        .filter(|request| request.contains("Filters=IsFavorite"))
        .count();
    assert_eq!(
        favourites_requests, 1,
        "one favourites request per press, however many passes follow it"
    );
}
