//! Tests of the GUI Library's Podcasts data path (add-gui-library-panel
//! design D12, row 10.1; change `podcasts-grouped-tree-view` design D4): an
//! open of an unloaded show catalog starts the TUI's own show-list chain and
//! the fetched page lands on the App through the GUI tick's drain, a closed
//! tree fetches no show's episodes while a library nobody opened keeps its
//! launch fan-out, one open show lands that show's episodes alone, `Incoming`
//! fans out to every listed show, reopening a failed show retries it, a
//! refresh refetches the open group's episodes beside the show catalog, an
//! episode select stores the pick, and the presented destination set names the
//! podcast libraries and restores a saved podcast location. The
//! Audiobookshelf boundary is the lib event channel, so no request leaves the
//! process beyond a mocked loopback port's refusal and no worker outlives the
//! assertion.
//!
//! The tests sit in their own child module of `gui_library_podcasts`, beside
//! the projection's and the commands' tests, so that file stays within its
//! line ceiling.

use super::*;
use mbv_audiobookshelf::{
    AudiobookshelfDownloadedEpisode, AudiobookshelfShow, AudiobookshelfShowPage,
};
use mbv_config::{GUI_LAUNCH_STATE_VERSION, GuiLaunchState, TabIdentity};
use mbv_ui_msg::PodcastEpisodeTarget;

/// The generation the event arms accept while the test's runtime holds none.
fn generation() -> mbv_core::service_runtime::SetupGeneration {
    mbv_core::service_runtime::SetupGeneration::default()
}

/// The canonical encoding of one episode target (design D3).
fn encoded(target: &PodcastEpisodeTarget) -> String {
    crate::gui_core::gui_library::GuiPodcastEpisodeId::from(target).encode()
}

/// The branch-scoped row key the stub `App`'s GUI holds as picked (design D3).
fn podcast_picked_row() -> Option<String> {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.podcast_libs
            .get(&1)
            .and_then(|selection| selection.picked_row.saved())
            .cloned()
    })
}

/// Open one group of library 1's Podcasts tree — or close every group — over a
/// stub `App` a test holds: the tree's open control's one write (change
/// `podcasts-grouped-tree-view` design D4).
fn open_group(app: &mut App, group: Option<GuiPodcastGroup>) {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        crate::gui_core::gui_library::podcasts::open_podcast_group(app, gui, 1, group);
    });
}

/// Open library 1's tree on one show.
fn open_show(app: &mut App, show_id: &str) {
    open_group(app, Some(GuiPodcastGroup::Show(show_id.to_string())));
}

/// One show of a mocked catalog page or browse state.
fn show(id: &str, title: &str) -> AudiobookshelfShow {
    AudiobookshelfShow {
        library_item_id: id.into(),
        updated_at_ms: 0,
        title: title.into(),
        author: None,
        description: None,
        cover_path: None,
        num_episodes: None,
    }
}

/// One downloaded episode of a mocked per-show fetch.
fn episode(
    show_id: &str,
    episode_id: &str,
    published_at: Option<u64>,
) -> AudiobookshelfDownloadedEpisode {
    AudiobookshelfDownloadedEpisode {
        library_item_id: show_id.into(),
        episode_id: episode_id.into(),
        title: episode_id.into(),
        description: None,
        published_at,
        duration_seconds: Some(600.0),
    }
}

/// The in-flight per-show fetch marks, as `(show id, request serial)` pairs in
/// show order: the fan-out's one observable decision.
fn detail_marks(app: &App) -> Vec<(String, u64)> {
    podcast_state(app)
        .shows
        .iter()
        .filter_map(|show| {
            podcast_state(app)
                .detail_loading_ids
                .get(&show.library_item_id)
                .map(|request| (show.library_item_id.clone(), *request))
        })
        .collect()
}

