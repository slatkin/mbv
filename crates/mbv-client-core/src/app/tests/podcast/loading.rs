//! App-level loading tests for the podcast tab's lazy, scoped episode
//! fan-out (reorganize-podcast-pill-navigation 3.3, design D5): the active
//! pill decides the required shows, requests are bounded in flight, each
//! show is fetched at most once per session, and results append as they
//! arrive. The fetch boundary is hermetic: the fixture's Audiobookshelf
//! setup carries an empty server URL, so the spawned request thread fails
//! client construction immediately without touching the network.

use super::*;
use mbv_config::AudiobookshelfSetup;
use mbv_ui_model::audiobookshelf_browse::PodcastDetailScope;

/// A podcast tab whose listed shows have no cached episodes yet, with a
/// configured Audiobookshelf Service whose URL fails client construction
/// (no network) and a secret file so the setup/key lookup succeeds.
fn unfetched_podcast_app(shows: usize) -> App {
    let mut app = make_app_stub();
    app.config.lock().unwrap().audiobookshelf_setup = Some(AudiobookshelfSetup::new(String::new()));
    mbv_config::save_service_secret(ServiceKind::Audiobookshelf, "test-token").unwrap();
    let library = mbv_audiobookshelf::AudiobookshelfLibrary {
        id: "abs-podcasts".into(),
        name: "ABS Podcasts".into(),
        media_type: "podcast".into(),
    };
    let mut state =
        mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseState::new(library.clone());
    let shows: Vec<mbv_audiobookshelf::AudiobookshelfShow> = (0..shows)
        .map(|i| mbv_audiobookshelf::AudiobookshelfShow {
            library_item_id: format!("show-{i}"),
            updated_at_ms: 0,
            title: format!("Show {i}"),
            author: None,
            description: None,
            cover_path: None,
            num_episodes: None,
        })
        .collect();
    state.append_page(0, 20, shows.len(), shows);
    app.audiobookshelf_libraries.push(library);
    app.audiobookshelf_browse.push(state);
    app.tab = TabSelection::library(ServiceKind::Audiobookshelf, 0);
    app.panel_focus = PanelFocus::Library;
    app
}

fn loading(state: &mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseState) -> Vec<String> {
    let mut ids: Vec<String> = state.detail_loading_ids.keys().cloned().collect();
    ids.sort();
    ids
}

/// Commit the `Incoming` band's scope, the tree's open of every listed show
/// (design D4 of `podcasts-grouped-tree-view`): a fresh state is closed, so a
/// test that needs the every-show fan-out commits this first.
fn open_incoming(app: &mut App) {
    app.set_audiobookshelf_podcast_scope(0, PodcastDetailScope::AllShows);
}

fn episode(show: &str, id: &str) -> mbv_audiobookshelf::AudiobookshelfDownloadedEpisode {
    mbv_audiobookshelf::AudiobookshelfDownloadedEpisode {
        library_item_id: show.into(),
        episode_id: id.into(),
        title: id.into(),
        description: None,
        published_at: None,
        added_at: None,
        duration_seconds: None,
    }
}

/// The error an empty server URL produces, without any network round trip.
fn fetch_error() -> mbv_audiobookshelf::AudiobookshelfError {
    match mbv_audiobookshelf::AudiobookshelfClient::new("") {
        Err(error) => error,
        Ok(_) => unreachable!("an empty server URL cannot build a client"),
    }
}

#[test]
fn closed_scope_issues_no_show_detail_fetches() {
    let mut app = unfetched_podcast_app(3);

    app.start_audiobookshelf_podcast_fan_out(0);
    assert!(
        app.audiobookshelf_browse[0].detail_loading_ids.is_empty(),
        "a closed tree fans out to no show"
    );

    // A landing show page re-arms the fan-out; a closed tree still fetches
    // nothing.
    app.handle_lib_event(
        LibEvent::Audiobookshelf(AudiobookshelfEvent::ShowsFetched {
            generation: app.audiobookshelf_runtime.generation(),
            request: 0,
            library_id: "abs-podcasts".into(),
            result: Ok(mbv_audiobookshelf::AudiobookshelfShowPage {
                page: 1,
                limit: 20,
                total: 3,
                items: Vec::new(),
            }),
        }),
        None,
    );
    assert!(
        app.audiobookshelf_browse[0].detail_loading_ids.is_empty(),
        "a show page landing does not fetch a closed tree's shows"
    );

    app.audiobookshelf_refresh(false);
    let state = &app.audiobookshelf_browse[0];
    assert!(
        state.detail_loading_ids.is_empty(),
        "a refresh refetches no closed tree's shows"
    );
    assert!(
        state.refresh_pending.is_empty(),
        "a closed tree arms no forced re-request"
    );
}

