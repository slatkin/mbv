//! The Music group store's fetch lifecycle (add-gui-library-panel design D5,
//! rows 3.2 and 3.3; gui-list-header-buttons design D8; gui-collection-dropdown
//! design D5): a selected group's albums land in the store outside `nav_stack`,
//! a loaded group is not fetched again, one failing group keeps the other
//! groups' albums, a refetch keeps the albums it holds until the landing, and a
//! failure retries only on a selection change.

use super::*;

#[test]
fn selecting_a_group_lands_its_albums_in_the_store_without_touching_the_nav_stack() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUMS);
    let mut app = app_with_music_groups(&http);
    let stack_before: Vec<String> = app.libs_for_test()[0]
        .nav_stack
        .iter()
        .map(|level| level.parent_id.clone())
        .collect();

    select_group(&mut app, HIPHOP);
    land_one_group(&mut app);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the selected group's whole album list lands in the store"
    );
    let stack_after: Vec<String> = app.libs_for_test()[0]
        .nav_stack
        .iter()
        .map(|level| level.parent_id.clone())
        .collect();
    assert_eq!(stack_after, stack_before, "nav_stack does not change");
}

#[test]
fn reselecting_a_loaded_group_starts_no_fetch() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUMS);
    http.respond(200, ALBUMS);
    let mut app = app_with_music_groups(&http);

    select_group(&mut app, HIPHOP);
    land_one_group(&mut app);
    select_group(&mut app, SOUL);
    land_one_group(&mut app);
    let requests = http.request_count();

    select_group(&mut app, HIPHOP);

    assert_eq!(http.request_count(), requests, "a loaded group: no fetch");
    assert!(
        app.try_recv_lib_event().is_none(),
        "a loaded group's reselect lands no event"
    );
}

#[test]
fn one_failing_group_keeps_the_other_groups_albums() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUMS);
    let mut app = app_with_music_groups(&http);
    select_group(&mut app, HIPHOP);
    land_one_group(&mut app);

    http.fail(ErrorKind::ConnectionRefused);
    select_group(&mut app, SOUL);
    land_one_group(&mut app);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, SOUL),
        None,
        "the failed group holds no album list"
    );
    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the other group keeps its albums"
    );
}

/// Refetch one group's album list over the store the tests keep beside `app`
/// (design D8).
fn refetch_group(app: &mut App, group_id: &str) {
    crate::gui_core::test_support::stub_gui_state(|state| {
        crate::gui_core::gui_library::store::refetch_group_albums(
            app,
            state,
            MusicDestination::emby(0),
            group_id,
        );
    });
}

/// Land one started fetch's completion through the GUI core's own drain (design
/// D8): the drain installs the result and, on a failed refresh, reports it as
/// production's tick does.
fn land_one_group_through_core(app: &mut App) {
    let event = app
        .wait_for_one_library_fetch_event_for_test(std::time::Duration::from_secs(2))
        .expect("the Client-only fetch reported its result");
    app.send_library_fetch_event_for_test(event);
    let drained = crate::gui_core::test_support::with_stub_gui(app, GuiCore::drain_client_event);
    assert!(drained, "the core's drain takes the result");
}

/// A refetch of a loaded group keeps that group's albums until the new list
/// lands (design D8): the paint reads the list it already had while the fetch
/// runs, so a refresh never empties the rows.
#[test]
fn a_refetch_of_a_loaded_group_keeps_its_albums_until_the_landing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    app.seed_gui_music_albums_for_test(0, HIPHOP, &[("alb-old", "Old Album")]);
    http.respond(200, ALBUMS);

    refetch_group(&mut app, HIPHOP);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-old".to_string()]),
        "the loaded albums stay in place while the refetch runs"
    );

    land_one_group_through_core(&mut app);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the landing replaces the group's albums"
    );
}

