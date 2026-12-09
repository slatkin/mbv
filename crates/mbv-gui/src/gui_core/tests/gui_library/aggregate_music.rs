//! Tests of an aggregate Music destination's collection selector (change
//! `aggregate-libraries` design D3): the member libraries replace the single
//! library's groups, and a checked member narrows the effective set.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;

/// A stub `App` whose two Grouped Music libraries aggregate at index 0, with
/// distinct library ids so the member catalog is readable.
fn app_with_aggregate_music(http: &MockHttp) -> App {
    let mut app = app_with_music_groups(http);
    let mut library = make_item("Music B", "CollectionFolder");
    library.id = "lib-music-b".into();
    library.collection_type = "music".into();
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(
        "lib-music-b",
        "Music B",
        vec![group_item("grp-b", "Group B")],
    ));
    app.push_library_for_test(tab);
    app
}

/// An aggregate Music destination's dropdown lists its member libraries where
/// a single library lists groups, and starts on All (change
/// `aggregate-libraries` "Member libraries are the selector").
#[test]
fn an_aggregate_music_dropdown_lists_its_member_libraries() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_aggregate_music(&http);

    let projection = gui_music_projection(&mut app, 0);

    let entries: Vec<(&str, &str)> = projection
        .collections
        .entries
        .iter()
        .map(|entry| (entry.key.as_str(), entry.name.as_str()))
        .collect();
    assert_eq!(
        entries,
        [(LIB_ID, "Music"), ("lib-music-b", "Music B")],
        "the members replace the groups as the dropdown's entries"
    );
    assert!(projection.collections.all, "the aggregate starts on All");
}

/// Checking one aggregate member stores that library and narrows the effective
/// checked set to it (change `aggregate-libraries` "A checked set narrows the
/// list").
#[test]
fn checking_an_aggregate_member_stores_the_member_library() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_aggregate_music(&http);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
            key: "lib-music-b".to_string(),
        },
    );

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| {
            state
                .library_groups
                .get(&MusicDestination::emby(0))
                .map(|stored| stored.set.clone())
        }),
        Some(GuiCollectionSet::Checked(vec!["lib-music-b".to_string()])),
        "the checked member library is the stored selection"
    );
    let projection = gui_music_projection(&mut app, 0);
    let checked: Vec<&str> = projection
        .collections
        .entries
        .iter()
        .filter(|entry| entry.checked)
        .map(|entry| entry.key.as_str())
        .collect();
    assert_eq!(
        checked,
        ["lib-music-b"],
        "the effective set checks only the member the user chose"
    );
}

/// A single Music library keeps its group catalog (change
/// `aggregate-libraries` "Group level kept when aggregation is off").
#[test]
fn a_single_music_library_still_lists_its_groups() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);

    let projection = gui_music_projection(&mut app, 0);

    let keys: Vec<&str> = projection
        .collections
        .entries
        .iter()
        .map(|entry| entry.key.as_str())
        .collect();
    assert_eq!(
        keys,
        [HIPHOP, SOUL],
        "a single library still lists its groups"
    );
}

/// A stub `App` whose aggregate Music destination holds both members' loaded
/// album lists, each keyed by its member library index and library id (the
/// member's implicit group id once it is album-only).
fn app_with_aggregate_albums(first: Vec<MusicAlbum>, second: Vec<MusicAlbum>) -> App {
    let http = MockHttp::new();
    let app = app_with_aggregate_music(&http);
    crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(LIB_ID.to_string(), GuiGroupAlbums::Loaded(first));
        state
            .music_albums
            .entry(MusicDestination::emby(1))
            .or_default()
            .insert("lib-music-b".to_string(), GuiGroupAlbums::Loaded(second));
    });
    app
}

/// The destination's album ids, sorted so the assertion reads the set of
/// albums without depending on collection, artist, or release order.
fn union_album_ids(projection: &GuiMusicProjection) -> Vec<String> {
    let mut ids: Vec<String> = projection
        .collection_artists
        .iter()
        .flat_map(|collection| &collection.artists)
        .flat_map(|artist| &artist.albums)
        .map(|album| album.album_id.clone())
        .collect();
    ids.sort_unstable();
    ids
}