#[test]
fn show_scope_fetches_only_that_show() {
    let mut app = unfetched_podcast_app(3);
    app.set_audiobookshelf_podcast_scope(0, PodcastDetailScope::Show("show-1".into()));

    app.start_audiobookshelf_podcast_fan_out(0);

    assert_eq!(loading(&app.audiobookshelf_browse[0]), ["show-1"]);
}

#[test]
fn all_shows_scope_skips_shows_the_catalog_reports_empty() {
    let mut app = unfetched_podcast_app(3);
    app.audiobookshelf_browse[0].shows[1].num_episodes = Some(0);
    open_incoming(&mut app);

    app.start_audiobookshelf_podcast_fan_out(0);

    assert_eq!(
        loading(&app.audiobookshelf_browse[0]),
        ["show-0", "show-2"],
        "a show with no episodes has nothing to fetch"
    );
}

#[test]
fn clearing_a_detail_failure_retries_the_show() {
    let mut app = unfetched_podcast_app(2);
    open_incoming(&mut app);
    app.start_audiobookshelf_podcast_fan_out(0);
    let failed_request = app.audiobookshelf_browse[0].detail_loading_ids["show-0"];
    app.handle_lib_event(
        LibEvent::Audiobookshelf(AudiobookshelfEvent::DetailFetched {
            generation: app.audiobookshelf_runtime.generation(),
            request: failed_request,
            library_item_id: "show-0".into(),
            result: Err(fetch_error()),
        }),
        None,
    );

    app.clear_audiobookshelf_detail_failed(0, Some("show-0"));
    app.start_audiobookshelf_podcast_fan_out(0);

    let retried = app.audiobookshelf_browse[0].detail_loading_ids["show-0"];
    assert!(
        retried > failed_request,
        "the cleared show is requested again under a fresh serial"
    );
}

#[test]
fn tab_refresh_retries_a_show_whose_fetch_failed() {
    let mut app = unfetched_podcast_app(2);
    open_incoming(&mut app);
    app.start_audiobookshelf_podcast_fan_out(0);
    let failed_request = app.audiobookshelf_browse[0].detail_loading_ids["show-0"];
    app.handle_lib_event(
        LibEvent::Audiobookshelf(AudiobookshelfEvent::DetailFetched {
            generation: app.audiobookshelf_runtime.generation(),
            request: failed_request,
            library_item_id: "show-0".into(),
            result: Err(fetch_error()),
        }),
        None,
    );
    assert!(
        app.audiobookshelf_browse[0]
            .detail_failed_ids
            .contains("show-0")
    );

    app.activate_audiobookshelf_position(0);

    let retried = app.audiobookshelf_browse[0].detail_loading_ids["show-0"];
    assert!(
        retried > failed_request,
        "the tab refresh retries the failed show under a fresh serial"
    );
    assert!(
        !app.audiobookshelf_browse[0]
            .detail_failed_ids
            .contains("show-0")
    );
}

#[test]
fn fan_out_skips_cached_and_in_flight_shows() {
    let mut app = unfetched_podcast_app(6);
    app.audiobookshelf_browse[0].cache_detail("show-0".into(), Vec::new());
    app.audiobookshelf_browse[0]
        .detail_loading_ids
        .insert("show-1".into(), 0);
    open_incoming(&mut app);

    app.start_audiobookshelf_podcast_fan_out(0);

    assert_eq!(
        loading(&app.audiobookshelf_browse[0]),
        ["show-1", "show-2", "show-3", "show-4"],
        "already-cached and already-in-flight shows are not re-requested"
    );
}

