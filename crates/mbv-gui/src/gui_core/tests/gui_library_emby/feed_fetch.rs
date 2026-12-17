//! Tests of the GUI Library's feed-view load path (change
//! `homevideos-grouped-tree-view` design D5; change `library-summary-panel`
//! design D4): opening a feed-view library loads the summary panel's `All` and
//! favourites lists eagerly while every closed folder band stays unloaded, a
//! user's open loads its own folder alone, and a group whose fetch failed
//! retries on reopening alone. The Emby boundary is the in-memory mock
//! transport, so no request leaves the process and no worker outlives the
//! assertion.

use super::*;

use mbv_client_core::state::events::PendingSeriesLanding;

/// The response for every request that reads the library's own list: the
/// summary panel's `Recent` tab fetches it on open.
const ALL_NEEDLE: &str = "ParentId=lib-youtube";

/// A root folder band's row key.
fn folder_key(id: &str) -> String {
    format!("emby-feed-group:folder:{id}")
}

/// The target whose fetch is outstanding, `None` while none is.
fn fetching_target(app: &App) -> Option<FeedHomeVideoSelection> {
    app.libs_for_test()[0]
        .feed_home_video
        .as_ref()
        .and_then(|state| state.fetching.clone())
}

/// Whether `lib_idx`'s favourites store holds a landed list.
fn favourites_landed() -> bool {
    stub_gui_state(|gui| {
        matches!(
            gui.favourites.get(FEED_ID),
            Some(crate::gui_core::gui_library::GuiSectionRequest::Landed(_))
        )
    })
}

/// A feed-view library whose root listing holds two named folders, with no
/// group open: the state a destination opens in.
fn closed_feed_app(http: &MockHttp) -> App {
    let mut app = emby_app(http, "homevideos", FEED_ID, "YouTube");
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".into()));
    app.edit_library_for_test(0, |library| {
        library.nav_stack.push(level(
            FEED_ID,
            "YouTube",
            vec![
                folder_item("folder-1", "Channel 1"),
                folder_item("folder-2", "Channel 2"),
            ],
        ));
    });
    app.edit_library_for_test(0, |library| {
        library.feed_home_video = Some(FeedHomeVideoState::default());
    });
    app
}

/// The empty answer the favourites request reads, so the panel's `Favourites`
/// tab has no card of its own.
fn respond_empty_favourites(http: &MockHttp) {
    http.respond_when(
        "Filters=IsFavorite",
        200,
        r#"{"Items":[],"TotalRecordCount":0}"#,
    );
}

/// Open the library as the tab's activation does (the root listing and
/// favourites check) and run the destination's load pass: the state a painted
/// frame leaves.
fn open_and_land_root_listing(app: &mut App) {
    gui_emby_open(app, 0);
    land_root_listing(app);
    while stub_gui_state(|gui| {
        matches!(
            gui.favourites.get(FEED_ID),
            Some(crate::gui_core::gui_library::GuiSectionRequest::Requesting)
        )
    }) {
        wait_for_client_event(app);
    }
    ensure_gui_destination(app, GuiDestinationKind::Library { lib_idx: 0 });
}

/// Contract (change `library-summary-panel` design D4): opening a feed-view
/// library loads the summary panel's `Recent` and `Favourites` lists eagerly
/// while every closed folder band stays unloaded, so the panel paints on the
/// open and no closed group's videos are fetched.
#[test]
fn an_open_loads_the_panels_lists_and_keeps_folders_lazy() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(ALL_NEEDLE, 200, VIDEO_BODY);
    respond_empty_favourites(&http);
    let mut app = closed_feed_app(&http);

    open_and_land_root_listing(&mut app);
    land_until_fetched(&mut app);

    assert!(
        favourites_landed(),
        "the Favourites tab's list lands on the open"
    );
    let state = app.libs_for_test()[0].feed_home_video.as_ref().unwrap();
    assert!(
        state.items.contains_key(&FeedHomeVideoSelection::All),
        "the Recent tab's All list lands on the open"
    );
    assert!(
        cached_folder_ids(&app, "folder-1").is_empty(),
        "a closed folder band loads no folder list"
    );
    assert!(
        cached_folder_ids(&app, "folder-2").is_empty(),
        "every closed folder band stays unloaded"
    );
}

/// A folder band's open loads that folder's list and nothing else (design D5):
/// the band the user opens is the one target its open starts, and the panel's
/// already-loaded `All` list is not fetched again.
#[test]
fn opening_a_folder_band_loads_that_folders_list_alone() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(ALL_NEEDLE, 200, VIDEO_BODY);
    http.respond_when("ParentId=folder-1", 200, VIDEO_BODY);
    respond_empty_favourites(&http);
    let mut app = closed_feed_app(&http);
    open_and_land_root_listing(&mut app);
    land_until_fetched(&mut app);
    let opened = http.request_count();

    open_feed_group(&mut app, &folder_key("folder-1"));

    assert_eq!(
        fetching_target(&app),
        Some(FeedHomeVideoSelection::Folder("folder-1".to_string())),
        "the folder band's open starts that folder's fetch"
    );
    land_until_fetched(&mut app);
    assert_eq!(
        cached_folder_ids(&app, "folder-1"),
        vec!["vid-1"],
        "the folder's items landed"
    );
    assert_eq!(
        http.request_count(),
        opened + 1,
        "the open issued that folder's one request"
    );
}