/// All unions both members' loaded albums into one list (change
/// `aggregate-libraries` "Member libraries are the selector").
#[test]
fn an_aggregate_all_unions_the_members_loaded_albums() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_albums(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album("alb-b", "Member B Album", "Artist B", 1990)],
    );

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        union_album_ids(&projection),
        ["alb-b", "alb-ill"],
        "All shows the union of both members' albums"
    );
}

/// A checked member stays the Hero's pick scope while every member's list paints
/// (change `tree-accordion-library-roots` design D6): the checked set no longer
/// narrows the list, so both members' albums stay, and the Hero picks the checked
/// member's first album rather than another collection's.
#[test]
fn a_checked_member_scopes_the_hero_not_the_list() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_albums(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album("alb-b", "Member B Album", "Artist B", 1990)],
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
            key: "lib-music-b".to_string(),
        },
    );

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        union_album_ids(&projection),
        ["alb-b", "alb-ill"],
        "every member's collection paints, checked or not"
    );
    assert_eq!(
        projection.hero.as_ref().map(|hero| match &hero.subject {
            GuiMusicHeroSubject::Album(album) => album.album_id.clone(),
            GuiMusicHeroSubject::Artist(_) => panic!("the fixture picks no artist page"),
        }),
        Some("alb-b".to_string()),
        "the Hero picks inside the checked member"
    );
}

/// An artist both members hold paints one row under each member, and each row
/// carries only its own member's album (change `tree-accordion-library-roots`
/// design D5, D6): the collection rows are what keep the two apart, so the
/// projection never folds one member's albums into the other's row.
#[test]
fn an_aggregate_paints_one_artist_list_per_member() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_albums(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album(
            "alb-paul",
            "Paul's Boutique",
            "Beastie Boys",
            1989,
        )],
    );

    let projection = gui_music_projection(&mut app, 0);

    let members: Vec<(&str, Vec<Vec<&str>>)> = projection
        .collection_artists
        .iter()
        .map(|collection| {
            let albums = collection
                .artists
                .iter()
                .map(|artist| {
                    artist
                        .albums
                        .iter()
                        .map(|album| album.album_id.as_str())
                        .collect()
                })
                .collect();
            (collection.key.as_str(), albums)
        })
        .collect();
    assert_eq!(
        members,
        [
            (LIB_ID, vec![vec!["alb-ill"]]),
            ("lib-music-b", vec![vec!["alb-paul"]]),
        ],
        "each member's own artist list holds only that member's album"
    );
    assert_eq!(
        projection.hero.as_ref().map(|hero| hero.album_count),
        Some(1),
        "the Hero counts the picked artist's albums inside its own member"
    );
}

/// One album of the second member's listing, as the mock transport answers the
/// member-scoped fetches (the member's root load and its album fetch address
/// the same parent id).
const ALBUMS_B: &str = r#"{"Items":[{"Id":"alb-b","Name":"Member B Album","Type":"MusicAlbum"}],"TotalRecordCount":1}"#;

/// A stub `App` whose aggregate Music destination holds an unopened second
/// member: its tab's nav stack holds no level, so checking it has a root to
/// open.
fn app_with_unopened_member(http: &MockHttp) -> App {
    let mut app = app_with_music_groups(http);
    let mut library = make_item("Music B", "CollectionFolder");
    library.id = "lib-music-b".into();
    library.collection_type = "music".into();
    app.push_library_for_test(LibraryTab::new(library));
    app
}

/// The one destination-load pass the tests drive (task 3.3): the frame path's
/// own call for the aggregate Music destination.
fn ensure_aggregate_music(app: &mut App) {
    crate::gui_core::test_support::ensure_gui_destination(
        app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );
}