/// Consume `count` of the fan-out's own detail completions off the lib
/// channel: each spawned worker reports exactly one, and consuming it raw
/// leaves the fetch marks in place for the test's own completion below.
fn consume_detail_completions(app: &mut App, count: usize) {
    let mut consumed = 0;
    while consumed < count {
        let event = app
            .take_lib_event_for_test(Duration::from_secs(2))
            .expect("the fan-out's detail fetch reported its completion");
        if matches!(
            event,
            LibEvent::Audiobookshelf(AudiobookshelfEvent::DetailFetched { .. })
        ) {
            consumed += 1;
        }
    }
}

/// Opening an unloaded podcast library starts the TUI's own show-list chain
/// and the fetched page lands on the App through the GUI tick's drain (row
/// 10.1, contract a): the open arms a single replacement batch, the page
/// event's handler publishes the show list the projection reads, and an open
/// of the loaded catalog starts no second chain.
#[test]
fn opening_a_podcast_library_lands_its_show_list_on_the_app() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();

    gui_podcast_open(&mut app, 1);
    let request = podcast_state(&app).catalog_request;
    assert_eq!(request, 1, "the open began one catalog chain");
    assert!(
        podcast_state(&app).replacement.is_some(),
        "the open's show-list chain is collecting"
    );

    app.send_lib_event_for_test(LibEvent::Audiobookshelf(
        AudiobookshelfEvent::ShowsFetched {
            generation: generation(),
            request,
            library_id: "lib-abs-podcasts".into(),
            result: Ok(AudiobookshelfShowPage {
                page: 0,
                limit: 20,
                total: 1,
                items: vec![show("show-a", "Show A")],
            }),
        },
    ));
    while app.drain_lib_event() {}

    let state = podcast_state(&app);
    assert_eq!(
        state
            .shows
            .iter()
            .map(|show| show.library_item_id.as_str())
            .collect::<Vec<_>>(),
        ["show-a"],
        "the fetched page landed on the App's browse state"
    );
    assert_eq!(state.total, 1, "the page's total is the catalog's");
    assert!(state.replacement.is_none(), "the completed batch published");

    let loaded_request = podcast_state(&app).catalog_request;
    gui_podcast_open(&mut app, 1);
    assert_eq!(
        podcast_state(&app).catalog_request,
        loaded_request,
        "a loaded catalog's open starts no second chain"
    );
}

/// A restored Podcasts destination starts its show-list load from one frame's
/// load pass, with no open command (gui-one-destination-ensure design D3; spec
/// `gui-client`, "A restored Audiobooks or Podcasts library loads its
/// catalog"): the root step arms the show list's replacement batch, and the
/// pass ends there, so the selection's loads wait for the catalog to land.
#[test]
fn a_restored_podcasts_destination_starts_its_show_list_load() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();

    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Podcasts { lib_idx: 1 },
    );

    let state = podcast_state(&app);
    assert_eq!(
        state.catalog_request, 1,
        "the frame began one catalog chain"
    );
    assert!(
        state.replacement.is_some(),
        "the show list's replacement batch is collecting"
    );
}

/// One frame's load pass for library 1's show catalog, as the catalog request
/// serial it left: an armed replacement batch bumps the serial.
fn pass_catalog_request(app: &mut App) -> u64 {
    crate::gui_core::test_support::ensure_gui_destination(
        app,
        GuiDestinationKind::Podcasts { lib_idx: 1 },
    );
    podcast_state(app).catalog_request
}

/// A repaint beside an in-flight catalog starts no second chain
/// (gui-one-destination-ensure design D3, Risks; spec `gui-client`, "A repaint
/// starts no second load"): the root step keeps the open step's unloaded
/// guard, which counts the in-flight page marks and the collecting replacement
/// batch, so the frame's pass while the startup chain walks — and while a
/// refresh collects — arms nothing beside them.
#[test]
fn a_repaint_beside_an_in_flight_catalog_starts_no_second_chain() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.loading_pages.insert(0);
    });

    assert_eq!(
        pass_catalog_request(&mut app),
        0,
        "the startup chain's in-flight page started no second chain"
    );

    app.edit_audiobookshelf_browse_state_for_test(1, |state| state.loading_pages.clear());
    let armed = app.edit_audiobookshelf_browse_state_for_test(
        1,
        AudiobookshelfBrowseState::begin_catalog_replacement,
    );
    assert_eq!(
        pass_catalog_request(&mut app),
        armed,
        "the collecting replacement batch started no second chain"
    );
}