/// A folder band whose folder the landed root listing does not name starts no
/// fetch, and the band loads the folder once a listing names it (design D5,
/// review of 3297a5a85): the shown pass starts only a list the result arm
/// accepts, so a landing it would drop is never requested again, and the gate
/// leaves no failure mark behind — the listing naming the folder at last is
/// the one ask its band needs.
#[test]
fn a_folder_band_the_root_listing_does_not_name_fetches_nothing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(ALL_NEEDLE, 200, VIDEO_BODY);
    http.respond_when("ParentId=folder-3", 200, VIDEO_BODY);
    respond_empty_favourites(&http);
    let mut app = closed_feed_app(&http);
    open_and_land_root_listing(&mut app);
    land_until_fetched(&mut app);
    let opened = http.request_count();

    open_feed_group(&mut app, &folder_key("folder-3"));
    ensure_gui_destination(&mut app, GuiDestinationKind::Library { lib_idx: 0 });

    assert_eq!(
        http.request_count(),
        opened,
        "a folder the landed listing does not name is never fetched"
    );
    assert_eq!(
        fetching_target(&app),
        None,
        "no list the tree would drop is in flight"
    );
    assert!(
        !gui_emby_projection(&mut app, 0).loading,
        "the band paints no load line its fetch would never end"
    );

    app.edit_library_for_test(0, |library| {
        library.nav_stack = vec![level(
            FEED_ID,
            "YouTube",
            vec![folder_item("folder-3", "Channel 3")],
        )];
    });
    ensure_gui_destination(&mut app, GuiDestinationKind::Library { lib_idx: 0 });
    assert_eq!(
        fetching_target(&app),
        Some(FeedHomeVideoSelection::Folder("folder-3".to_string())),
        "the folder the listing names now loads"
    );
    land_until_fetched(&mut app);
    assert_eq!(
        cached_folder_ids(&app, "folder-3"),
        vec!["vid-1"],
        "the landing the gate allowed is the one the cache keeps"
    );
}

/// A group whose fetch failed retries when the user opens it again, and never
/// on a repaint (design D5): the open clears the group's terminal failure mark,
/// while the painting pass keeps honouring it.
#[test]
fn a_failed_group_fetch_retries_on_reopen_and_not_on_a_repaint() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(ALL_NEEDLE, 200, VIDEO_BODY);
    http.respond_when("ParentId=folder-1", 500, "");
    respond_empty_favourites(&http);
    let mut app = closed_feed_app(&http);
    open_and_land_root_listing(&mut app);
    land_until_fetched(&mut app);

    open_feed_group(&mut app, &folder_key("folder-1"));
    land_until_fetched(&mut app);
    let failed = http.request_count();
    assert!(
        app.libs_for_test()[0]
            .feed_home_video
            .as_ref()
            .is_some_and(|state| state.fetching.is_none()),
        "the failed fetch retired its in-flight mark"
    );

    ensure_gui_destination(&mut app, GuiDestinationKind::Library { lib_idx: 0 });
    assert_eq!(
        http.request_count(),
        failed,
        "a repaint issues no request for the failed group"
    );

    open_feed_group(&mut app, &folder_key("folder-1"));
    assert_eq!(
        fetching_target(&app),
        Some(FeedHomeVideoSelection::Folder("folder-1".to_string())),
        "reopening the failed group starts its fetch again"
    );
    land_until_fetched(&mut app);
    assert_eq!(
        http.request_count(),
        failed + 1,
        "the reopened group's fetch was the one request the reopen issued"
    );
}

/// A failed folder fetch runs the library error cleanup (gui-collection-
/// dropdown design D3): the fetch reports its own target now, so its arm must
/// still disarm the deferred tab switch and series landing that the plain
/// library error used to clear. Without that cleanup a later album activation
/// switches tabs after the library error.
#[test]
fn a_failed_feed_folder_fetch_disarms_deferred_navigation() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(ALL_NEEDLE, 200, VIDEO_BODY);
    http.respond_when("ParentId=folder-1", 500, "");
    respond_empty_favourites(&http);
    let mut app = emby_app(&http, "homevideos", FEED_ID, "YouTube");
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".into()));
    app.edit_library_for_test(0, |library| {
        library.nav_stack.push(level(
            FEED_ID,
            "YouTube",
            vec![folder_item("folder-1", "Channel 1")],
        ));
    });
    app.edit_library_for_test(0, |library| {
        library.feed_home_video = Some(FeedHomeVideoState::default());
    });
    app.seed_pending_navigate_tab_switch_for_test(Some(0));
    app.seed_pending_series_landing_for_test(PendingSeriesLanding {
        lib_idx: 0,
        reveal: Box::new(make_item("Show", "Series")),
        switch_tab: true,
        episode_id: None,
    });

    // The library's open pass starts the summary panel's eager `All` fetch
    // first, and one fetch runs at a time, so the folder's own open waits for
    // that list to land.
    ensure_gui_destination(&mut app, GuiDestinationKind::Library { lib_idx: 0 });
    land_until_fetched(&mut app);

    open_feed_group(&mut app, &folder_key("folder-1"));
    land_until_fetched(&mut app);

    assert_eq!(
        app.pending_navigate_tab_switch_for_test(),
        None,
        "the failure disarms the deferred tab switch"
    );
    assert!(
        app.pending_series_landing_is_none_for_test(),
        "the failure disarms the deferred series landing"
    );
}
