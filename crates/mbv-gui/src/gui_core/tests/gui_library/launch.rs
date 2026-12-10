//! The GUI launch file's tests: one save and restart round trip per
//! collection dropdown, each destination's list sort and List layout, and the
//! stale-id fallback to All.

use super::*;
use crate::gui_core::gui_library::list_layout;
use rstest::rstest;

const FEED_A: &str = "https://example.test/a";
const FEED_B: &str = "https://example.test/b";

/// A folder row of the feed-view library's root listing in the launch fixture.
fn folder_item(id: &str, name: &str) -> mbv_emby_model::EmbyItem {
    let mut item = make_item(name, "Folder");
    item.id = id.to_string();
    item.is_folder = true;
    item
}

/// A stub `App` with the active destination and landed catalog of one
/// collection dropdown: the saved selection's own identities, and no fetch
/// behind the install, so the test observes the launch path alone.
fn launch_roundtrip_app(target: &GuiCollectionTarget) -> App {
    match target {
        GuiCollectionTarget::Podcasts(_) => {
            let mut app = make_app_stub();
            app.seed_gui_abs_libraries_for_test();
            app.seed_gui_podcast_shows_for_test(1, &[("show-a", "Show A"), ("show-b", "Show B")]);
            app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Audiobookshelf, 1));
            app
        }
        GuiCollectionTarget::Feeds => {
            let mut app = make_app_stub();
            app.seed_gui_feeds_for_test(&[("Feed A", FEED_A), ("Feed B", FEED_B)]);
            app.seed_active_tab_for_test(TabSelection::Feeds);
            app
        }
        GuiCollectionTarget::EmbyFeed(_) => {
            let mut app = make_app_stub();
            let mut config = app.config_for_test(|config| config.clone());
            config.server_url = "http://127.0.0.1:1".into();
            install_test_emby(&mut app, config);
            app.config_for_test(|config| config.feed_view_libraries = vec!["youtube".into()]);
            app.disconnect_emby_client_for_test();
            let mut library = make_item("YouTube", "CollectionFolder");
            library.id = "lib-feed".into();
            library.collection_type = "homevideos".into();
            library.is_folder = true;
            let mut tab = LibraryTab::new(library);
            tab.nav_stack.push(level(
                "lib-feed",
                "YouTube",
                vec![
                    folder_item("folder-a", "Folder A"),
                    folder_item("folder-b", "Folder B"),
                ],
            ));
            app.push_library_for_test(tab);
            app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
            app
        }
        GuiCollectionTarget::EmbyLibraries(_) => {
            let mut app = make_app_stub();
            for (id, name) in [("lib-a", "Movies A"), ("lib-b", "Movies B")] {
                let mut library = make_item(name, "CollectionFolder");
                library.id = id.into();
                library.collection_type = "movies".into();
                library.is_folder = true;
                app.push_library_for_test(LibraryTab::new(library));
            }
            app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
            app
        }
    }
}

/// Seed one destination's session selection as the user's presses leave it.
fn seed_launch_selection(app: &mut App, target: &GuiCollectionTarget, keys: &[&str]) {
    let _ = app;
    let set = GuiCollectionSet::Checked(keys.iter().map(ToString::to_string).collect());
    let selection = GuiCollectionSelection { set };
    crate::gui_core::test_support::stub_gui_state(|state| match target {
        GuiCollectionTarget::Podcasts(lib_idx) => {
            state.podcast_libs.entry(*lib_idx).or_default().selection = selection;
        }
        GuiCollectionTarget::Feeds => {
            state.feeds_selection.selection = selection;
        }
        GuiCollectionTarget::EmbyFeed(lib_idx) => {
            state.emby_feed_sets.insert(*lib_idx, selection);
        }
        GuiCollectionTarget::EmbyLibraries(lib_idx) => {
            state.emby_library_sets.insert(*lib_idx, selection);
        }
    });
}