/// A failed refetch keeps a loaded group's albums and reports the failure
/// (design D8): the store keeps the list it held, and the drain flashes the
/// error toast.
#[test]
fn a_failed_refetch_keeps_a_groups_albums_and_flashes() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    app.seed_gui_music_albums_for_test(0, HIPHOP, &[("alb-old", "Old Album")]);
    http.fail(ErrorKind::ConnectionRefused);

    refetch_group(&mut app, HIPHOP);
    land_one_group_through_core(&mut app);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-old".to_string()]),
        "the failed refetch keeps the group's albums"
    );
    assert_eq!(
        app.newest_toast_text(),
        "Refresh failed",
        "the drain flashes the refresh failure"
    );
    assert_eq!(
        app.newest_toast_severity(),
        ToastSeverity::Error,
        "the refresh failure is an error toast"
    );
}

/// A second refetch of a loaded group while one runs starts nothing (design
/// D8): the in-flight mark skips every refetch taken while the first one runs.
/// The landing frees the mark, so the refetch after it starts its fetch again,
/// and the exact request totals of one and then two prove that only the two
/// sequential refetches started a request.
#[test]
fn a_second_refetch_of_a_loaded_group_starts_nothing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    app.seed_gui_music_albums_for_test(0, HIPHOP, &[("alb-old", "Old Album")]);
    http.respond_repeated(200, ALBUMS, 2);

    refetch_group(&mut app, HIPHOP);
    assert!(
        http.wait_for_requests(1, std::time::Duration::from_secs(2)),
        "the first refetch starts its fetch"
    );

    refetch_group(&mut app, HIPHOP);
    refetch_group(&mut app, HIPHOP);

    land_one_group_through_core(&mut app);
    assert_eq!(
        http.request_count(),
        1,
        "the refetches taken while the first one ran start nothing"
    );

    refetch_group(&mut app, HIPHOP);
    assert!(
        http.wait_for_requests(2, std::time::Duration::from_secs(2)),
        "the refetch after the landing starts its fetch"
    );
    land_one_group_through_core(&mut app);

    assert_eq!(
        http.request_count(),
        2,
        "the two refetches that ran one at a time start one request each"
    );
}

/// A failed group's album list refetches when the user presses All
/// (gui-collection-dropdown design D5): a selection change is the one refetch
/// trigger, so the All press drops the failed marks of the selection's groups
/// and the ensure step starts their fetches again, one at a time.
#[test]
fn pressing_all_refetches_a_failed_group() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.fail(ErrorKind::ConnectionRefused);
    let mut app = app_with_music_groups(&http);
    select_group(&mut app, HIPHOP);
    land_one_group(&mut app);
    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        None,
        "the failed group holds no album list"
    );

    http.respond(200, ALBUMS);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionAll {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
        },
    );
    land_one_group(&mut app);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the All press refetched the failed group"
    );

    // The rest of All's groups fetch one at a time on later frames, and the
    // union holds every group's albums once their fetches land.
    http.respond(200, SOUL_ALBUMS);
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );
    land_one_group(&mut app);
    let projection = gui_music_projection(&mut app, 0);
    assert_eq!(
        app.gui_group_album_ids_for_test(0, SOUL),
        Some(vec!["alb-3ft".to_string()]),
        "All fetched the group the failed selection had not started"
    );
    assert!(
        projection.failure.is_none(),
        "the refetch cleared the failure line"
    );
}

/// A frame's ensure never refetches a failed group (gui-collection-dropdown
/// design D5): a hard failure retries only on a selection change, so a paint
/// never re-issues the fetch.
#[test]
fn an_ensure_call_does_not_refetch_a_failed_group() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.fail(ErrorKind::ConnectionRefused);
    let mut app = app_with_music_groups(&http);
    select_group(&mut app, HIPHOP);
    land_one_group(&mut app);

    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );

    assert!(
        app.try_recv_lib_event().is_none(),
        "a failed group's ensure starts no new fetch"
    );
}
