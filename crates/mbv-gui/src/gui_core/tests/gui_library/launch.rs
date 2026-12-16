//! The GUI launch file's tests: one save and restart round trip per
//! collection dropdown, each destination's list sort and List layout, and the
//! stale-id fallback to All. The Music entry's own tests live in the `music`
//! child module, because the destination paints no dropdown.

use super::*;
use crate::gui_core::gui_library::list_layout;
use rstest::rstest;

mod music;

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
            // The feed-group tree keeps one open group, so a saved selection
            // seeds that group: the last key the set names.
            let group = keys
                .last()
                .map(|key| crate::gui_core::GuiEmbyFeedGroup::Folder((*key).to_string()));
            state.emby_feed_open_groups.insert(*lib_idx, group);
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
        GuiCollectionTarget::EmbyFeed(lib_idx) => {
            // The feed-group tree's one open group is the destination's
            // selection: the open folder is the checked key, and a category
            // group — or a closed tree — is All.
            match state.emby_feed_open_groups.get(lib_idx) {
                Some(Some(crate::gui_core::GuiEmbyFeedGroup::Folder(id))) => {
                    GuiCollectionSet::Checked(vec![id.clone()])
                }
                _ => GuiCollectionSet::ALL,
            }
        }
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
/// gui-flat-list-sort design D10). Music's own entry is the `music` child
/// module's, because the destination paints no dropdown (change
/// `tree-accordion-library-roots` design D8).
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
    &["folder-b"],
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
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        feed_incoming_windows: Vec::new(),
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
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        feed_incoming_windows: Vec::new(),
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
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        feed_incoming_windows: Vec::new(),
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
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        feed_incoming_windows: Vec::new(),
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

/// A stub `App` whose one library is the active Shows destination.
fn shows_launch_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = "lib-tv".into();
    library.collection_type = "tvshows".into();
    app.push_library_for_test(mbv_ui_model::library_tab::LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// Contract: the section the Shows tree left open survives a restart (including
/// migrating an older single-letter key to its three-letter group), and closing
/// every section restores none.
#[rstest]
#[case::a_group(
    Some("shows-section:group-d-f"),
    Some(crate::gui_core::GuiShowsSection::Group(crate::gui_core::GuiShowsLetterGroup::Df))
)]
#[case::legacy_letter(
    Some("shows-section:letter-D"),
    Some(crate::gui_core::GuiShowsSection::Group(crate::gui_core::GuiShowsLetterGroup::Df))
)]
#[case::every_section_closed(None, None)]
fn the_open_shows_section_survives_a_restart(
    #[case] report: Option<&str>,
    #[case] expected: Option<crate::gui_core::GuiShowsSection>,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = shows_launch_app();
    let act = crate::bridge::intent::GuiListAct::OpenCollection(
        report.map(crate::bridge::frame::list::GuiRowKey::new),
    );
    let saved = crate::gui_core::test_support::with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&act);
        core.gui_launch_state()
    });
    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");
    // The Client state belongs to one Client, so the next start has a fresh one.
    crate::gui_core::test_support::stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut restored = shows_launch_app();

    crate::gui_core::test_support::restore_launch_collections(
        &mut restored,
        &loaded,
        &loaded.destination,
    );

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut restored, 0);
    assert_eq!(projection.open_section, expected);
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

/// Build a stub `App` hosting Music, Shows, Movies, Audiobooks, Podcasts, and
/// Feeds destinations for the cross-list pick round-trip test.
fn all_lists_launch_app(http: &MockHttp) -> App {
    let mut app = app_with_music_groups(http);
    app.disconnect_emby_client_for_test();
    for (id, name, kind) in [
        ("lib-tv", "Shows", "tvshows"),
        ("lib-movies", "Movies", "movies"),
    ] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.into();
        library.collection_type = kind.into();
        app.push_library_for_test(LibraryTab::new(library));
    }
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_feeds_for_test(&[("Feed A", FEED_A)]);
    app
}

struct AllListsPicks {
    home_row: crate::gui_core::GuiHomeRowId,
    podcast_target: mbv_ui_msg::PodcastEpisodeTarget,
    artist_pick: crate::gui_core::gui_library::GuiMusicArtistPagePick,
}