/// The stored set one destination holds after the restore.
fn restored_launch_selection(app: &App, target: &GuiCollectionTarget) -> GuiCollectionSet {
    let _ = app;
    crate::gui_core::test_support::stub_gui_state(|state| match target {
        GuiCollectionTarget::Podcasts(lib_idx) => state
            .podcast_libs
            .get(lib_idx)
            .expect("the set was restored")
            .selection
            .set
            .clone(),
        GuiCollectionTarget::Feeds => state.feeds_selection.selection.set.clone(),
        GuiCollectionTarget::EmbyFeed(lib_idx) => state
            .emby_feed_sets
            .get(lib_idx)
            .expect("the set was restored")
            .set
            .clone(),
        GuiCollectionTarget::EmbyLibraries(lib_idx) => state
            .emby_library_sets
            .get(lib_idx)
            .expect("the set was restored")
            .set
            .clone(),
    })
}

/// Seed one destination's sort as the user's press leaves it (gui-flat-list-sort
/// design D10).
fn seed_launch_sort(app: &mut App, sort: (GuiSortTarget, GuiListSort)) {
    set_gui_list_sort(app, sort.0, sort.1);
}

/// Every collection dropdown's checked set, in saved order, and its list sort,
/// survive a save and a restart (bug fix: only Music used to persist;
/// gui-flat-list-sort design D10). Music's own entry is
/// [`a_saved_music_entry_restores_its_group_ids`]'s, because the destination
/// paints no dropdown (change `tree-accordion-library-roots` design D8).
#[rstest]
#[case::podcasts(
    GuiCollectionTarget::Podcasts(1),
    &["show-a", "show-b"],
    Some((GuiSortTarget::Podcasts(1), GuiListSort::Oldest))
)]
#[case::feeds(
    GuiCollectionTarget::Feeds,
    &[FEED_B, FEED_A],
    Some((GuiSortTarget::Feeds, GuiListSort::Oldest))
)]
#[case::emby_feed(
    GuiCollectionTarget::EmbyFeed(0),
    &["folder-b", "folder-a"],
    Some((GuiSortTarget::Library(0), GuiListSort::Oldest))
)]
fn a_saved_checked_set_restores_as_saved(
    #[case] target: GuiCollectionTarget,
    #[case] keys: &[&str],
    #[case] sort: Option<(GuiSortTarget, GuiListSort)>,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut source = launch_roundtrip_app(&target);
    seed_launch_selection(&mut source, &target, keys);
    if let Some(sort) = sort {
        seed_launch_sort(&mut source, sort);
    }
    let saved = crate::gui_core::GuiCore::new(source).gui_launch_state();
    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");

    let mut restored = launch_roundtrip_app(&target);

    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut restored, &loaded),
        GuiLaunchOpen::Opened(_)
    ));
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut restored,
        &loaded,
        &loaded.destination
    ));
    let set = restored_launch_selection(&restored, &target);
    let expected: Vec<String> = keys.iter().map(ToString::to_string).collect();
    assert_eq!(set.checked_keys(), expected.as_slice());
    if let Some((sort_target, expected_sort)) = sort {
        assert_eq!(
            gui_list_sort(&restored, sort_target),
            expected_sort,
            "the destination's saved sort restores"
        );
    }
}

