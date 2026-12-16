//! A feed-group tree's refresh (change `homevideos-grouped-tree-view` design
//! D5): the header's press refetches the open group's list in place, never
//! another group's videos and never the shared item map, so the rows stay until
//! the new ones land — and a failed refetch keeps the rows the destination
//! already paints. A tree with every group closed reloads the root folder
//! listing and its counts instead. The Emby boundary is the in-memory mock
//! transport, so no request leaves the process and no worker outlives the
//! assertion.

use super::*;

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

/// The targets the library's refresh queued, in paint order.
fn queued_targets() -> Option<Vec<FeedHomeVideoSelection>> {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.emby_feed_refresh_targets.get(&0).cloned()
    })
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

/// A refresh of the tree refetches the open group's list alone, keeping the
/// rows it paints (design D5): the press queues the open band's own target —
/// a cached list included, which a paint would skip — and starts its fetch,
/// while every other group's cached list is left alone.
#[test]
fn a_refresh_refetches_only_the_open_groups_list() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=folder-1", 200, VIDEO_BODY);
    let mut app = feed_group_app(&http, &[("folder-1", "Channel 1")]);
    seed_items(
        &mut app,
        FeedHomeVideoSelection::Folder("folder-1".to_string()),
        &["old-1"],
    );
    seed_items(&mut app, FeedHomeVideoSelection::All, &["old-all"]);
    open_feed_group(&mut app, &folder_key("folder-1"));

    crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.refresh_gui_feed_group(0));

    assert_eq!(
        queued_targets().unwrap_or_default(),
        Vec::<FeedHomeVideoSelection>::new(),
        "the queued target started, so the queue is empty again"
    );
    assert_eq!(
        fetching_target(&app),
        Some(FeedHomeVideoSelection::Folder("folder-1".to_string())),
        "the press refetches the open folder even while its list is cached"
    );
    assert_eq!(
        painted_ids(
            &app,
            &FeedHomeVideoSelection::Folder("folder-1".to_string())
        ),
        ["old-1".to_string()],
        "the painted rows stay until the new ones land"
    );

    land_until_fetched(&mut app);
    assert_eq!(
        http.request_count(),
        1,
        "the open group's refetch was the one request the press issued"
    );
    assert_eq!(
        painted_ids(&app, &FeedHomeVideoSelection::All),
        ["old-all".to_string()],
        "a closed group's list is not refetched"
    );
}

/// A refresh of a tree with every group closed fetches no group's videos
/// (design D5): the press reloads the root folder listing and its counts, which
/// the closed bands read, and starts no group's list.
#[test]
fn a_refresh_of_a_closed_tree_fetches_no_groups_videos() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-youtube", 200, VIDEO_BODY);
    let mut app = feed_group_app(&http, &[("folder-1", "Channel 1")]);
    seed_items(&mut app, FeedHomeVideoSelection::All, &["old-all"]);

    crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.refresh_gui_feed_group(0));

    assert_eq!(
        fetching_target(&app),
        None,
        "no group's fetch starts while every group is closed"
    );
    assert_eq!(
        queued_targets(),
        None,
        "the closed tree queues no group's target"
    );
    assert!(
        app.libs_for_test()[0]
            .nav_stack
            .last()
            .is_some_and(|level| level.loading),
        "the press reloads the root folder listing the closed bands read"
    );
}

/// A failed refetch of the open group keeps the painted rows (design D5): the
/// failure retires the fetch mark and records the terminal failure beside the
/// claim, and the old items stay in the cache, so the destination paints them
/// on.
#[test]
fn a_failed_group_refetch_keeps_the_painted_items() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.fail(std::io::ErrorKind::ConnectionRefused);
    let mut app = feed_group_app(&http, &[("folder-1", "Channel 1")]);
    seed_items(
        &mut app,
        FeedHomeVideoSelection::Folder("folder-1".to_string()),
        &["old-1"],
    );
    open_feed_group(&mut app, &folder_key("folder-1"));

    crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.refresh_gui_feed_group(0));
    land_until_fetched(&mut app);

    assert_eq!(
        http.request_count(),
        1,
        "the press issued the open group's refetch, which failed"
    );
    assert_eq!(
        painted_ids(
            &app,
            &FeedHomeVideoSelection::Folder("folder-1".to_string())
        ),
        ["old-1".to_string()],
        "the failed refetch keeps the rows the destination paints"
    );
}