/// A failed show-list load is not retried by a repaint, and an open retries it
/// (gui-one-destination-ensure design Risks; spec `gui-client`, "A failed load
/// is not retried by a repaint"): the loader leaves the failure in the browse
/// state's `error` beside the still-unloaded list, the frame's root step
/// honours that mark, and the open clears it.
#[test]
fn a_failed_show_list_load_is_not_retried_by_a_repaint_but_an_open_retries_it() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.error = Some("the show list failed to load".into());
    });

    assert_eq!(
        pass_catalog_request(&mut app),
        0,
        "the repaint honoured the failed mark"
    );

    gui_podcast_open(&mut app, 1);
    assert_eq!(
        podcast_state(&app).catalog_request,
        1,
        "the open cleared the failed mark and retried the show list"
    );
}

/// A catalog replacement that removes the open show closes its band (change
/// `podcasts-grouped-tree-view` design D2): the core's commit already resets the
/// committed scope to `None`, and the destination's next load pass closes the
/// GUI's open group with it, so the open seed, the saved `show:{id}` entry, and
/// the core scope never name a show the catalog dropped.
#[test]
fn a_catalog_commit_that_removes_the_open_show_closes_its_band() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A")];
        state.total = 1;
    });
    open_show(&mut app, "show-a");
    consume_detail_completions(&mut app, 1);

    let request = app.edit_audiobookshelf_browse_state_for_test(
        1,
        AudiobookshelfBrowseState::begin_catalog_replacement,
    );
    let committed = app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.append_replacement_page(request, 0, 20, 1, vec![show("show-b", "Show B")]);
        state.commit_catalog_replacement(request)
    });
    assert!(committed, "the completed replacement published");
    assert_eq!(
        podcast_state(&app).detail_scope,
        PodcastDetailScope::None,
        "the commit resets the scope of the show it removed"
    );

    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Podcasts { lib_idx: 1 },
    );

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .podcast_open_groups
            .get(&1)
            .cloned()
            .flatten()),
        None,
        "the removed show's band closes with the core's scope"
    );
    assert_eq!(
        podcast_state(&app).detail_scope,
        PodcastDetailScope::None,
        "the pass commits the closed group, not the removed show"
    );
}

/// A user who closed every Podcasts group fetches no show's episodes (change
/// `podcasts-grouped-tree-view` design D4): the explicit closed state — an
/// entry the tree stores as `None` — commits the closed scope, so the show
/// catalog's own load is the only one the destination starts.
#[test]
fn a_closed_podcasts_tree_fetches_no_shows_episodes() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A"), show("show-b", "Show B")];
        state.total = 2;
    });
    open_group(&mut app, None);

    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Podcasts { lib_idx: 1 },
    );

    assert_eq!(
        podcast_state(&app).detail_scope,
        PodcastDetailScope::None,
        "a closed tree needs no show's episodes"
    );
    assert!(
        detail_marks(&app).is_empty(),
        "the fan-out requested no show's episodes"
    );
}

/// A library nobody has opened a group of yet paints its tree closed, so its
/// load pass fetches no show's episodes (change
/// `podcasts-grouped-tree-view` design D4): a missing open-group entry reads as
/// closed, and the show catalog's own load is the one the destination starts.
#[test]
fn a_never_opened_podcasts_library_fetches_no_shows_episodes() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    let started = pass_catalog_request(&mut app);
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A"), show("show-b", "Show B")];
        state.total = 2;
    });

    pass_catalog_request(&mut app);

    assert_eq!(started, 1, "the show catalog still loads");
    assert_eq!(
        podcast_state(&app).detail_scope,
        PodcastDetailScope::None,
        "an unopened tree needs no show's episodes"
    );
    assert!(
        detail_marks(&app).is_empty(),
        "the fan-out requested no show's episodes"
    );
}

