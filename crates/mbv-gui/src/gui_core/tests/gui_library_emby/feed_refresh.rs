//! A feed-view library's refresh (change `homevideos-grouped-tree-view` design
//! D5; change `library-summary-panel` design D4): the header's press refetches
//! the summary panel's `All` and favourites lists and the open folder band's,
//! never a closed folder's videos, and a list whose refetch failed waits for
//! the user's next Refresh rather than retrying on a repaint. The Emby boundary
//! is the in-memory mock transport, so no request leaves the process and no
//! worker outlives the assertion.

use super::*;

/// The request that reads the library's whole list, which the summary panel's
/// `Recent` tab paints: the `All` fetch alone sorts newest first.
const ALL_NEEDLE: &str = "SortBy=DateCreated&SortOrder=Descending";

/// The request that reads the library's favourites, which the summary panel's
/// `Favourites` tab paints.
const FAVOURITES_NEEDLE: &str = "Filters=IsFavorite";

/// The root folder listing: one folder the library's tree bands read.
const ROOT_FOLDER_BODY: &str = r#"{"Items":[{"Id":"folder-1","Name":"Channel 1","Type":"Folder","IsFolder":true}],"TotalRecordCount":1}"#;

/// The empty favourites answer.
const EMPTY_FAVOURITES: &str = r#"{"Items":[],"TotalRecordCount":0}"#;

/// The answer every request a library's refresh makes reads, so no worker
/// waits on an unscripted request: the panel's list and the open folder answer
/// with one video, the favourites store answers empty, and the root listing
/// names `folder-1`, which the folder band's landing is accepted against.
fn respond_feed_catalog(http: &MockHttp) {
    http.respond_when(ALL_NEEDLE, 200, VIDEO_BODY);
    http.respond_when("ParentId=folder-1", 200, VIDEO_BODY);
    http.respond_when(FAVOURITES_NEEDLE, 200, EMPTY_FAVOURITES);
    http.respond_when("SortBy=SortName", 200, ROOT_FOLDER_BODY);
    http.respond_when("Items/Latest", 200, VIDEO_BODY);
}

/// A root folder band's row key.
fn folder_key(id: &str) -> String {
    format!("emby-feed-group:folder:{id}")
}

/// Seed one target's landed list, as a fetch's landing leaves it: the rows the
/// destination paints before the refresh.
fn seed_items(app: &mut App, selection: FeedHomeVideoSelection, ids: &[&str]) {
    let items = ids
        .iter()
        .map(|id| {
            let mut item = make_item(id, "Video");
            item.id = (*id).to_string();
            item
        })
        .collect();
    app.edit_library_for_test(0, |library| {
        let state = library
            .feed_home_video
            .get_or_insert_with(FeedHomeVideoState::default);
        state.items.insert(selection, items);
    });
}

/// The ids one target's cached list holds: the rows the destination paints.
fn painted_ids(app: &App, selection: &FeedHomeVideoSelection) -> Vec<String> {
    app.libs_for_test()[0]
        .feed_home_video
        .as_ref()
        .and_then(|state| state.items.get(selection))
        .map(|items| items.iter().map(|item| item.id.clone()).collect())
        .unwrap_or_default()
}

/// The target whose fetch is outstanding, `None` while none is.
fn fetching_target(app: &App) -> Option<FeedHomeVideoSelection> {
    app.libs_for_test()[0]
        .feed_home_video
        .as_ref()
        .and_then(|state| state.fetching.clone())
}

/// The targets the library's refresh still has queued.
fn queued_targets() -> Vec<FeedHomeVideoSelection> {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.emby_feed_refresh_targets
            .get(&0)
            .cloned()
            .unwrap_or_default()
    })
}

/// How many of the mock's requests carry every one of `needles`.
fn requests_carrying(http: &MockHttp, needles: &[&str]) -> usize {
    http.requests()
        .iter()
        .filter(|request| needles.iter().all(|needle| request.contains(needle)))
        .count()
}

/// The tree with `folder_id`'s band open and its list already painted, as a
/// press of Refresh finds it: a band's open outlives the lists the reload
/// empties, so it names no fetch of its own.
fn open_painted_group(folder_id: &str) {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.emby_feed_open_groups
            .insert(0, Some(GuiEmbyFeedGroup::Folder(folder_id.to_string())));
    });
}