/// The Music entry keeps the launch file's shape and round-trips the album its
/// Hero keeps as one pick under the collection that holds it (change
/// `tree-accordion-library-roots` design D9): the destination paints no
/// collection dropdown, so no collection target names it, and the entry saves
/// `Music` as its target with the pick. Task 7.3 saves the open collection in
/// the entry's ids.
#[test]
fn a_saved_music_entry_round_trips_the_kept_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut source = app_with_music_groups(&http);
    source.disconnect_emby_client_for_test();
    crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(
                HIPHOP.to_string(),
                GuiGroupAlbums::Loaded(vec![stored_album(
                    "alb-paul",
                    "Paul's Boutique",
                    "Beastie Boys",
                    1989,
                )]),
            );
        state
            .music_kept_albums
            .insert(MusicDestination::emby(0), "alb-paul".to_string());
    });
    // The one read of the session's own state: the core takes the stub state,
    // so the save sees the kept album and the restore below starts empty.
    let saved =
        crate::gui_core::test_support::core_holding_stub_gui(&mut source).gui_launch_state();
    let entry = saved.collections.first().expect("the Music entry saves");
    assert_eq!(entry.target, mbv_config::GuiLaunchCollectionTarget::Music);
    assert_eq!(
        entry.picks,
        [mbv_config::GuiGroupPick {
            group_id: HIPHOP.to_string(),
            album_id: "alb-paul".to_string(),
        }],
        "the entry saves one pick, under the collection that holds the album"
    );
    assert!(
        entry.group_ids.is_empty(),
        "no open collection saves here yet"
    );
    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");

    let mut restored = app_with_music_groups(&http);
    restored.disconnect_emby_client_for_test();

    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut restored, &loaded),
        GuiLaunchOpen::Opened(_)
    ));
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut restored,
        &loaded,
        &loaded.destination
    ));
    let kept = crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_kept_albums
            .get(&MusicDestination::emby(0))
            .cloned()
    });
    assert_eq!(
        kept,
        Some("alb-paul".to_string()),
        "the saved pick is the destination's kept album again"
    );
}

/// A saved entry restores through the destination it names, not through the
/// destination that was active at exit (gui-collection-dropdown "The
/// collection selection persists per destination", scenario "Non-Music
/// selections survive a restart"): Music is the opened destination and holds
/// no saved entry, and the saved Feeds entry still installs through the Feeds
/// site.
#[test]
fn a_saved_entry_of_a_destination_that_was_not_active_restores() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    app.disconnect_emby_client_for_test();
    app.seed_gui_feeds_for_test(&[("Feed A", FEED_A), ("Feed B", FEED_B)]);
    let destination = saved_music_identity();
    let state = mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: destination.clone(),
        collections: vec![mbv_config::GuiDestinationCollections {
            destination: mbv_config::TabIdentity::Feeds,
            target: mbv_config::GuiLaunchCollectionTarget::Feeds,
            group_ids: vec![FEED_B.to_string()],
            order: None,
            picks: Vec::new(),
        }],
        shows_view: mbv_config::GuiLaunchShowsView::All,
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
    };

    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        &state,
        &destination
    ));

    let set = restored_launch_selection(&app, &GuiCollectionTarget::Feeds);
    let expected = vec![FEED_B.to_string()];
    assert_eq!(
        set.checked_keys(),
        expected.as_slice(),
        "the saved Feeds entry installs although Music was the opened destination"
    );
}

/// A saved entry of a resting destination installs (gui-collection-dropdown
/// design D13; change `tree-accordion-library-roots` design D9): a Music
/// library the session has not opened holds no group list, so the restore must
/// not wait for a catalog the resting tab never loads — the saved pick installs
/// as saved, and the Hero falls back when the album is gone.
#[test]
fn a_saved_resting_music_pick_installs_without_a_group_list() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_music_levels_for_test(&["group", "album"]);
    let mut library = make_item("Music", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "music".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    let destination = saved_music_identity();
    let state = mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: destination.clone(),
        collections: vec![mbv_config::GuiDestinationCollections {
            destination: destination.clone(),
            target: mbv_config::GuiLaunchCollectionTarget::Music,
            group_ids: Vec::new(),
            order: None,
            picks: vec![mbv_config::GuiGroupPick {
                group_id: SOUL.to_string(),
                album_id: "alb-3ft".to_string(),
            }],
        }],
        shows_view: mbv_config::GuiLaunchShowsView::All,
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
    };

    assert!(
        crate::gui_core::test_support::restore_launch_collections(&mut app, &state, &destination),
        "a resting destination's entry needs no retry"
    );

    let kept = crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_kept_albums
            .get(&MusicDestination::emby(0))
            .cloned()
    });
    assert_eq!(
        kept,
        Some("alb-3ft".to_string()),
        "the saved pick installs with no group list to check it against"
    );
}