/// Opening `Incoming` lands every listed show's episodes through the core's
/// bounded fan-out (change `podcasts-grouped-tree-view` design D4): the open
/// commits `AllShows`, so the fan-out requests both shows, and each landed
/// completion caches that show's episodes on the App — the data `Incoming`
/// filters by its rolling window.
#[test]
fn opening_incoming_lands_every_shows_episodes_through_the_fan_out() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A"), show("show-b", "Show B")];
        state.total = 2;
    });

    open_group(&mut app, Some(GuiPodcastGroup::Incoming));

    assert_eq!(
        podcast_state(&app).detail_scope,
        PodcastDetailScope::AllShows,
        "Incoming needs every listed show"
    );
    let marks = detail_marks(&app);
    assert_eq!(
        marks
            .iter()
            .map(|(show_id, _)| show_id.as_str())
            .collect::<Vec<_>>(),
        ["show-a", "show-b"],
        "the fan-out requested both shows' episodes"
    );
    consume_detail_completions(&mut app, marks.len());

    for (show_id, request) in &marks {
        app.send_lib_event_for_test(LibEvent::Audiobookshelf(
            AudiobookshelfEvent::DetailFetched {
                generation: generation(),
                request: *request,
                library_item_id: show_id.clone(),
                result: Ok(vec![episode(
                    show_id,
                    &format!("{show_id}-ep-1"),
                    Some(1_700_000_000),
                )]),
            },
        ));
    }
    while app.drain_lib_event() {}

    let state = podcast_state(&app);
    for show_id in ["show-a", "show-b"] {
        assert_eq!(
            state.detail_cache.get(show_id).map(Vec::len),
            Some(1),
            "the {show_id} episodes landed on the App"
        );
    }
}

/// Opening one show lands that show's episodes only (change
/// `podcasts-grouped-tree-view` design D4): the open commits the show scope the
/// core's bounded fan-out reads, so one show is requested and the other show's
/// episodes are never fetched.
#[test]
fn opening_a_show_loads_only_that_shows_episodes() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A"), show("show-b", "Show B")];
        state.total = 2;
    });

    open_show(&mut app, "show-b");

    assert_eq!(
        podcast_state(&app).detail_scope,
        PodcastDetailScope::Show("show-b".into()),
        "the open show scopes the fan-out"
    );
    let marks = detail_marks(&app);
    assert_eq!(marks.len(), 1, "one open show requests one show");
    assert_eq!(marks[0].0, "show-b");
    consume_detail_completions(&mut app, 1);

    app.send_lib_event_for_test(LibEvent::Audiobookshelf(
        AudiobookshelfEvent::DetailFetched {
            generation: generation(),
            request: marks[0].1,
            library_item_id: "show-b".into(),
            result: Ok(vec![episode("show-b", "show-b-ep-1", None)]),
        },
    ));
    while app.drain_lib_event() {}

    let state = podcast_state(&app);
    assert_eq!(
        state.detail_cache.get("show-b").map(Vec::len),
        Some(1),
        "the scoped show's episodes landed"
    );
    assert!(
        !state.detail_cache.contains_key("show-a"),
        "the unscoped show was never requested"
    );
}