impl AllListsPicks {
    fn sample() -> Self {
        Self {
            home_row: crate::gui_core::GuiHomeRowId::Recent(
                mbv_queue::QueueItemContentId::Subsonic {
                    library_id: "sub:1".to_owned(),
                    track_id: "trk:9".to_owned(),
                },
            ),
            podcast_target: mbv_ui_msg::PodcastEpisodeTarget::new(
                "show-1".to_owned(),
                "ep-42".to_owned(),
            ),
            artist_pick: crate::gui_core::gui_library::GuiMusicArtistPagePick {
                collection: "grp-hiphop".to_owned(),
                artist_key: mbv_ui_model::music_grouping::ArtistKey::Service("art-1".to_owned()),
            },
        }
    }
}

fn seed_all_list_picks(picks: &AllListsPicks) {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.home_selection.set(picks.home_row.clone());
        gui.feeds_selection
            .picked_entry
            .set("https://example.test/a::guid-1".to_owned());
        gui.music_artist_pages
            .entry(MusicDestination::emby(0))
            .or_default()
            .set(picks.artist_pick.clone());
        let shows = gui.tv_shows.entry(1).or_default();
        shows.series_id.set("ser-9".to_owned());
        shows.row.set("shows-season:ser-9:sea-2".to_owned());
        gui.emby_libs
            .entry(2)
            .or_default()
            .picked_row
            .set("mov-7".to_owned());
        gui.favourites_picks
            .entry("lib-movies".to_owned())
            .or_default()
            .set("mov-fav".to_owned());
        gui.abs_libs
            .entry(0)
            .or_default()
            .picked_book
            .set("book-3".to_owned());
        gui.podcast_libs
            .entry(1)
            .or_default()
            .picked_episode
            .set(picks.podcast_target.clone());
        gui.playlists_pick.set("pl-roadtrip".to_owned());
    });
}

fn assert_all_list_picks_restored(picks: &AllListsPicks) {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        assert_eq!(gui.home_selection.saved(), Some(&picks.home_row));
        assert_eq!(
            gui.feeds_selection.picked_entry.saved().map(String::as_str),
            Some("https://example.test/a::guid-1")
        );
        assert_eq!(
            gui.music_artist_pages
                .get(&MusicDestination::emby(0))
                .and_then(|pick| pick.saved()),
            Some(&picks.artist_pick)
        );
        let shows = gui.tv_shows.get(&1).expect("Shows pick restored");
        assert_eq!(shows.series_id.saved().map(String::as_str), Some("ser-9"));
        assert_eq!(
            shows.row.saved().map(String::as_str),
            Some("shows-season:ser-9:sea-2")
        );
        assert_eq!(
            gui.emby_libs
                .get(&2)
                .and_then(|sel| sel.picked_row.saved())
                .map(String::as_str),
            Some("mov-7")
        );
        assert_eq!(
            gui.favourites_picks
                .get("lib-movies")
                .and_then(|pick| pick.saved())
                .map(String::as_str),
            Some("mov-fav")
        );
        assert_eq!(
            gui.abs_libs
                .get(&0)
                .and_then(|sel| sel.picked_book.saved())
                .map(String::as_str),
            Some("book-3")
        );
        assert_eq!(
            gui.podcast_libs
                .get(&1)
                .and_then(|sel| sel.picked_episode.saved()),
            Some(&picks.podcast_target)
        );
        assert_eq!(
            gui.playlists_pick.saved().map(String::as_str),
            Some("pl-roadtrip")
        );
    });
}

/// Contract: selected items across every list (Home, Feeds, Shows, plain Emby
/// and its Favourites view, Audiobooks, Podcasts, Music artist page, and
/// Playlists) survive a save, reload, and restore cycle.
#[test]
fn selected_items_across_all_lists_survive_a_restart() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut source = all_lists_launch_app(&http);
    let picks = AllListsPicks::sample();
    seed_all_list_picks(&picks);

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut source, |core| core.gui_launch_state());
    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");

    crate::gui_core::test_support::stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut restored = all_lists_launch_app(&http);
    let GuiLaunchOpen::Opened(opened) =
        crate::gui_core::test_support::open_launch_destination(&mut restored, &loaded)
    else {
        panic!("the catalog is present, so phase 1 opens");
    };
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut restored,
        &loaded,
        &opened
    ));
    assert_all_list_picks_restored(&picks);
}
