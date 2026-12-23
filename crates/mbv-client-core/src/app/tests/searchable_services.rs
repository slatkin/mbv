//! `App::searchable_services`: the Services Global Search queries, in the
//! canonical order, gated on the `[services]` flag and on the client and
//! content each Service's search runs over (design D1 of
//! `expand-global-search-services`).

use super::*;
use crate::app::config::TestStateDirGuard;
use mbv_config::{FeedSubscription, Service};
use mbv_core::service_runtime::ServiceState;
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient};
use mbv_ui_model::search_sidebar::SearchService;
use rstest::rstest;

/// The Emby library a searchable Emby Service needs.
fn push_emby_library(app: &mut App) {
    app.push_library_for_test(LibraryTab::new(make_item("Movies", "CollectionFolder")));
}

/// One Audiobookshelf library, as a landed catalog lists it.
fn abs_library(id: &str) -> mbv_audiobookshelf::AudiobookshelfLibrary {
    mbv_audiobookshelf::AudiobookshelfLibrary {
        id: id.into(),
        name: "Audiobooks".into(),
        media_type: "book".into(),
    }
}

/// One Music folder, as `getMusicFolders` lists it.
fn music_folder() -> MusicFolder {
    MusicFolder {
        id: "folder-a".into(),
        name: Some("Music".into()),
    }
}

/// A `SubsonicClient`, as a committed setup carries one. No request leaves the
/// process: the tests below only ask the App whether the Service is available.
fn subsonic_client() -> SubsonicClient {
    SubsonicClient::new(
        "http://127.0.0.1:1",
        "reader",
        &SubsonicAuth::Password("secret".into()),
    )
    .expect("the client builds")
}

/// One feed subscription, as a configured Feeds Service holds it.
fn feed_subscription() -> FeedSubscription {
    FeedSubscription {
        name: "News".into(),
        url: "https://example.test/feed".into(),
        kind: mbv_queue::FeedKind::Audio,
    }
}

/// The list a Client offers while no Service is searchable.
fn no_services() -> Vec<SearchService> {
    Vec::new()
}

/// A stub `App` every searchable Service answers for: one Emby library behind a
/// Ready runtime, one Ready Audiobookshelf library, one Subsonic Music folder
/// behind a committed client, and one feed subscription. Every `[services]`
/// flag is on, as an absent flag is.
fn app_with_every_service_searchable() -> App {
    let mut app = make_app_stub();
    app.adopt_ready_emby_runtime_for_test();
    push_emby_library(&mut app);
    app.seed_audiobookshelf_libraries_for_test(vec![abs_library("lib-abs-books")]);
    app.seed_audiobookshelf_service_state_for_test(ServiceState::Ready);
    app.install_subsonic_music_for_test(vec![music_folder()], subsonic_client());
    app.seed_feeds_tab_for_test(vec![feed_subscription()], Vec::new());
    app
}

/// Contract (design D1): a Client holding no Service content offers no
/// searchable Service, so Global Search queries nothing and paints Empty.
#[test]
fn a_stub_with_no_service_content_offers_no_searchable_service() {
    let _guard = TestStateDirGuard::new();
    let app = make_app_stub();
    assert_eq!(app.searchable_services(), no_services());
}

/// Contract (design D1): every enabled Service holding its content lists in the
/// canonical order, which is `SearchService::ALL`. Snapcast is a Management
/// Service with no `SearchService` variant, so it can never appear.
#[test]
fn every_searchable_service_lists_in_canonical_order() {
    let _guard = TestStateDirGuard::new();
    let app = app_with_every_service_searchable();
    assert_eq!(app.searchable_services(), SearchService::ALL.to_vec());
}

/// Contract (design D1): a Service disabled in `[services]` drops out even
/// though it still holds the content its search would run over.
#[rstest]
#[case(Service::Emby, SearchService::Emby)]
#[case(Service::Audiobookshelf, SearchService::Audiobookshelf)]
#[case(Service::Subsonic, SearchService::Subsonic)]
#[case(Service::Feeds, SearchService::Feeds)]
fn a_disabled_service_is_not_searchable(#[case] service: Service, #[case] search: SearchService) {
    let _guard = TestStateDirGuard::new();
    let app = app_with_every_service_searchable();
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(service, false);

    let services = app.searchable_services();
    assert!(
        !services.contains(&search),
        "{search:?} stayed searchable: {services:?}"
    );
    assert_eq!(services.len(), SearchService::ALL.len() - 1);
}

/// Contract (design D1): the Emby gate needs a library to search, so a Ready
/// runtime over an empty catalog is not searchable.
#[test]
fn emby_without_a_library_is_not_searchable() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.adopt_ready_emby_runtime_for_test();
    assert_eq!(app.searchable_services(), no_services());
}

/// Contract (design D1): the Emby gate needs the client its search runs
/// through, so a catalog no Emby Service backs is not searchable.
#[test]
fn emby_without_a_client_is_not_searchable() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    push_emby_library(&mut app);
    assert_eq!(app.searchable_services(), no_services());
}

/// Contract (design D1): the Audiobookshelf gate needs a Ready Service, so a
/// catalog held while the Service still connects is not searchable.
#[test]
fn audiobookshelf_not_ready_is_not_searchable() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_audiobookshelf_libraries_for_test(vec![abs_library("lib-abs-books")]);
    app.seed_audiobookshelf_service_state_for_test(ServiceState::Connecting);
    assert_eq!(app.searchable_services(), no_services());
}

/// Contract (design D1): the Audiobookshelf gate needs a library to search, so
/// a Ready Service over an empty catalog is not searchable.
#[test]
fn a_ready_audiobookshelf_without_a_library_is_not_searchable() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_audiobookshelf_service_state_for_test(ServiceState::Ready);
    assert_eq!(app.searchable_services(), no_services());
}

/// Contract (design D1): the Subsonic gate needs a Music folder to search, so a
/// committed client over an empty folder list is not searchable.
#[test]
fn subsonic_without_a_folder_is_not_searchable() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.install_subsonic_music_for_test(Vec::new(), subsonic_client());
    assert_eq!(app.searchable_services(), no_services());
}

/// Contract (design D1): the Subsonic gate needs the client its search runs
/// through, so a folder list held with no committed setup is not searchable.
#[test]
fn subsonic_without_a_client_is_not_searchable() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.subsonic_runtime.folders = vec![music_folder()];
    assert_eq!(app.searchable_services(), no_services());
}

/// Contract (design D1): the Feeds gate needs a subscription to search, so an
/// enabled Feeds Service holding none is not searchable.
#[test]
fn feeds_without_a_subscription_is_not_searchable() {
    let _guard = TestStateDirGuard::new();
    let app = make_app_stub();
    assert!(!app.searchable_services().contains(&SearchService::Feeds));
}

/// Contract (task 3.2): the test seam's send is readable by the very next
/// drain on the same thread, so a Client's send-then-assert test needs no
/// thread and no poll. The seam writes an unrelayed pair for exactly this; the
/// production channel wakes its drain through a relay thread and would leave
/// this assertion empty.
#[test]
fn a_test_pushed_search_result_is_readable_at_once() {
    let _guard = TestStateDirGuard::new();
    let app = make_app_stub();
    app.send_gui_search_result_for_test(7, SearchService::Emby, Vec::new());

    let response = app
        .try_recv_search_result()
        .expect("the pushed result is already queued");
    assert_eq!(response.query_id, 7);
    assert_eq!(response.service, SearchService::Emby);
    assert!(response.result.is_ok(), "the stubbed hits land as hits");
}