/// Reopening a show whose episode fetch failed retries it (change
/// `podcasts-grouped-tree-view` design D4): the failure mark a repaint honours
/// is cleared by the user's own open, so the show's episodes are requested
/// again instead of staying empty for the session.
#[test]
fn reopening_a_failed_show_retries_it() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A"), show("show-b", "Show B")];
        state.total = 2;
    });

    open_show(&mut app, "show-b");
    consume_detail_completions(&mut app, 1);
    // The failed fetch's own landing: the mark is cleared from the in-flight
    // set and recorded as a failure, as the core's handler leaves it.
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.detail_loading_ids.remove("show-b");
        state.detail_failed_ids.insert("show-b".into());
    });

    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Podcasts { lib_idx: 1 },
    );
    assert!(
        detail_marks(&app).is_empty(),
        "the repaint honoured the failed mark"
    );

    open_show(&mut app, "show-b");

    assert!(
        !podcast_state(&app).detail_failed_ids.contains("show-b"),
        "the reopen cleared the failed mark"
    );
    let marks = detail_marks(&app);
    assert_eq!(
        marks
            .iter()
            .map(|(show_id, _)| show_id.as_str())
            .collect::<Vec<_>>(),
        ["show-b"],
        "the reopen retried the show that failed"
    );
    consume_detail_completions(&mut app, marks.len());
}

/// Reset UI State closes the Podcasts trees in the core too (change
/// `podcasts-grouped-tree-view` design D4): the open group's committed scope
/// returns to closed and its failure marks go with the open they belong to, so
/// a later refresh fetches no closed group's episodes.
#[test]
fn resetting_the_ui_state_closes_the_core_podcast_state() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A")];
        state.total = 1;
        state.detail_scope = PodcastDetailScope::Show("show-a".into());
        state.detail_failed_ids.insert("show-a".into());
    });
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.podcast_open_groups
            .insert(1, Some(GuiPodcastGroup::Show("show-a".to_owned())));
    });

    crate::gui_core::test_support::with_stub_gui(
        &mut app,
        crate::gui_core::GuiCore::reset_gui_ui_state,
    );

    let state = podcast_state(&app);
    assert_eq!(
        state.detail_scope,
        PodcastDetailScope::None,
        "the reset closes the committed scope with the tree"
    );
    assert!(
        state.detail_failed_ids.is_empty(),
        "the reset clears the group's failure marks"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .podcast_open_groups
            .get(&1)
            .cloned()
            .flatten()),
        None,
        "the reset closes the GUI's open group too"
    );
}

/// A refresh refetches the open group's episodes beside the show catalog
/// (change `podcasts-grouped-tree-view` design D4): the press reloads the
/// catalog and re-requests the one open show even though its episodes are
/// cached, while the closed shows' episodes are left alone.
#[test]
fn a_refresh_refetches_only_the_open_groups_episodes() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A"), show("show-b", "Show B")];
        state.total = 2;
        state.cache_detail("show-a".into(), vec![episode("show-a", "a-1", None)]);
        state.cache_detail("show-b".into(), vec![episode("show-b", "b-1", None)]);
    });
    open_show(&mut app, "show-a");

    crate::gui_core::test_support::apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    let state = podcast_state(&app);
    assert_eq!(
        state.catalog_request, 1,
        "the refresh refetched the show catalog"
    );
    let marks = detail_marks(&app);
    assert_eq!(
        marks
            .iter()
            .map(|(show_id, _)| show_id.as_str())
            .collect::<Vec<_>>(),
        ["show-a"],
        "the refresh refetched the open group's episodes alone"
    );
    assert_eq!(
        state.detail_cache.get("show-b").map(Vec::len),
        Some(1),
        "a closed show's episodes stay as they were"
    );
    consume_detail_completions(&mut app, marks.len());
}

/// A refresh of a closed tree refetches the show catalog alone (change
/// `podcasts-grouped-tree-view` design D4): the closed scope names no show, so
/// no episode fetch starts beside the catalog.
#[test]
fn a_refresh_of_a_closed_tree_fetches_no_shows_episodes() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A"), show("show-b", "Show B")];
        state.total = 2;
    });

    crate::gui_core::test_support::apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        },
    );

    assert_eq!(
        podcast_state(&app).catalog_request,
        1,
        "the refresh refetched the show catalog"
    );
    assert!(
        detail_marks(&app).is_empty(),
        "a closed tree's refresh fetched no show's episodes"
    );
}