/// The load passes after a press's root listing reload lands: the frame after
/// the wipe starts the queued `All` list, and the frame after that landing
/// starts the open folder's.
fn land_refresh_passes(app: &mut App) {
    ensure_gui_destination(app, GuiDestinationKind::Library { lib_idx: 0 });
    land_until_fetched(app);
    ensure_gui_destination(app, GuiDestinationKind::Library { lib_idx: 0 });
    land_until_fetched(app);
}

/// A feed-view library whose root listing holds one folder, with no group open.
fn feed_group_app(http: &MockHttp, folders: &[(&str, &str)]) -> App {
    let mut app = emby_app(http, "homevideos", FEED_ID, "YouTube");
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".into()));
    app.edit_library_for_test(0, |library| {
        library.nav_stack.push(level(
            FEED_ID,
            "YouTube",
            folders
                .iter()
                .map(|(id, name)| folder_item(id, name))
                .collect(),
        ));
    });
    app.edit_library_for_test(0, |library| {
        library.feed_home_video = Some(FeedHomeVideoState::default());
    });
    app
}

/// Contract (change `library-summary-panel` design D4): a refresh refetches the
/// summary panel's `All` and favourites lists and the open folder band's, and a
/// closed folder's list stays unloaded: the root listing's own reload empties
/// the feed cache, and only the lists the destination still paints refetch.
#[test]
fn a_refresh_refetches_the_panels_lists_and_the_open_folder_alone() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    respond_feed_catalog(&http);
    let mut app = feed_group_app(
        &http,
        &[("folder-1", "Channel 1"), ("folder-2", "Channel 2")],
    );
    seed_items(&mut app, FeedHomeVideoSelection::All, &["old-all"]);
    seed_items(
        &mut app,
        FeedHomeVideoSelection::Folder("folder-1".to_string()),
        &["old-1"],
    );
    seed_items(
        &mut app,
        FeedHomeVideoSelection::Folder("folder-2".to_string()),
        &["old-2"],
    );
    open_feed_group(&mut app, &folder_key("folder-1"));

    crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.refresh_gui_feed_group(0));

    assert_eq!(
        fetching_target(&app),
        None,
        "no list starts before the reloaded root listing lands, which empties the cache"
    );
    assert_eq!(
        queued_targets(),
        [
            FeedHomeVideoSelection::All,
            FeedHomeVideoSelection::Folder("folder-1".to_string()),
        ],
        "the panel's list and the open folder's wait for the reload"
    );
    assert_eq!(
        painted_ids(&app, &FeedHomeVideoSelection::All),
        ["old-all".to_string()],
        "the rows paint until the reloaded root listing empties the cache"
    );
    assert!(
        crate::gui_core::test_support::stub_gui_state(|gui| {
            matches!(
                gui.favourites.get(FEED_ID),
                Some(crate::gui_core::gui_library::GuiSectionRequest::Requesting)
            )
        }),
        "the panel's Favourites list refetches too"
    );

    land_root_listing(&mut app);
    ensure_gui_destination(&mut app, GuiDestinationKind::Library { lib_idx: 0 });
    assert_eq!(
        fetching_target(&app),
        Some(FeedHomeVideoSelection::All),
        "the panel's Recent list refetches first once the wipe has landed"
    );
    land_until_fetched(&mut app);
    assert_eq!(
        painted_ids(&app, &FeedHomeVideoSelection::All),
        ["vid-1".to_string()],
        "the Recent list landed its new rows"
    );
    ensure_gui_destination(&mut app, GuiDestinationKind::Library { lib_idx: 0 });
    assert_eq!(
        fetching_target(&app),
        Some(FeedHomeVideoSelection::Folder("folder-1".to_string())),
        "the open folder's own refetch starts next"
    );
    land_until_fetched(&mut app);
    assert_eq!(
        painted_ids(
            &app,
            &FeedHomeVideoSelection::Folder("folder-1".to_string())
        ),
        ["vid-1".to_string()],
        "the open folder's list landed its new rows"
    );
    assert!(
        painted_ids(
            &app,
            &FeedHomeVideoSelection::Folder("folder-2".to_string())
        )
        .is_empty(),
        "a closed folder's list is not refetched"
    );
}

