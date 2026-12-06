//! Tests of the GUI Library's Music collection store and its projection
//! (add-gui-library-panel design D5, rows 3.2 and 3.3): a selected group's
//! albums land in the store outside `nav_stack`, a loaded group is not fetched
//! again, one failing group keeps the other groups' albums, and the projection
//! unions the selected groups' artists with their facts. The group store's
//! refetches (gui-list-header-buttons design D8) keep a loaded group's albums
//! until their landing and report a failed refresh. The Emby boundary is the
//! in-memory mock transport, so no request leaves the process. The Hero's and
//! the warm window's tests live in the `projection` child module, and the
//! presented destinations' tests in the `destinations` child module.

use std::io::ErrorKind;

use super::*;
use crate::gui_core::gui_library::GuiGroupAlbums;
use crate::gui_core::gui_library::install_library_collection;
use mbv_emby_model::TICKS_PER_SECOND;
use mbv_music_model::MusicAlbum;
use mbv_net::mock_http::MockHttp;
use mbv_ui_model::browse::{BrowseResting, ServerRows};

mod aggregate_music;
mod aggregate_shows_loads;
mod aggregate_shows_union;
mod aggregate_union;
mod aggregate_union_loads;
mod artist_page;
mod audiobooks_podcasts_feeds_resolve;
mod branch_facts;
mod destinations;
mod home_emby_resolve;
mod launch;
mod music_resolve;
mod projection;
mod row_shuffle;
mod search_hero_resolve;
mod shows_resolve;
mod subsonic_go_to_library;
mod subsonic_music;

const LIB_ID: &str = "lib-music";
const HIPHOP: &str = "grp-hiphop";
const SOUL: &str = "grp-soul";

/// One album of a group's listing, as the mock transport returns it.
const ALBUMS: &str = r#"{"Items":[{"Id":"alb-ill","Name":"Licensed to Ill","Type":"MusicAlbum"},{"Id":"alb-paul","Name":"Paul's Boutique","Type":"MusicAlbum"}],"TotalRecordCount":2}"#;

/// One album of a second group's listing, with ids the first group's list does
/// not hold, so a union assertion can tell the two lists apart.
const SOUL_ALBUMS: &str = r#"{"Items":[{"Id":"alb-3ft","Name":"3 Feet High and Rising","Type":"MusicAlbum"}],"TotalRecordCount":1}"#;

/// A group row of a music group level.
fn group_item(id: &str, name: &str) -> mbv_emby_model::EmbyItem {
    let mut item = make_item(name, "MusicArtist");
    item.id = id.to_string();
    item.is_folder = true;
    item
}

/// A browse level over `items`, hanging off `parent_id`.
fn level(parent_id: &str, title: &str, items: Vec<mbv_emby_model::EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: parent_id.to_string(),
        title: title.to_string(),
        items,
        rows: ServerRows::new(0),
        resting: BrowseResting::new(0, 0),
        item_types: None,
        unplayed_only: false,
        sort_by: "SortName".to_string(),
        sort_order: "Ascending".to_string(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: None,
    }
}

/// A stub `App` whose Emby runtime holds a client over `http`, with a grouped
/// Music library active: the group level holds Hip-Hop and Soul, and the album
/// level holds Hip-Hop's.
fn app_with_music_groups(http: &MockHttp) -> App {
    let mut app = make_app_stub();
    let mut config = app.config_for_test(|config| config.clone());
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .cached_emby_client_for_test()
        .expect("the installed setup holds a client")
        .with_test_agent(http.agent());
    app.adopt_ready_emby_client_for_test(client);
    app.seed_music_levels_for_test(&["group", "album"]);
    let mut library = make_item("Music", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "music".into();
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(
        LIB_ID,
        "Music",
        vec![group_item(HIPHOP, "Hip-Hop"), group_item(SOUL, "Soul")],
    ));
    tab.nav_stack.push(level(HIPHOP, "Hip-Hop", Vec::new()));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::EmbyLibrary(0));
    app
}

/// Select `group_id` for the stub's Music library as its one checked group
/// (one group is always selected). The fetch it started lands through
/// `land_one_group`, as a Client tick drains it. The selection installs
/// directly, so these store tests read the one-group rule the collection
/// commands build on.
fn select_group(app: &mut App, group_id: &str) {
    crate::gui_core::test_support::stub_gui_state(|state| {
        install_library_collection(
            app,
            state,
            MusicDestination::emby(0),
            GuiCollectionSet::Checked(vec![group_id.to_string()]),
        );
    });
}