/// An episode select stores the pick the Hero paints (row 10.1): the target's
/// provider identity is kept as the store names it, and an episode the landed
/// cache does not carry changes nothing.
#[test]
fn selecting_an_episode_stores_the_pick_and_ignores_a_stale_one() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state.shows = vec![show("show-a", "Show A")];
        state.cache_detail("show-a".into(), vec![episode("show-a", "ep-1", None)]);
    });

    let target = PodcastEpisodeTarget::new("show-a".into(), "ep-1".into());
    gui_podcast_select(&mut app, 1, &target);
    assert_eq!(
        podcast_picked_row(),
        Some(format!("podcast-show:show-a:{}", encoded(&target))),
        "the picked row is the select command's, under its own show band"
    );

    gui_podcast_select(
        &mut app,
        1,
        &PodcastEpisodeTarget::new("show-a".into(), "gone".into()),
    );
    assert_eq!(
        podcast_picked_row(),
        Some(format!("podcast-show:show-a:{}", encoded(&target))),
        "a stale episode id changes nothing"
    );
}

/// The presented destination set names both Audiobookshelf destinations, and
/// a location saved on the podcast library restores to it with no collection
/// persistence (row 10.1, contract d): the podcast library presents the
/// Podcasts tab at its own position, the active podcast destination's kind is
/// the Podcasts one, and the restore applies no saved checked set because the
/// Podcasts destination saves nothing (the spec's persistence rule).
#[test]
fn the_presented_tabs_include_a_podcast_library_and_a_saved_location_applies_no_selection() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();

    let tabs = gui_library_tabs(&app);
    let labels: Vec<&str> = tabs.tabs.iter().map(|tab| tab.label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Audiobooks", "Podcasts"],
        "each Audiobookshelf library presents its own destination"
    );
    assert_eq!(
        tabs.tabs.iter().map(|tab| tab.position).collect::<Vec<_>>(),
        [1, 2],
        "the podcast library's tab position follows the book library's"
    );
    assert_eq!(tabs.current, Some(2), "the active podcast tab is current");
    assert_eq!(
        gui_active_destination(&app),
        Some(crate::gui_core::gui_library::GuiDestinationKind::Podcasts { lib_idx: 1 }),
        "the active podcast destination's kind is the Podcasts one"
    );

    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Audiobookshelf, 1));
    let saved = GuiLaunchState {
        version: GUI_LAUNCH_STATE_VERSION,
        destination: TabIdentity::ServiceLibrary {
            kind: ServiceKind::Audiobookshelf,
            library_id: "lib-abs-podcasts".into(),
        },
        collections: Vec::new(),
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        incoming_windows: Vec::new(),
        movies_view_modes: Vec::new(),
    };
    let crate::gui_core::GuiLaunchOpen::Opened(opened) =
        crate::gui_core::test_support::open_launch_destination(&mut app, &saved)
    else {
        panic!("the catalog is presented, so the start has opened");
    };
    assert!(
        crate::gui_core::test_support::restore_launch_collections(&mut app, &saved, &opened),
        "the Podcasts destination applies no saved pill and needs no retry"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| {
            gui.podcast_open_groups.get(&1).cloned().flatten()
        }),
        None,
        "a saved location with no Podcasts entry opens no group"
    );
}

/// The Latest shelf's shared one-shot guard requests once (the shell half's
/// App-state move): a Podcasts tree paints no shelf, so only the core asks for
/// it, and its request set makes the second call load nothing.
#[test]
fn the_latest_shelfs_shared_guard_requests_once() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcast_app();

    assert!(!app.audiobookshelf_shelf_requested_for_test("lib-abs-podcasts"));
    assert!(
        app.ensure_audiobookshelf_latest_shelf("lib-abs-podcasts"),
        "the first call started the shelf fetch"
    );
    assert!(
        !app.ensure_audiobookshelf_latest_shelf("lib-abs-podcasts"),
        "the request set is single-flight"
    );
    assert!(app.audiobookshelf_shelf_requested_for_test("lib-abs-podcasts"));
}
