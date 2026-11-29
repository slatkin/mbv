//! Tests of an aggregate TV Shows destination's per-member All series root
//! loads (change `aggregate-libraries` design D4, task 5.2): the checked
//! members' All series roots settle through the one ordered destination pass,
//! one member per pass, a member already resting in All is never asked again
//! while another member continues, and a checked selection asks only its
//! members. The Emby boundary is the in-memory mock transport, so no request
//! leaves the process.

use super::*;
use mbv_queue::TvContentMode;

/// The first member's series listing, as the mock transport returns it.
const SERIES_A: &str =
    r#"{"Items":[{"Id":"series-a","Name":"Alfred","Type":"Series"}],"TotalRecordCount":1}"#;

/// The second member's series listing, with an id the first member's list does
/// not hold, so an assertion can tell the two roots apart.
const SERIES_B: &str =
    r#"{"Items":[{"Id":"series-b","Name":"Bridgerton","Type":"Series"}],"TotalRecordCount":1}"#;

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
/// index 0, over a client the mock transport answers.
fn app_with_tv_members(http: &MockHttp) -> App {
    let mut app = make_app_stub();
    let mut config = app.config_for_test(|config| config.clone());
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .cached_emby_client_for_test()
        .expect("the installed setup holds a client")
        .with_test_agent(http.agent());
    app.adopt_ready_emby_client_for_test(client);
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

/// One destination-load pass for the aggregate, as the frame path runs it.
fn ensure_shows_aggregate(app: &mut App) {
    ensure_gui_destination(app, GuiDestinationKind::Shows { lib_idx: 0 });
}

/// Whether the member's root level exists and the library rests in the All
/// series mode the destination presents.
fn member_settled_all(app: &App, lib_idx: usize) -> bool {
    app.libs_for_test()[lib_idx].nav_stack.last().is_some()
        && app.emby_library_stored_tv_mode(lib_idx) == Some(&TvContentMode::All)
}

/// Whether the member has never opened a root level.
fn member_unopened(app: &App, lib_idx: usize) -> bool {
    app.libs_for_test()[lib_idx].nav_stack.is_empty()
}

/// Under All, the two checked members settle their own All series roots, one
/// member per pass (task 5.2): the first member's load starts alone, and the
/// second member's starts on the next pass.
#[test]
fn two_checked_members_each_settle_their_all_root() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-tv-a", 200, SERIES_A);
    http.respond_when("ParentId=lib-tv-b", 200, SERIES_B);
    let mut app = app_with_tv_members(&http);

    ensure_shows_aggregate(&mut app);
    assert!(
        member_settled_all(&app, 0),
        "the first member's All root load starts"
    );
    assert!(
        member_unopened(&app, 1),
        "the second member waits for its own pass"
    );

    ensure_shows_aggregate(&mut app);
    assert!(
        member_settled_all(&app, 1),
        "the second member's All root load starts on the next pass"
    );
}

/// A member already resting in All is not asked again while another member
/// continues (task 5.2): its series rows stay, no fetch restarts, and the
/// other member still takes its own pass.
#[test]
fn a_member_already_in_all_is_not_reasked_while_another_continues() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-tv-b", 200, SERIES_B);
    let mut app = app_with_tv_members(&http);
    app.edit_library_for_test(0, |library| {
        library.tv_content_mode = Some(TvContentMode::All);
        library.nav_stack.push(all_level(
            "lib-tv-a",
            "First",
            vec![series_item("series-a", "Alfred")],
        ));
    });
    // The settled member's first series already has its detail, so the
    // selection and dependent steps start no fetch of their own.
    app.seed_series_detail_for_test(
        "series-a",
        SeriesDetail {
            seasons: Vec::new(),
            episodes: std::collections::HashMap::new(),
        },
    );

    ensure_shows_aggregate(&mut app);
    assert!(
        member_settled_all(&app, 1),
        "the unsettled member still takes its own pass"
    );
    ensure_shows_aggregate(&mut app);

    let root = app.libs_for_test()[0]
        .nav_stack
        .last()
        .expect("the settled member keeps its root level");
    let ids: Vec<&str> = root.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(
        ids,
        ["series-a"],
        "a re-ask would clear the settled member's rows"
    );
    assert!(!root.loading, "the settled member starts no new fetch");
}

/// A checked selection asks only its members (task 5.2): with only the second
/// member checked, the first member never opens a root level, and the checked
/// member settles its All root.
#[test]
fn a_checked_selection_settles_only_its_member() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-tv-a", 200, SERIES_A);
    http.respond_when("ParentId=lib-tv-b", 200, SERIES_B);
    let mut app = app_with_tv_members(&http);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: "lib-tv-b".to_string(),
        },
    );
    ensure_shows_aggregate(&mut app);

    assert!(
        member_unopened(&app, 0),
        "the unchecked member is never asked"
    );
    assert!(
        member_settled_all(&app, 1),
        "the checked member settles its All root"
    );
}