/// Checking a member opens that member once (task 3.3): the install's open
/// pass opens the member's root through the core's own activation and applies
/// the album-only intent, and the next pass fans the member's album fetch out
/// under its own member key; a repaint while the fetch runs starts nothing,
/// and the landed fetch never reissues.
#[test]
fn checking_a_member_opens_its_root_and_starts_its_album_fetch_once() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-music-b&", 200, ALBUMS_B);
    let mut app = app_with_unopened_member(&http);
    // The other member's album list is already loaded, so the checked member's
    // fetch is the one this test drives: every collection loads (change
    // `tree-accordion-library-roots` design D6), one fetch per pass.
    app.seed_gui_music_albums_for_test(0, LIB_ID, &[("alb-ill", "Licensed to Ill")]);
    assert!(
        app.emby_library_level(1).is_none(),
        "the member starts unopened"
    );
    assert!(
        app.recursive_album_search_enabled(1),
        "the member starts with its configured shape"
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
            key: "lib-music-b".to_string(),
        },
    );

    assert!(
        app.emby_library_level(1).is_some(),
        "the checked member's root opened through the core's own activation"
    );
    assert!(
        !app.recursive_album_search_enabled(1),
        "the checked member took the album-only shape"
    );

    ensure_aggregate_music(&mut app);
    assert!(
        http.wait_for_requests(2, Duration::from_secs(2)),
        "the member's root load and its album fetch ran"
    );
    stub_gui_state(|gui| {
        assert!(
            matches!(
                gui.music_albums
                    .get(&MusicDestination::emby(1))
                    .and_then(|groups| groups.get("lib-music-b")),
                Some(GuiGroupAlbums::Loading)
            ),
            "the checked member's album fetch runs under its own member key"
        );
    });

    ensure_aggregate_music(&mut app);
    assert_eq!(
        http.request_count(),
        2,
        "a repaint while the fetch runs starts nothing"
    );

    land_one_group(&mut app);
    ensure_aggregate_music(&mut app);
    assert_eq!(
        http.request_count(),
        2,
        "the landed member's fetch never reissues"
    );
    assert_eq!(
        app.gui_group_album_ids_for_test(1, "lib-music-b"),
        Some(vec!["alb-b".to_string()]),
        "the member's album list landed in its own store slot"
    );
}

/// All fans the members' album fetches out under their own member keys, one at
/// a time under the load-step order (task 3.3): the first pass starts the
/// first member's fetch, the pass after its landing starts the second
/// member's, and two requests in total prove no member fetched twice.
#[test]
fn all_fans_the_members_album_fetches_out_under_their_own_member_keys() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-music&", 200, ALBUMS);
    http.respond_when("ParentId=lib-music-b&", 200, ALBUMS_B);
    let mut app = app_with_aggregate_music(&http);

    ensure_aggregate_music(&mut app);
    assert!(
        http.wait_for_requests(1, Duration::from_secs(2)),
        "the first member's album fetch started"
    );
    stub_gui_state(|gui| {
        assert!(
            matches!(
                gui.music_albums
                    .get(&MusicDestination::emby(0))
                    .and_then(|groups| groups.get(LIB_ID)),
                Some(GuiGroupAlbums::Loading)
            ),
            "the first member's fetch runs under its own member key"
        );
        assert!(
            !gui.music_albums.contains_key(&MusicDestination::emby(1)),
            "the second member's fetch waits for the first to land"
        );
    });

    land_one_group(&mut app);
    ensure_aggregate_music(&mut app);
    assert!(
        http.wait_for_requests(2, Duration::from_secs(2)),
        "the second member's album fetch started"
    );
    land_one_group(&mut app);
    ensure_aggregate_music(&mut app);

    assert_eq!(
        http.request_count(),
        2,
        "All's members fan out one fetch each"
    );
    assert_eq!(
        app.gui_group_album_ids_for_test(0, LIB_ID),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the first member's albums landed under its own key"
    );
    assert_eq!(
        app.gui_group_album_ids_for_test(1, "lib-music-b"),
        Some(vec!["alb-b".to_string()]),
        "the second member's albums landed under its own key"
    );
}