/// One album as the store holds it, with the display artist and year the
/// projection's facts come from.
fn stored_album(id: &str, name: &str, artist: &str, year: u32) -> MusicAlbum {
    MusicAlbum {
        id: id.to_string(),
        name: name.to_string(),
        artist: artist.to_string(),
        artist_refs: Vec::new(),
        year,
        child_count: None,
        cover_id: None,
    }
}

/// One cached track of an album, `seconds` long.
fn cached_track(id: &str, name: &str, number: i64, seconds: i64) -> mbv_emby_model::EmbyItem {
    let mut item = make_item(name, "Audio");
    item.id = id.to_string();
    item.media_type = "Audio".to_string();
    item.index_number = number;
    item.runtime_ticks = seconds * TICKS_PER_SECOND;
    item
}

/// A stub `App` with Hip-Hop and Soul selected and both groups' album lists
/// already in the store, so a projection test reads the projection alone.
fn app_with_stored_groups(hiphop: Vec<MusicAlbum>, soul: Vec<MusicAlbum>) -> App {
    let http = MockHttp::new();
    let app = app_with_music_groups(&http);
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.insert(
            MusicDestination::emby(0),
            GuiCollectionSelection {
                set: GuiCollectionSet::Checked(vec![HIPHOP.to_string()]),
            },
        );
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(HIPHOP.to_string(), GuiGroupAlbums::Loaded(hiphop));
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(SOUL.to_string(), GuiGroupAlbums::Loaded(soul));
    });
    app
}

/// Drain one started group's fetch completion, the GUI tick's Client-event
/// drain over the mocked transport's answer (design D5, task 8.3): the result
/// rides the channel `GuiCore` owns, and its mark installs in the GUI state
/// the tests keep beside the `App`.
fn land_one_group(app: &mut App) {
    crate::gui_core::test_support::wait_for_client_event(app);
}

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

/// Checking one group and then pressing All fetches the group the checked
/// selection did not hold and unions every group's albums (gui-collection-
/// dropdown "The selection is All or checked collections").
#[test]
fn checking_one_group_then_pressing_all_unions_every_group() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUMS);
    let mut app = app_with_music_groups(&http);
    select_group(&mut app, HIPHOP);
    land_one_group(&mut app);

    http.respond(200, SOUL_ALBUMS);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionAll {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
        },
    );
    land_one_group(&mut app);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, SOUL),
        Some(vec!["alb-3ft".to_string()]),
        "All fetched the group the checked selection did not hold"
    );
    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the checked group keeps its albums"
    );
}

/// One selected group is the whole list: the other group's albums stay out, and
/// the selected pill is the only one painted (add-gui-library-panel design D5,
/// D6).
#[test]
fn the_selected_group_alone_fills_the_list() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
            stored_album("alb-3ft", "3 Feet High and Rising", "De La Soul", 1989),
        ],
    );

    let projection = gui_music_projection(&mut app, 0);

    let rows: Vec<(&str, bool)> = checked_rows(&projection);
    assert_eq!(
        rows,
        [("Hip-Hop", true), ("Soul", false)],
        "the dropdown paints the core's selection"
    );
    let artists: Vec<&str> = projection
        .artists
        .iter()
        .map(|artist| artist.name.as_str())
        .collect();
    assert_eq!(
        artists,
        ["Beastie Boys"],
        "one row per artist of the selected group, in artist sort-name order"
    );
    let letters: Vec<char> = projection
        .artists
        .iter()
        .map(|artist| artist.sort_letter)
        .collect();
    assert_eq!(letters, ['B'], "each artist row carries its letter");
    let shared: Vec<&str> = projection.artists[0]
        .albums
        .iter()
        .map(|album| album.name.as_str())
        .collect();
    assert_eq!(
        shared,
        ["Licensed to Ill"],
        "the selected group's albums sit under the artist row, and no other group's"
    );
}

/// The collection toggle checks two groups in turn (gui-collection-dropdown
/// design D5): the Music destination toggles on the effective set and installs
/// each change through its one selection entry, so two presses on two groups
/// check both and the list unions their albums.
#[test]
fn a_collection_toggle_checks_two_groups() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album(
            "alb-3ft",
            "3 Feet High and Rising",
            "De La Soul",
            1989,
        )],
    );
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.remove(&MusicDestination::emby(0));
    });

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
            key: HIPHOP.to_string(),
        },
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
            key: SOUL.to_string(),
        },
    );

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| {
            state
                .library_groups
                .get(&MusicDestination::emby(0))
                .map(|stored| stored.set.clone())
        }),
        Some(GuiCollectionSet::Checked(vec![
            HIPHOP.to_string(),
            SOUL.to_string(),
        ])),
        "two presses check two groups"
    );
    let projection = gui_music_projection(&mut app, 0);
    let artists: Vec<&str> = projection
        .artists
        .iter()
        .map(|artist| artist.name.as_str())
        .collect();
    assert_eq!(
        artists,
        ["Beastie Boys", "De La Soul"],
        "the union lists both checked groups' artists"
    );
}