/// A refresh of a tree with every group closed refetches the panel's lists and
/// reloads the root folder listing its bands read (design D4, D5): no closed
/// folder's videos are fetched.
#[test]
fn a_refresh_of_a_closed_tree_refetches_the_panels_lists_alone() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    respond_feed_catalog(&http);
    let mut app = feed_group_app(&http, &[("folder-1", "Channel 1")]);
    seed_items(&mut app, FeedHomeVideoSelection::All, &["old-all"]);
    seed_items(
        &mut app,
        FeedHomeVideoSelection::Folder("folder-1".to_string()),
        &["old-1"],
    );

    crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.refresh_gui_feed_group(0));

    assert_eq!(
        fetching_target(&app),
        None,
        "the panel's list waits for the root listing's reload"
    );
    assert_eq!(
        queued_targets(),
        [FeedHomeVideoSelection::All],
        "a closed tree queues no folder's target"
    );
    assert!(
        app.libs_for_test()[0]
            .nav_stack
            .last()
            .is_some_and(|level| level.loading),
        "the press reloads the root folder listing the closed bands read"
    );

    land_root_listing(&mut app);
    ensure_gui_destination(&mut app, GuiDestinationKind::Library { lib_idx: 0 });
    land_until_fetched(&mut app);
    assert_eq!(
        painted_ids(&app, &FeedHomeVideoSelection::All),
        ["vid-1".to_string()],
        "the panel's list refetched once the reload landed"
    );
    assert!(
        painted_ids(
            &app,
            &FeedHomeVideoSelection::Folder("folder-1".to_string())
        )
        .is_empty(),
        "no closed folder's list is refetched"
    );
}

/// A failed refetch of the panel's list records the terminal failure and starts
/// no retry (design D5): the failure retires the fetch mark, marks the target
/// failed beside the claim, and a later painting pass starts no fetch for it.
#[test]
fn a_failed_refetch_records_the_failure_and_never_retries_on_a_repaint() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(ALL_NEEDLE, 500, "");
    http.respond_when(FAVOURITES_NEEDLE, 200, EMPTY_FAVOURITES);
    http.respond_when("SortBy=SortName", 200, ROOT_FOLDER_BODY);
    http.respond_when("Items/Latest", 200, VIDEO_BODY);
    let mut app = feed_group_app(&http, &[("folder-1", "Channel 1")]);

    crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.refresh_gui_feed_group(0));
    land_root_listing(&mut app);
    ensure_gui_destination(&mut app, GuiDestinationKind::Library { lib_idx: 0 });
    land_until_fetched(&mut app);
    let failed = http.request_count();
    assert!(
        painted_ids(&app, &FeedHomeVideoSelection::All).is_empty(),
        "the failed refetch leaves the panel's list unloaded"
    );

    ensure_gui_destination(&mut app, GuiDestinationKind::Library { lib_idx: 0 });

    assert_eq!(
        http.request_count(),
        failed,
        "a repaint issues no request for the failed list"
    );
}

/// Contract (review P2 on `refresh_open_feed_group` at f9e16b148): a Refresh of
/// a feed-view library with an open folder asks for the panel's `All` and
/// favourites lists and the open folder's once each, and the lists paint again
/// after it. The press's root-listing reload empties the feed cache when it
/// lands, so a list started before that wipe is fetched a second time — the
/// first answer the wipe discards.
#[test]
fn a_refresh_fetches_each_list_once_after_the_root_reload_lands() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    respond_feed_catalog(&http);
    let mut app = feed_group_app(&http, &[("folder-1", "Channel 1")]);
    seed_items(&mut app, FeedHomeVideoSelection::All, &["old-all"]);
    seed_items(
        &mut app,
        FeedHomeVideoSelection::Folder("folder-1".to_string()),
        &["old-1"],
    );
    open_painted_group("folder-1");

    crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.refresh_gui_feed_group(0));
    // A press that started a list ahead of the reload loses that answer to the
    // wipe, so the test lands it first and counts what the wipe leaves to run.
    land_until_fetched(&mut app);
    land_root_listing(&mut app);
    land_refresh_passes(&mut app);

    assert_eq!(
        requests_carrying(&http, &[ALL_NEEDLE]),
        1,
        "the panel's Recent list is fetched once"
    );
    let page = format!("Limit={PAGE_SIZE}");
    assert_eq!(
        requests_carrying(&http, &["ParentId=folder-1", page.as_str()]),
        1,
        "the open folder's list is fetched once"
    );
    assert_eq!(
        requests_carrying(&http, &[FAVOURITES_NEEDLE]),
        1,
        "the panel's Favourites list is fetched once"
    );
    assert_eq!(
        painted_ids(&app, &FeedHomeVideoSelection::All),
        ["vid-1".to_string()],
        "the panel's Recent list paints its new rows"
    );
    assert_eq!(
        painted_ids(
            &app,
            &FeedHomeVideoSelection::Folder("folder-1".to_string())
        ),
        ["vid-1".to_string()],
        "the open folder's list paints its new rows"
    );
}
