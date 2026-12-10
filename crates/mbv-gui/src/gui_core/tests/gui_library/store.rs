//! The Music group store's fetch lifecycle (add-gui-library-panel design D5,
//! rows 3.2 and 3.3; gui-list-header-buttons design D8; change
//! `tree-accordion-library-roots` design D6): a collection's albums land in the
//! store outside `nav_stack`, a loaded collection is not fetched again, one
//! failing collection keeps the other collections' albums, a refetch keeps the
//! albums it holds until the landing, and a failure retries only when its
//! collection row opens.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;

/// Start one collection's album fetch over the store the tests keep beside
/// `app`: the destination's own open pass takes the same call for each
/// collection it has not loaded.
fn fetch_group(app: &mut App, group_id: &str) {
    crate::gui_core::test_support::stub_gui_state(|state| {
        crate::gui_core::gui_library::store::fetch_group_albums(
            app,
            state,
            MusicDestination::emby(0),
            group_id,
        );
    });
}

#[test]
fn fetching_a_group_lands_its_albums_in_the_store_without_touching_the_nav_stack() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUMS);
    let mut app = app_with_music_groups(&http);
    let stack_before: Vec<String> = app.libs_for_test()[0]
        .nav_stack
        .iter()
        .map(|level| level.parent_id.clone())
        .collect();

    fetch_group(&mut app, HIPHOP);
    land_one_group(&mut app);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the fetched collection's whole album list lands in the store"
    );
    let stack_after: Vec<String> = app.libs_for_test()[0]
        .nav_stack
        .iter()
        .map(|level| level.parent_id.clone())
        .collect();
    assert_eq!(stack_after, stack_before, "nav_stack does not change");
}

#[test]
fn refetching_a_loaded_group_starts_no_fetch() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUMS);
    http.respond(200, ALBUMS);
    let mut app = app_with_music_groups(&http);

    fetch_group(&mut app, HIPHOP);
    land_one_group(&mut app);
    fetch_group(&mut app, SOUL);
    land_one_group(&mut app);
    let requests = http.request_count();

    fetch_group(&mut app, HIPHOP);

    assert_eq!(http.request_count(), requests, "a loaded group: no fetch");
    assert!(
        app.try_recv_lib_event().is_none(),
        "a loaded group's second fetch lands no event"
    );
}

#[test]
fn one_failing_group_keeps_the_other_groups_albums() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUMS);
    let mut app = app_with_music_groups(&http);
    fetch_group(&mut app, HIPHOP);
    land_one_group(&mut app);

    http.fail(ErrorKind::ConnectionRefused);
    fetch_group(&mut app, SOUL);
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

/// A failed group's album list refetches when its collection row opens
/// (change `tree-accordion-library-roots` design D6, D10): the open-collection
/// report clears the failed group's mark through the group refetch, so its
/// fetch starts again, and a second report of the same row asks nothing more.
#[test]
fn opening_a_failed_collection_refetches_its_group() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    // The other group is loaded, so the open's own refetch is the one fetch the
    // destination starts.
    app.seed_gui_music_albums_for_test(0, SOUL, &[("alb-3ft", "3 Feet High and Rising")]);
    crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(HIPHOP.to_string(), GuiGroupAlbums::Failed);
    });
    http.respond(200, ALBUMS);
    let open = GuiListAct::OpenCollection(Some(GuiRowKey::new(format!("collection:{HIPHOP}"))));

    with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&open);
        core.resolve_library_list(&open);
    });
    land_one_group(&mut app);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the open refetched the failed group"
    );
    assert_eq!(
        http.request_count(),
        1,
        "the second open of the same collection asked again"
    );
}

/// A frame's ensure never refetches a failed collection (gui-collection-dropdown
/// design D5): a hard failure retries only on a user's own ask, so a paint never
/// re-issues the fetch.
#[test]
fn an_ensure_call_does_not_refetch_a_failed_group() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.fail(ErrorKind::ConnectionRefused);
    let mut app = app_with_music_groups(&http);
    fetch_group(&mut app, HIPHOP);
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