/// A tab switch between the opened destination and a saved entry whose
/// destination catalog can still land abandons the restore (design D9): the
/// Podcasts entry waits while the Audiobookshelf catalog is still connecting,
/// the user opens Podcasts, and the settled catalog installs no saved show
/// under the destination the user moved to.
#[test]
fn a_mid_restore_destination_switch_applies_no_saved_set() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_podcast_shows_for_test(1, &[("show-a", "Show A")]);
    app.seed_audiobookshelf_runtime_starting_for_test(true);
    let destination = saved_music_identity();
    let state = mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: destination.clone(),
        collections: vec![mbv_config::GuiDestinationCollections {
            destination: mbv_config::TabIdentity::ServiceLibrary {
                kind: mbv_queue::ServiceKind::Audiobookshelf,
                library_id: "lib-abs-podcasts".into(),
            },
            target: mbv_config::GuiLaunchCollectionTarget::Podcasts,
            group_ids: vec!["show-a".to_string()],
            order: None,
            picks: Vec::new(),
        }],
        shows_view: mbv_config::GuiLaunchShowsView::All,
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
    };

    assert!(
        !crate::gui_core::test_support::restore_launch_collections(&mut app, &state, &destination),
        "the Podcasts entry waits while its catalog can still land"
    );

    // The user opens Podcasts, and the Audiobookshelf catalog settles.
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Audiobookshelf, 1));
    app.seed_audiobookshelf_runtime_starting_for_test(false);

    assert!(
        crate::gui_core::test_support::restore_launch_collections(&mut app, &state, &destination),
        "the switch abandons the restore"
    );
    assert!(
        !crate::gui_core::test_support::stub_gui_state(|state| state.podcast_libs.contains_key(&1)),
        "the saved show never installs under the destination the user moved to"
    );
}

/// A saved pick whose collection the library no longer holds keeps no album
/// (gui-collection-dropdown "The collection selection persists per
/// destination", scenario "A saved collection no longer exists"), so the Hero
/// falls back to the first album of the first collection.
#[test]
fn a_saved_pick_whose_collection_vanished_keeps_no_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    let destination = saved_music_identity();
    let state = mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: destination.clone(),
        collections: vec![mbv_config::GuiDestinationCollections {
            destination: destination.clone(),
            target: mbv_config::GuiLaunchCollectionTarget::Music,
            group_ids: Vec::new(),
            order: None,
            picks: vec![mbv_config::GuiGroupPick {
                group_id: "grp-gone".to_string(),
                album_id: "alb-gone".to_string(),
            }],
        }],
        shows_view: mbv_config::GuiLaunchShowsView::All,
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
    };

    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        &state,
        &destination
    ));

    assert!(
        !crate::gui_core::test_support::stub_gui_state(|state| state
            .music_kept_albums
            .contains_key(&MusicDestination::emby(0))),
        "a pick of a vanished collection keeps no album"
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "the restore fetches nothing"
    );
}

/// A stub `App` whose catalog holds two Movies libraries, as a fresh start
/// presents them: Home is active, so the launch restore's first phase opens
/// Home (change `aggregate-libraries` design D5).
fn aggregate_launch_app() -> App {
    let mut app = make_app_stub();
    for (id, name) in [("lib-a", "Movies A"), ("lib-b", "Movies B")] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.into();
        library.collection_type = "movies".into();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app
}

/// The saved identity of one Emby library.
fn emby_library_identity(id: &str) -> mbv_config::TabIdentity {
    mbv_config::TabIdentity::ServiceLibrary {
        kind: mbv_queue::ServiceKind::Emby,
        library_id: id.to_string(),
    }
}