#[test]
fn failed_fetch_consumes_the_session_request_instead_of_looping() {
    let mut app = unfetched_podcast_app(6);
    open_incoming(&mut app);
    app.start_audiobookshelf_podcast_fan_out(0);

    app.handle_lib_event(
        LibEvent::Audiobookshelf(AudiobookshelfEvent::DetailFetched {
            generation: app.audiobookshelf_runtime.generation(),
            request: app.audiobookshelf_browse[0].detail_loading_ids["show-0"],
            library_item_id: "show-0".into(),
            result: Err(fetch_error()),
        }),
        None,
    );

    let state = &app.audiobookshelf_browse[0];
    assert_eq!(
        loading(state),
        ["show-1", "show-2", "show-3", "show-4"],
        "the failed show retires and the batch continues"
    );
    // Re-arming the fan-out must not re-request the failed show.
    app.start_audiobookshelf_podcast_fan_out(0);
    let state = &app.audiobookshelf_browse[0];
    assert_eq!(loading(state), ["show-1", "show-2", "show-3", "show-4"]);
    assert!(
        !state.detail_cache.contains_key("show-0"),
        "a failed fetch is never cached as an empty show"
    );
    assert!(state.detail_failed_ids.contains("show-0"));
}

#[test]
fn stale_fetch_after_service_replacement_is_rejected() {
    let mut app = unfetched_podcast_app(2);
    let stale_generation = mbv_core::service_runtime::SetupGeneration::new(
        app.audiobookshelf_runtime.generation().value() + 1,
    );

    app.handle_lib_event(
        LibEvent::Audiobookshelf(AudiobookshelfEvent::DetailFetched {
            generation: stale_generation,
            request: 0,
            library_item_id: "show-0".into(),
            result: Ok(Vec::new()),
        }),
        None,
    );

    let state = &app.audiobookshelf_browse[0];
    assert!(!state.detail_cache.contains_key("show-0"));
}

#[test]
fn activation_with_a_fetch_in_flight_does_not_double_fetch_and_the_newer_result_wins() {
    let mut app = unfetched_podcast_app(3);
    open_incoming(&mut app);
    // show-1 landed; show-2's fetch thread is still running from the
    // pre-activation fan-out.
    app.audiobookshelf_browse[0].cache_detail("show-1".into(), Vec::new());
    app.start_audiobookshelf_detail("show-2".into());
    let in_flight = app.audiobookshelf_browse[0].detail_loading_ids["show-2"];

    app.activate_audiobookshelf_position(0);

    let state = &app.audiobookshelf_browse[0];
    assert_eq!(
        state.detail_loading_ids.get("show-2"),
        Some(&in_flight),
        "activation keeps the running fetch's own request: it is never re-requested"
    );
    assert!(
        !state.detail_cache.contains_key("show-1"),
        "the landed shows' caches are replaced"
    );
    assert_eq!(loading(state), ["show-0", "show-1", "show-2"]);

    // The still-running pre-activation fetch lands after the activation: it
    // is the show's one cache write.
    app.handle_lib_event(
        LibEvent::Audiobookshelf(AudiobookshelfEvent::DetailFetched {
            generation: app.audiobookshelf_runtime.generation(),
            request: in_flight,
            library_item_id: "show-2".into(),
            result: Ok(vec![episode("show-2", "fresh")]),
        }),
        None,
    );

    // A replay of the retired request cannot overwrite the newer result.
    app.handle_lib_event(
        LibEvent::Audiobookshelf(AudiobookshelfEvent::DetailFetched {
            generation: app.audiobookshelf_runtime.generation(),
            request: in_flight,
            library_item_id: "show-2".into(),
            result: Ok(vec![episode("show-2", "replayed")]),
        }),
        None,
    );
    let state = &app.audiobookshelf_browse[0];
    assert_eq!(
        state.detail_cache.get("show-2").map(|episodes| episodes
            .iter()
            .map(|episode| episode.episode_id.as_str())
            .collect::<Vec<_>>()),
        Some(vec!["fresh"]),
        "the newer result wins: the stale response never overwrites it"
    );

    // A superseded serial cannot retire a live request's mark either:
    // show-0's re-request keeps its own serial and its slot.
    let show0_serial = app.audiobookshelf_browse[0].detail_loading_ids["show-0"];
    app.handle_lib_event(
        LibEvent::Audiobookshelf(AudiobookshelfEvent::DetailFetched {
            generation: app.audiobookshelf_runtime.generation(),
            request: in_flight,
            library_item_id: "show-0".into(),
            result: Ok(vec![episode("show-0", "misdelivered")]),
        }),
        None,
    );
    let state = &app.audiobookshelf_browse[0];
    assert_eq!(
        state.detail_loading_ids.get("show-0"),
        Some(&show0_serial),
        "the superseded response leaves the live request's mark alone"
    );
    assert!(!state.detail_cache.contains_key("show-0"));
    assert_eq!(
        loading(state),
        ["show-0", "show-1"],
        "the show was fetched exactly once per session"
    );
}