/// A stored set the library emptied falls back to All (gui-collection-dropdown
/// design D1): no group stays checked, so the list is every group's.
#[test]
fn a_stored_group_the_library_lost_falls_back_to_all() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(Vec::new(), Vec::new());
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.insert(
            MusicDestination::emby(0),
            GuiCollectionSelection {
                set: GuiCollectionSet::Checked(vec!["grp-gone".to_string()]),
            },
        );
    });

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        checked_names(&projection),
        Vec::<&str>::new(),
        "the emptied checked set reads as All, which checks no group"
    );
    assert_eq!(
        projection.collections.selected_names(),
        ["All"],
        "All names itself in the frame's collection names"
    );
}

/// With no stored choice, the destination starts on All (gui-collection-dropdown
/// "The selection is All or checked collections"): no group is checked and the
/// union is every group's.
#[test]
fn no_stored_choice_selects_all() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        Vec::new(),
    );
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.remove(&MusicDestination::emby(0));
    });

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        checked_names(&projection),
        Vec::<&str>::new(),
        "All is selected, which checks no group"
    );
    assert_eq!(
        projection.collections.selected_names(),
        ["All"],
        "All names itself in the frame's collection names"
    );
}

/// The Music dropdown's rows as `(name, checked)` pairs, in catalog order.
fn checked_rows(projection: &GuiMusicProjection) -> Vec<(&str, bool)> {
    let collections = &projection.collections;
    let entries = collections.entries.iter();
    entries
        .map(|entry| (entry.name.as_str(), entry.checked))
        .collect()
}

/// The names of the Music dropdown's checked groups.
fn checked_names(projection: &GuiMusicProjection) -> Vec<&str> {
    checked_rows(projection)
        .into_iter()
        .filter(|(_, checked)| *checked)
        .map(|(name, _)| name)
        .collect()
}

/// A group that failed to load keeps the other groups' albums and names itself
/// in the projection's failure line (add-gui-library-panel design D5).
#[test]
fn a_failed_selected_group_shows_a_failure_line() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.insert(
            MusicDestination::emby(0),
            GuiCollectionSelection {
                set: GuiCollectionSet::Checked(vec![SOUL.to_string()]),
            },
        );
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(SOUL.to_string(), GuiGroupAlbums::Failed);
    });

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        projection.failure.as_deref(),
        Some("Couldn't load albums: Soul"),
        "the failure line names the group whose album list failed"
    );
    let artists: Vec<&str> = projection
        .artists
        .iter()
        .map(|artist| artist.name.as_str())
        .collect();
    assert!(
        artists.is_empty(),
        "the failed selected group holds no albums"
    );
}

/// All with no Emby client at startup fetches once the client connects
/// (gui-collection-dropdown design D5): the no-client condition is not a fetch
/// failure, so the groups stay un-fetched, a later tick's ensure starts their
/// fetches, and the union shows every group's albums.
#[test]
fn all_fetches_once_the_client_appears() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    let client = app
        .withhold_emby_client_for_test()
        .expect("the stub holds a client");
    crate::gui_core::test_support::stub_gui_state(|state| {
        install_library_collection(
            &mut app,
            state,
            MusicDestination::emby(0),
            GuiCollectionSet::All,
        );
    });

    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "no client starts no fetch"
    );

    http.respond(200, ALBUMS);
    http.respond(200, SOUL_ALBUMS);
    app.restore_emby_client_for_test(client);
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );
    land_one_group(&mut app);
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );
    land_one_group(&mut app);

    let projection = gui_music_projection(&mut app, 0);
    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the client's arrival fetched Hip-Hop's albums"
    );
    assert_eq!(
        app.gui_group_album_ids_for_test(0, SOUL),
        Some(vec!["alb-3ft".to_string()]),
        "the client's arrival fetched Soul's albums"
    );
    assert!(
        projection.failure.is_none(),
        "the no-client condition names no failure"
    );
}

/// The saved identity of the stub's Grouped Music library, as the launch file
/// carries it.
fn saved_music_identity() -> mbv_config::TabIdentity {
    mbv_config::TabIdentity::ServiceLibrary {
        kind: mbv_queue::ServiceKind::Emby,
        library_id: LIB_ID.to_string(),
    }
}