/// Contract (change `aggregate-libraries` design D5): an aggregate
/// destination's checked member set saves under the lead member's library id
/// and restores there, so the members' selection survives a restart.
#[test]
fn a_saved_aggregate_member_set_restores_under_the_lead_identity() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let target = GuiCollectionTarget::EmbyLibraries(0);
    let mut source = launch_roundtrip_app(&target);
    seed_launch_selection(&mut source, &target, &["lib-b"]);
    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut source, |core| core.gui_launch_state());
    let entry = saved.collections.first().expect("the selection saves");
    assert_eq!(entry.destination, emby_library_identity("lib-a"));
    assert_eq!(
        entry.target,
        mbv_config::GuiLaunchCollectionTarget::Libraries
    );
    assert_eq!(entry.group_ids, ["lib-b".to_string()].as_slice());

    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");

    // A fresh Client: the set must install from the file, not from a state a
    // test left behind.
    crate::gui_core::test_support::stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut restored = launch_roundtrip_app(&target);
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut restored, &loaded),
        GuiLaunchOpen::Opened(_)
    ));
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut restored,
        &loaded,
        &loaded.destination
    ));

    let set = restored_launch_selection(&restored, &target);
    assert_eq!(set.checked_keys(), ["lib-b".to_string()].as_slice());
}

/// Contract (design D5): the launch file names an aggregate destination by its
/// lead member's library id even when a navigation left a non-lead member
/// active.
#[test]
fn an_aggregate_destination_saves_under_its_lead_identity() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = launch_roundtrip_app(&GuiCollectionTarget::EmbyLibraries(0));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 1));

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.gui_launch_state());

    assert_eq!(saved.destination, emby_library_identity("lib-a"));
}

/// Contract (design D5): a saved destination identity that names a non-lead
/// member is discarded, so that destination opens with defaults.
#[test]
fn a_saved_non_lead_member_identity_restores_no_selection() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = aggregate_launch_app();
    let destination = emby_library_identity("lib-b");
    let state = mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: destination.clone(),
        collections: vec![mbv_config::GuiDestinationCollections {
            destination,
            target: mbv_config::GuiLaunchCollectionTarget::Libraries,
            group_ids: vec!["lib-b".to_string()],
            order: None,
            picks: Vec::new(),
        }],
        shows_view: mbv_config::GuiLaunchShowsView::All,
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
    };

    assert_eq!(
        crate::gui_core::test_support::open_launch_destination(&mut app, &state),
        GuiLaunchOpen::Opened(mbv_config::TabIdentity::Home),
        "the start opens Home, whatever the saved identity names"
    );
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        &state,
        &mbv_config::TabIdentity::Home
    ));

    assert!(
        !crate::gui_core::test_support::stub_gui_state(|state| state
            .emby_library_sets
            .contains_key(&0)),
        "the non-lead identity restores nothing: the destination keeps its defaults"
    );
}

/// Contract (design D5): a saved member selection whose ids are no longer
/// members falls back to All through the collection site's retention.
#[test]
fn a_saved_member_no_longer_a_member_restores_as_all() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = aggregate_launch_app();
    let destination = emby_library_identity("lib-a");
    let state = mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: destination.clone(),
        collections: vec![mbv_config::GuiDestinationCollections {
            destination,
            target: mbv_config::GuiLaunchCollectionTarget::Libraries,
            group_ids: vec!["lib-gone".to_string()],
            order: None,
            picks: Vec::new(),
        }],
        shows_view: mbv_config::GuiLaunchShowsView::All,
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
    };

    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        &state,
        &mbv_config::TabIdentity::Home
    ));

    assert!(
        !crate::gui_core::test_support::stub_gui_state(|state| state
            .emby_library_sets
            .contains_key(&0)),
        "the vanished member restores as All: no entry is stored"
    );
}

/// Contract (emby-favourites design D5): only Shows persists — a Favourites
/// choice on a Music library saves no view, so the field stays All.
#[test]
fn a_music_favourites_choice_saves_no_view() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_music_levels_for_test(&["group", "album"]);
    let mut library = make_item("Music", "CollectionFolder");
    library.id = "lib-music".into();
    library.collection_type = "music".into();
    app.push_library_for_test(mbv_ui_model::library_tab::LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_views.insert(0, GuiLibraryView::Favourites)
    });

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.gui_launch_state());
    assert_eq!(saved.shows_view, mbv_config::GuiLaunchShowsView::All);
}