/// A stub `App` whose two Grouped Music libraries aggregate, with distinct
/// library ids and no client: the member open's fetches start nothing, so the
/// test reads the shape lifecycle alone.
fn app_with_aggregate_music_stubs() -> App {
    let mut app = make_app_stub();
    app.seed_music_levels_for_test(&["group", "album"]);
    for (name, id) in [("Music A", "lib-music-a"), ("Music B", "lib-music-b")] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.into();
        library.collection_type = "music".into();
        app.push_library_for_test(LibraryTab::new(library));
    }
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// A member the aggregation left keeps its configured shape again (change
/// `aggregate-libraries` design D2, D3): the frame pass applies the album-only
/// override to the members, and hiding one of them reverts the destination, so
/// the reconcile ends both members' overrides and no library keeps an override
/// outside a live aggregate.
#[test]
fn a_member_the_aggregation_left_keeps_its_configured_shape_again() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_music_stubs();

    with_stub_gui(&mut app, GuiCore::ensure_gui_active_destination);
    assert!(
        !app.recursive_album_search_enabled(0) && !app.recursive_album_search_enabled(1),
        "the aggregate's members took the album-only shape"
    );

    app.config_for_test(|config| config.hidden_libraries.push("music b".to_string()));
    with_stub_gui(&mut app, GuiCore::ensure_gui_active_destination);

    assert!(
        app.recursive_album_search_enabled(0) && app.recursive_album_search_enabled(1),
        "the members the aggregation left keep their configured shape"
    );
}

/// A core navigation that lands on the second member presents the aggregate
/// destination and checks only that member (change `aggregate-libraries`
/// design D6, task 4.2).
#[test]
fn navigation_to_the_second_member_checks_only_that_member() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_music_stubs();
    app.land_navigation_for_test(1);

    with_stub_gui(&mut app, GuiCore::ensure_gui_active_destination);

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| {
            state
                .library_groups
                .get(&MusicDestination::emby(0))
                .map(|stored| stored.set.clone())
        }),
        Some(GuiCollectionSet::Checked(vec!["lib-music-b".to_string()])),
        "the navigated member is the aggregate's stored selection"
    );
    let projection = gui_music_projection(&mut app, 0);
    let checked: Vec<&str> = projection
        .collections
        .entries
        .iter()
        .filter(|entry| entry.checked)
        .map(|entry| entry.key.as_str())
        .collect();
    assert_eq!(
        checked,
        ["lib-music-b"],
        "only the item's own member is checked"
    );
}

/// An aggregate opened normally keeps its default All selection (change
/// `aggregate-libraries` design D6, task 4.2): the lead's tab is not a
/// member-targeted navigation, so the pass collapses nothing.
#[test]
fn opening_the_aggregate_keeps_all_checked() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_music_stubs();

    with_stub_gui(&mut app, GuiCore::ensure_gui_active_destination);

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| {
            state
                .library_groups
                .get(&MusicDestination::emby(0))
                .map(|stored| stored.set.clone())
        }),
        None,
        "a normal open stores no narrowed selection"
    );
    assert!(
        gui_music_projection(&mut app, 0).collections.all,
        "the aggregate keeps All"
    );
}

/// A track row resolves in the member library that holds its album, so the
/// play and add paths pass that member's index (change
/// `aggregate-libraries` "Playback routes follow the item's own library").
#[test]
fn a_track_row_resolves_in_its_albums_member_library() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_albums(
        vec![stored_album("alb-a", "Member A Album", "Artist A", 1980)],
        vec![stored_album("alb-b", "Member B Album", "Artist B", 1990)],
    );
    let mut track = cached_track("trk-b", "Member B Track", 1, 200);
    track.album_id = "alb-b".into();
    app.seed_album_track_items_for_test("alb-b", vec![track]);

    let resolved = crate::gui_core::test_support::stub_gui_state(|gui| {
        crate::gui_core::gui_library::library_item(&app, gui, "trk-b")
    });

    assert_eq!(
        resolved.map(|(lib_idx, item)| (lib_idx, item.id)),
        Some((1, "trk-b".to_string())),
        "the track's album decides the member library, not the navigation tab"
    );
}

