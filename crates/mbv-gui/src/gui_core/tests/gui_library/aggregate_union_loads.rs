//! Tests of a non-Music aggregate destination's per-member root loads (change
//! `aggregate-libraries` design D4, task 5.2): the checked members' root lists
//! load through the one ordered destination pass, one member per pass, a
//! loaded member is never asked again while another member continues, and a
//! checked selection asks only its members. The Emby boundary is the in-memory
//! mock transport, so no request leaves the process.

use super::*;
use crate::gui_core::gui_library::GuiEmbyRootItems;

/// The first member's root listing, as the mock transport returns it.
const MOVIES_A: &str =
    r#"{"Items":[{"Id":"m-a","Name":"Alpha","Type":"Movie"}],"TotalRecordCount":1}"#;

/// The second member's root listing, with an id the first member's list does
/// not hold, so the assertions can tell the two lists apart.
const MOVIES_B: &str =
    r#"{"Items":[{"Id":"m-b","Name":"Beta","Type":"Movie"}],"TotalRecordCount":1}"#;

/// A stub `App` whose catalog holds two Movies libraries that aggregate at
/// index 0, over a client the mock transport answers.
fn app_with_movie_members(http: &MockHttp) -> App {
    let mut app = make_app_stub();
    let mut config = app.config_for_test(|config| config.clone());
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .cached_emby_client_for_test()
        .expect("the installed setup holds a client")
        .with_test_agent(http.agent());
    app.adopt_ready_emby_client_for_test(client);
    for (id, name) in [("lib-a", "First"), ("lib-b", "Second")] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.to_string();
        library.collection_type = "movies".to_string();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// One destination-load pass for the aggregate, as the frame path runs it.
fn ensure_aggregate(app: &mut App) {
    ensure_gui_destination(app, GuiDestinationKind::Library { lib_idx: 0 });
}

/// Run the two passes that open both checked members: the root step opens one
/// unopened member per pass.
fn open_both_members(app: &mut App) {
    ensure_aggregate(app);
    ensure_aggregate(app);
}

/// Land the one member root fetch the last pass started.
fn land_one_root(app: &mut App) {
    wait_for_client_event(app);
}

/// Whether the member's root store holds the in-flight mark.
fn member_root_loading(lib_idx: usize) -> bool {
    stub_gui_state(|gui| {
        matches!(
            gui.emby_roots.get(&lib_idx),
            Some(GuiEmbyRootItems::Loading)
        )
    })
}

/// Whether the member's root store holds its loaded list.
fn member_root_loaded(lib_idx: usize) -> bool {
    stub_gui_state(|gui| {
        matches!(
            gui.emby_roots.get(&lib_idx),
            Some(GuiEmbyRootItems::Loaded(_))
        )
    })
}

/// Whether the member's root store holds no mark at all.
fn member_root_unasked(lib_idx: usize) -> bool {
    stub_gui_state(|gui| !gui.emby_roots.contains_key(&lib_idx))
}

/// Under All, the two checked members load their own root lists, one member
/// per pass (task 5.2): the first pass's fetch runs alone, the second member's
/// starts after the first landed, and both stores end with their own rows.
#[test]
fn two_checked_members_each_load_their_own_root_rows() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-a", 200, MOVIES_A);
    http.respond_when("ParentId=lib-b", 200, MOVIES_B);
    let mut app = app_with_movie_members(&http);

    open_both_members(&mut app);
    ensure_aggregate(&mut app);
    assert!(member_root_loading(0), "the first member's root fetch runs");
    assert!(
        member_root_unasked(1),
        "the second member's fetch waits for the first to land"
    );

    land_one_root(&mut app);
    ensure_aggregate(&mut app);
    assert!(member_root_loaded(0), "the first member's root list landed");
    assert!(
        member_root_loading(1),
        "the second member's root fetch runs"
    );
    land_one_root(&mut app);

    assert_eq!(
        app.gui_emby_root_ids_for_test(0),
        Some(vec!["m-a".to_string()]),
        "the first member's own rows are in its store"
    );
    assert_eq!(
        app.gui_emby_root_ids_for_test(1),
        Some(vec!["m-b".to_string()]),
        "the second member's own rows are in its store"
    );
}

/// A loaded member is not asked again while another member is unlanded (task
/// 5.2): a repaint during the second member's fetch leaves the first member's
/// loaded mark in place, and after both land no pass starts another fetch.
#[test]
fn a_loaded_member_is_not_reasked_while_another_continues() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-a", 200, MOVIES_A);
    http.respond_when("ParentId=lib-b", 200, MOVIES_B);
    let mut app = app_with_movie_members(&http);

    open_both_members(&mut app);
    ensure_aggregate(&mut app);
    land_one_root(&mut app);
    ensure_aggregate(&mut app);
    assert!(
        member_root_loading(1),
        "the unlanded member's fetch continues"
    );

    ensure_aggregate(&mut app);
    assert!(
        member_root_loaded(0),
        "the loaded member keeps its loaded mark instead of a new fetch"
    );
    land_one_root(&mut app);
    ensure_aggregate(&mut app);
    assert!(
        member_root_loaded(0) && member_root_loaded(1),
        "both loaded members stay loaded on a repaint"
    );
}

/// A checked selection asks only its member (task 5.2): with only the second
/// member checked, the first member's store is never touched, and the checked
/// member's rows are the union.
#[test]
fn a_checked_selection_loads_only_its_member() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-a", 200, MOVIES_A);
    http.respond_when("ParentId=lib-b", 200, MOVIES_B);
    let mut app = app_with_movie_members(&http);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: "lib-b".to_string(),
        },
    );
    // The two passes open the one checked member and then start its fetch.
    ensure_aggregate(&mut app);
    ensure_aggregate(&mut app);
    land_one_root(&mut app);

    assert!(
        member_root_unasked(0),
        "the unchecked member is never asked"
    );
    assert_eq!(
        app.gui_emby_root_ids_for_test(1),
        Some(vec!["m-b".to_string()]),
        "the checked member's rows are the union"
    );
}