/// Contract (design D14): the Shows view saves in its own launch field and an
/// old file without the field loads as All.
#[test]
fn the_shows_view_survives_a_restart() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = "lib-tv".into();
    library.collection_type = "tvshows".into();
    app.push_library_for_test(mbv_ui_model::library_tab::LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_views.insert(0, GuiLibraryView::Upcoming)
    });

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.gui_launch_state());
    assert_eq!(saved.shows_view, mbv_config::GuiLaunchShowsView::Upcoming);

    // A Favourites choice does not survive a restart: it saves as All
    // (emby-favourites design D5, spec "Favourites does not survive a
    // restart").
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_views.insert(0, GuiLibraryView::Favourites)
    });
    let saved_favourites =
        crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.gui_launch_state());
    assert_eq!(
        saved_favourites.shows_view,
        mbv_config::GuiLaunchShowsView::All
    );
    // The round trip below still saves and restores the Upcoming choice, so
    // the shared stub state carries it again.
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_views.insert(0, GuiLibraryView::Upcoming)
    });
    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");
    let mut restored = make_app_stub();
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = "lib-tv".into();
    library.collection_type = "tvshows".into();
    restored.push_library_for_test(mbv_ui_model::library_tab::LibraryTab::new(library));

    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut restored, &loaded),
        GuiLaunchOpen::Opened(_)
    ));
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| state.library_views.get(&0).copied()),
        Some(GuiLibraryView::Upcoming),
        "the restored launch installs the saved Shows view"
    );
    // The Client state belongs to one Client, so the fresh start begins with a
    // fresh one (task 8.1): the state the old file restores into carries no
    // view from the start before it.
    crate::gui_core::test_support::stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });

    let old = mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: mbv_config::TabIdentity::ServiceLibrary {
            kind: mbv_queue::ServiceKind::Emby,
            library_id: "lib-tv".to_string(),
        },
        collections: Vec::new(),
        shows_view: mbv_config::GuiLaunchShowsView::All,
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
    };
    // The Client state belongs to one Client, so the fresh start begins with a
    // fresh one (task 8.1): the state the old file restores into carries no
    // view from the start before it.
    crate::gui_core::test_support::stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut fresh = make_app_stub();
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = "lib-tv".into();
    library.collection_type = "tvshows".into();
    library.is_folder = true;
    fresh.push_library_for_test(mbv_ui_model::library_tab::LibraryTab::new(library));
    crate::gui_core::test_support::open_launch_destination(&mut fresh, &old);
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| state.library_views.get(&0).copied()),
        Some(GuiLibraryView::All),
        "an old file with no view opens on All"
    );
}

/// The List layout survives a save and a restart keyed by the destination's
/// stable identity (gui-library-first-layout design D7): the destination the
/// session laid out opens in its saved layout, and a destination with no saved
/// layout opens as Compact.
#[test]
fn a_saved_list_layout_survives_a_restart_keyed_by_identity() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = aggregate_launch_app();
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ListLayout {
            target: GuiLayoutList::Home,
            layout: GuiListLayout::Thumbnails,
        },
    );
    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.gui_launch_state());
    assert_eq!(
        saved.layouts,
        vec![mbv_config::GuiLaunchListLayout {
            destination: mbv_config::TabIdentity::Home,
            layout: mbv_config::GuiLaunchLayout::Thumbnails,
        }],
        "the Home layout saves under the destination's stable identity"
    );

    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");

    // The Client state belongs to one Client, so the fresh start begins with a
    // fresh one: the restored layout must come from the file.
    crate::gui_core::test_support::stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut restored = aggregate_launch_app();
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut restored, &loaded),
        GuiLaunchOpen::Opened(_)
    ));

    let home = crate::gui_core::test_support::with_stub_gui(&mut restored, |core| {
        list_layout(&core.app, &core.gui, GuiLayoutList::Home)
    });
    assert_eq!(
        home,
        Some(GuiListLayout::Thumbnails),
        "the saved layout installs under the destination's identity"
    );
    let library = crate::gui_core::test_support::with_stub_gui(&mut restored, |core| {
        list_layout(&core.app, &core.gui, GuiLayoutList::Library(0))
    });
    assert_eq!(
        library,
        Some(GuiListLayout::Compact),
        "a destination with no saved layout opens as Compact"
    );
}