/// A press on an album of a non-lead member picks it in the aggregate
/// destination's Hero: the pick keys on the destination's lead, which the
/// projection reads, never on the member the album lives in.
#[test]
fn pressing_a_non_lead_members_album_heroes_it() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_albums(
        vec![stored_album("alb-a", "Member A Album", "Artist A", 1980)],
        vec![stored_album("alb-b", "Member B Album", "Artist B", 1990)],
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-b".into(),
        },
    );

    let picked = gui_music_projection(&mut app, 0)
        .hero
        .and_then(|hero| match hero.subject {
            GuiMusicHeroSubject::Album(album) => Some(album.album_id),
            GuiMusicHeroSubject::Artist(_) => None,
        });
    assert_eq!(picked, Some("alb-b".to_string()));
}

/// An album row plays and adds inside the member library that holds the album
/// (change `aggregate-libraries` "Playback routes follow the item's own
/// library"): the destination's lead decides nothing, so the second member's
/// album routes with the second member's library index — the index the
/// playback route and the `PlayOrigin` carry.
#[test]
fn a_non_lead_members_album_routes_in_its_own_member_library() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let app = app_with_aggregate_albums(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album("alb-b", "Member B Album", "Artist B", 1990)],
    );

    let routed = crate::gui_core::test_support::stub_gui_state(|gui| {
        crate::gui_core::gui_library::music_row_destination(
            &app,
            gui,
            MusicDestination::emby(0),
            &MusicRowTarget::Album("alb-b".into()),
        )
    });

    assert_eq!(
        routed,
        MusicDestination::emby(1),
        "the album's own member library routes its play, not the destination lead"
    );
}

/// A stub `App` over `http` whose aggregate Music destination holds member A's
/// loaded albums and member B's failed ones, each in its own member's store
/// slot (change `aggregate-libraries` design D3).
fn app_with_a_failed_member(http: &MockHttp) -> App {
    let app = app_with_aggregate_music(http);
    crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(
                LIB_ID.to_string(),
                GuiGroupAlbums::Loaded(vec![stored_album(
                    "alb-ill",
                    "Licensed to Ill",
                    "Beastie Boys",
                    1986,
                )]),
            );
        state
            .music_albums
            .entry(MusicDestination::emby(1))
            .or_default()
            .insert("lib-music-b".to_string(), GuiGroupAlbums::Failed);
    });
    app
}

/// Contract (change `tree-accordion-library-roots` design D6, D10, the
/// aggregate arm): each member keeps its album list under the member's own
/// destination, so the open-collection report resolves the collection it names
/// in the destination's sources and asks that store — the failed member asks for
/// its albums again, once, and not the aggregate's empty own slot.
#[test]
fn opening_a_failed_member_collection_asks_again_once() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ParentId=lib-music-b&", 200, ALBUMS_B);
    let mut app = app_with_a_failed_member(&http);
    let open = GuiListAct::OpenCollection(Some(GuiRowKey::new("collection:lib-music-b")));

    with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&open);
        core.resolve_library_list(&open);
    });

    assert!(
        http.wait_for_requests(1, Duration::from_secs(2)),
        "opening the failed member asked for its albums again"
    );
    assert_eq!(
        http.request_count(),
        1,
        "the second open of the same member asked again"
    );
    assert!(
        http.requests()
            .iter()
            .any(|request| request.contains("ParentId=lib-music-b")),
        "the retry asked the member's own store, not the aggregate's"
    );
    stub_gui_state(|gui| {
        assert!(
            matches!(
                gui.music_albums
                    .get(&MusicDestination::emby(1))
                    .and_then(|groups| groups.get("lib-music-b")),
                Some(GuiGroupAlbums::Loading)
            ),
            "the member's slot took the retry"
        );
        assert!(
            !gui.music_albums
                .get(&MusicDestination::emby(0))
                .is_some_and(|groups| groups.contains_key("lib-music-b")),
            "the retry wrote the aggregate's own store"
        );
    });
}
