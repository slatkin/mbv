//! Tests of the GUI Library's Favourites data path (emby-favourites design D6,
//! D7, D8) and of the plain library's summary panel `Favourites` tab (change
//! `library-summary-panel` design D4): the landing rule a failed first load and
//! a failed in-place refresh follow, the collections-first Title-ordered rows,
//! the id resolution that reads the store only while the library's destination
//! paints its favourites, the panel tab's own order and live add and remove, the
//! eager fetch an open and a Refresh start, and the artist path a favourite
//! music artist row's play runs. The Emby boundary is the in-memory mock
//! transport, so no request leaves the process.

use super::*;
use mbv_queue::ServiceKind;

use crate::bridge::frame::summary::{GuiSummaryFrame, GuiSummaryTab};
use crate::gui_core::gui_library::{FavouritesFetch, GuiSectionRequest, favourites_fetch};
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::dispatch::library::stores::ClientLibraryEffect;
use mbv_net::mock_http::MockHttp;

const LIB_ID: &str = "lib-movies";

/// An Emby item of one type, with the sort name its Title order reads. A
/// Series, a `BoxSet`, a music artist, and a music album are folders, as the
/// Service returns them.
fn typed_item(id: &str, name: &str, item_type: &str) -> EmbyItem {
    let mut item = make_item(name, item_type);
    item.id = id.to_string();
    item.sort_name = name.to_string();
    item.is_folder = matches!(
        item_type,
        "Series" | "BoxSet" | "MusicArtist" | "MusicAlbum"
    );
    item
}

/// A stub `App` whose movie library is the active destination and whose
/// Favourites store holds `items`: the shape a landed favourites fetch leaves.
fn favourites_app(items: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "musicvideos".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites
            .insert(LIB_ID.to_string(), GuiSectionRequest::landed(items));
    });
    app
}

/// The summary panel the active destination paints (change
/// `library-summary-panel` design D4).
fn panel_of(app: &mut App) -> GuiSummaryFrame {
    crate::gui_core::test_support::with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the library paints its section")
        .summary
        .expect("the plain library paints its summary panel")
}

/// The tabs `summary` offers, in paint order: the category and the count its
/// label trails.
fn tabs_of(summary: &GuiSummaryFrame) -> Vec<(GuiSummaryTab, usize)> {
    summary
        .tabs
        .iter()
        .map(|tab| (tab.tab, tab.count))
        .collect()
}

/// The tab the panel paints.
fn active_tab(summary: &GuiSummaryFrame) -> Option<GuiSummaryTab> {
    summary
        .tabs
        .iter()
        .find(|tab| tab.active)
        .map(|tab| tab.tab)
}

/// The stub's destination identity: the panel's stores key by it.
fn identity() -> mbv_config::TabIdentity {
    mbv_config::TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: LIB_ID.to_string(),
    }
}

/// Seed the favourites store with `items`.
fn seed_store(items: Vec<EmbyItem>) {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites
            .insert(LIB_ID.to_string(), GuiSectionRequest::landed(items));
    });
}

/// Whether `library_id`'s favourites first load is in flight.
fn favourites_loading(library_id: &str) -> bool {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        matches!(
            gui.favourites.get(library_id),
            Some(GuiSectionRequest::Requesting)
        )
    })
}

/// Apply one favourite write's landing, as the core's effect drain does.
fn land_favourite_change(app: &mut App, item_id: &str, favourite: bool) {
    crate::gui_core::test_support::with_stub_gui(app, |core| {
        core.gui.apply_library_effect(
            &mut core.app,
            ClientLibraryEffect::FavouriteChanged {
                item_id: item_id.to_string(),
                favourite,
            },
        );
    });
}

/// The Favourites list the library paints.
fn favourites_of(app: &mut App) -> crate::gui_core::gui_library::GuiFavouritesProjection {
    crate::gui_core::test_support::with_stub_gui(app, |core| core.gui_favourites_projection(0))
}

/// Land one favourites fetch result through the one drain the GUI tick runs,
/// as the worker's send would.
fn land(result: Result<Vec<EmbyItem>, mbv_emby::EmbyError>) -> ClientEventLanding {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        install_client_event(
            gui,
            LibraryFetchEvent::Favourites {
                library_id: LIB_ID.to_string(),
                result,
            },
        )
    })
}

/// Contract (design D6, D9): the list puts the collections first — the items
/// that hold items, a TV Series and a `BoxSet` — then the media items, each
/// group in Title order.
#[test]
fn favourite_rows_put_collections_first_then_media_in_title_order() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(vec![
        typed_item("ep-a", "Alpha", "Episode"),
        typed_item("series-z", "Zulu", "Series"),
        typed_item("movie-b", "Beta", "Movie"),
        typed_item("box-a", "Aaa", "BoxSet"),
    ]);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites_picks
            .entry(LIB_ID.to_string())
            .or_default()
            .set("box-a".to_string());
    });

    let favourites = favourites_of(&mut app);
    let ids: Vec<&str> = favourites.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(
        ids,
        ["box-a", "series-z", "ep-a", "movie-b"],
        "the collections come first, each group in Title order"
    );
    assert_eq!(
        favourites.rows[0].kind,
        crate::gui_core::GuiEmbyRowKind::Collection
    );
    assert_eq!(
        favourites.rows[2].kind,
        crate::gui_core::GuiEmbyRowKind::Media
    );
    assert_eq!(
        favourites.selected.as_deref(),
        Some("box-a"),
        "the picked row is the Favourites Hero's"
    );
    assert!(
        favourites.hero.is_some(),
        "a BoxSet favourite paints a Hero, which the plain-library gate excludes"
    );
}

/// Contract (design D6): a first load that fails lands an empty list, so the
/// list paints its empty state and no frame starts the same fetch again.
#[test]
fn a_failed_first_favourites_load_lands_an_empty_list() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(Vec::new());
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites.remove(LIB_ID);
    });

    let landing = land(Err(mbv_emby::EmbyError::resolve("favourites failed")));

    assert_eq!(landing, ClientEventLanding::Installed);
    let favourites = favourites_of(&mut app);
    assert!(!favourites.loading, "the landed fetch is not loading");
    assert!(favourites.rows.is_empty(), "the list paints no row");
}

/// Contract (design D6): an in-place refresh that fails keeps the rows the
/// store already holds.
#[test]
fn a_failed_favourites_refresh_keeps_the_rows_already_held() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(vec![typed_item("movie-b", "Beta", "Movie")]);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites_refreshing.insert(LIB_ID.to_string());
    });

    let landing = land(Err(mbv_emby::EmbyError::resolve("favourites failed")));

    assert_eq!(landing, ClientEventLanding::RefreshFailed);
    let favourites = favourites_of(&mut app);
    assert_eq!(
        favourites
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        ["movie-b"],
        "the refresh's failure keeps the held row"
    );
}

/// Contract (design D6, D8; change `library-summary-panel` design D4): a
/// grouped Music tree resolves a favourite id only while its view is
/// Favourites, so a Music tree artist row whose id equals a favourite artist's
/// id still resolves no item in All — the tree paints no summary panel.
#[test]
fn a_favourite_id_resolves_only_while_the_view_is_favourites() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    let mut library = make_item("Music", "CollectionFolder");
    library.id = "lib-music".into();
    library.collection_type = "music".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.seed_music_levels_for_test(&["group", "album"]);
    let artist = typed_item("artist-1", "Metallica", "MusicArtist");
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites.insert(
            "lib-music".to_string(),
            GuiSectionRequest::landed(vec![artist.clone()]),
        );
    });

    let in_all = crate::gui_core::test_support::stub_gui_state(|gui| {
        crate::gui_core::gui_library::library_item(&app, gui, "artist-1")
    });
    assert!(in_all.is_none(), "the All view resolves no favourite row");

    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.library_views.insert(0, GuiLibraryView::Favourites);
    });
    let in_favourites = crate::gui_core::test_support::stub_gui_state(|gui| {
        crate::gui_core::gui_library::library_item(&app, gui, "artist-1")
    });
    assert_eq!(
        in_favourites.map(|(lib_idx, item)| (lib_idx, item.id)),
        Some((0, "artist-1".to_string())),
        "the Favourites view resolves the row's item"
    );
}

/// The artist's tracks as the mock transport returns them: two albums, the
/// earlier one's tracks out of order in the reply, so the assertion proves the
/// album, disc, and track order rather than the reply's.
const ARTIST_TRACKS: &str = r#"{"Items":[
{"Id":"tr-beta","Name":"Beta One","Type":"Audio","MediaType":"Audio","AlbumId":"alb-beta","Album":"Beta","ProductionYear":2000,"ParentIndexNumber":1,"IndexNumber":1},
{"Id":"tr-alpha-2","Name":"Alpha Two","Type":"Audio","MediaType":"Audio","AlbumId":"alb-alpha","Album":"Alpha","ProductionYear":1990,"ParentIndexNumber":1,"IndexNumber":2},
{"Id":"tr-alpha-1","Name":"Alpha One","Type":"Audio","MediaType":"Audio","AlbumId":"alb-alpha","Album":"Alpha","ProductionYear":1990,"ParentIndexNumber":1,"IndexNumber":1}
],"TotalRecordCount":3}"#;

/// A stub `App` attached to a local daemon Owner, whose one Emby library of
/// `collection_type` is the active destination and whose Emby runtime holds a
/// client over `http`: the Library panel has focus, so a row's menu builds and
/// its entries run.
fn emby_app_with_client(
    http: &MockHttp,
    library_id: &str,
    collection_type: &str,
) -> (App, std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) {
    let (mut app, cmd_rx) = make_local_daemon_app_stub_with_cmd_rx(Vec::new());
    let mut config = app.config_for_test(|config| config.clone());
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .cached_emby_client_for_test()
        .expect("the installed setup holds a client")
        .with_test_agent(http.agent());
    app.adopt_ready_emby_client_for_test(client);
    app.take_libraries_for_test();
    let mut library = make_item("Library", "CollectionFolder");
    library.id = library_id.into();
    library.collection_type = collection_type.into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.set_panel_focus(PanelFocus::Library);
    (app, cmd_rx)
}

/// The stub's favourites store and view, seeded beside the `App` a test holds.
fn seed_favourites(items: Vec<EmbyItem>, library_id: &str) {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites
            .insert(library_id.to_string(), GuiSectionRequest::landed(items));
        gui.library_views.insert(0, GuiLibraryView::Favourites);
    });
}

/// Whether `library_id`'s favourites refetch is in flight: the mark the open
/// step and the refresh control set while their worker runs.
fn favourites_refreshing(library_id: &str) -> bool {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites_refreshing.contains(library_id)
    })
}

/// A stub `App` attached to a local daemon Owner, whose Music library's view is
/// Favourites and whose favourites list holds one music artist row.
fn favourite_artist_app(http: &MockHttp) -> (App, std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) {
    let (app, cmd_rx) = emby_app_with_client(http, "lib-music", "music");
    seed_favourites(
        vec![typed_item("artist-1", "Metallica", "MusicArtist")],
        "lib-music",
    );
    (app, cmd_rx)
}

/// The last queue replacement the Owner received: its item ids. Drains the
/// channel, so call once per assertion point.
fn sent_replacement(cmd_rx: &std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) -> Option<Vec<String>> {
    let mut sent = None;
    for command in cmd_rx.try_iter() {
        if let mbv_ctrl::CtrlCmd::UnifiedQueueReplace { items, .. } = command {
            sent = Some(items.iter().map(|item| item.id().to_string()).collect());
        }
    }
    sent
}

/// Contract (design D8, spec "Favourite artist plays"): a favourite music
/// artist row's Play All fetches the artist's tracks through the `ArtistIds`
/// query and plays them in album, disc, and track order. No path sends
/// `ParentId=<artist id>`, so the folder walk never runs for the row.
#[test]
fn a_favourite_artist_rows_play_all_fetches_the_artists_tracks() {
    let _guard = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ArtistIds=artist-1", 200, ARTIST_TRACKS);
    let (mut app, cmd_rx) = favourite_artist_app(&http);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Play {
            item_id: "artist-1".to_string(),
        },
    );

    assert_eq!(
        sent_replacement(&cmd_rx),
        Some(vec![
            "tr-alpha-1".to_string(),
            "tr-alpha-2".to_string(),
            "tr-beta".to_string()
        ]),
        "the artist's tracks replace the queue in album, disc, and track order"
    );
    let requests = http.requests();
    assert!(
        requests
            .iter()
            .any(|request| request.contains("ArtistIds=artist-1")),
        "the play fetches the artist's tracks by id"
    );
    assert!(
        !requests
            .iter()
            .any(|request| request.contains("ParentId=artist-1")),
        "no path sends the artist's id as a folder parent"
    );
}

/// Contract (design D8): a favourite music artist row's Shuffle runs the
/// `ArtistIds` fetch and replaces the queue with a shuffle-sourced replacement.
#[test]
fn a_favourite_artist_rows_shuffle_fetches_the_artists_tracks() {
    let _guard = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("ArtistIds=artist-1", 200, ARTIST_TRACKS);
    let (mut app, cmd_rx) = favourite_artist_app(&http);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Shuffle {
            row: GuiLibraryMenuRow::Emby("artist-1".to_string()),
        },
    );

    let mut ids = sent_replacement(&cmd_rx).expect("the shuffle replaced the queue");
    ids.sort();
    assert_eq!(ids, ["tr-alpha-1", "tr-alpha-2", "tr-beta"]);
    assert!(
        !http
            .requests()
            .iter()
            .any(|request| request.contains("ParentId=artist-1")),
        "the shuffle entry does not send the artist's id as a folder parent"
    );
}

/// The empty favourites answer the mock transport returns.
const EMPTY_FAVOURITES: &str = r#"{"Items":[],"TotalRecordCount":0}"#;

/// The favourites answer the mock transport returns: one favourite movie.
const ONE_FAVOURITE: &str =
    r#"{"Items":[{"Id":"m-1","Name":"A Movie","Type":"Movie"}],"TotalRecordCount":1}"#;

/// Contract (design D7, spec "The Favourites view follows favourite changes"):
/// opening a library whose stored view is Favourites fetches that list again,
/// so a favourite added in another destination shows on the next opening.
#[test]
fn opening_a_library_on_its_favourites_view_refetches_the_list() {
    let _guard = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("Filters=IsFavorite", 200, EMPTY_FAVOURITES);
    let (mut app, _cmd_rx) = emby_app_with_client(&http, "lib-movies", "musicvideos");
    seed_favourites(vec![typed_item("movie-b", "Beta", "Movie")], "lib-movies");

    apply_gui_library_command(&mut app, GuiLibraryCommand::OpenDestination { position: 0 });
    assert!(
        !favourites_refreshing("lib-movies"),
        "opening Home starts no favourites fetch"
    );
    apply_gui_library_command(&mut app, GuiLibraryCommand::OpenDestination { position: 1 });

    assert!(
        favourites_refreshing("lib-movies"),
        "opening the library on its Favourites view starts the list's fetch"
    );
}

/// Contract (design D6): the fetch decision holds while a first load or an
/// in-place refresh is already in flight, so no duplicate worker can land
/// empty after a successful one landed rows.
#[rstest::rstest]
#[case::no_request(None, false, FavouritesFetch::FirstLoad)]
#[case::first_load_in_flight(Some(false), false, FavouritesFetch::Hold)]
#[case::landed(Some(true), false, FavouritesFetch::Refresh)]
#[case::refresh_in_flight(Some(true), true, FavouritesFetch::Hold)]
fn a_favourites_fetch_holds_while_one_is_in_flight(
    #[case] state: Option<bool>,
    #[case] refreshing: bool,
    #[case] expected: FavouritesFetch,
) {
    let request = state.map(|landed| {
        if landed {
            GuiSectionRequest::landed(vec![typed_item("movie-b", "Beta", "Movie")])
        } else {
            GuiSectionRequest::Requesting
        }
    });

    assert_eq!(favourites_fetch(request.as_ref(), refreshing), expected);
}

/// One dated item, added `secs_ago` seconds before the assertion: a smaller
/// value is the newer item.
fn dated(item: EmbyItem, secs_ago: u64) -> EmbyItem {
    let mut item = item;
    item.date_added = crate::gui_core::test_support::date_added_secs_ago(secs_ago);
    item
}

/// Contract (change `library-summary-panel` design D4): the panel's Favourites
/// tab keeps the list's own order — the collections first, then the media
/// items, each group in Title order.
#[test]
fn the_panel_favourites_tab_puts_collections_first_in_title_order() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(vec![
        typed_item("ep-a", "Alpha", "Episode"),
        typed_item("series-z", "Zulu", "Series"),
        typed_item("movie-b", "Beta", "Movie"),
        typed_item("box-a", "Aaa", "BoxSet"),
    ]);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.set_summary_tab(identity(), GuiSummaryTab::Favourites);
    });

    let panel = panel_of(&mut app);

    assert_eq!(
        panel
            .rows
            .iter()
            .map(|row| row.key.as_str())
            .collect::<Vec<&str>>(),
        [
            "emby-fav:box-a",
            "emby-fav:series-z",
            "emby-fav:ep-a",
            "emby-fav:movie-b"
        ],
        "the collections come first, each group in Title order"
    );
    assert_eq!(
        tabs_of(&panel),
        [(GuiSummaryTab::Recent, 0), (GuiSummaryTab::Favourites, 4)],
        "the tab trails the number of rows it paints"
    );
}

/// Contract (change `library-summary-panel` design D4, spec "Empty Favourites
/// tab is omitted"): a favourite write that lands adds the panel's Favourites
/// tab, so the panel follows the change without another open.
#[test]
fn a_favourite_change_adds_the_panel_tab() {
    let _guard = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("Filters=IsFavorite", 200, ONE_FAVOURITE);
    let (mut app, _cmd_rx) = emby_app_with_client(&http, LIB_ID, "musicvideos");
    app.seed_gui_emby_roots_for_test(0, vec![dated(typed_item("m-1", "A Movie", "Movie"), 0)]);
    seed_store(Vec::new());
    assert_eq!(tabs_of(&panel_of(&mut app)), [(GuiSummaryTab::Recent, 1)]);

    land_favourite_change(&mut app, "m-1", true);
    wait_for_client_event(&mut app);

    assert_eq!(
        tabs_of(&panel_of(&mut app)),
        [(GuiSummaryTab::Recent, 1), (GuiSummaryTab::Favourites, 1)],
        "the landed write's refetch paints the new favourite"
    );
}

/// Contract (change `library-summary-panel` design D4, spec "Removing the last
/// favourite returns to Recent"): an empty Favourites tab disappears and the
/// panel's active tab becomes Recent.
#[test]
fn removing_the_last_favourite_returns_the_panel_to_recent() {
    let _guard = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("Filters=IsFavorite", 200, EMPTY_FAVOURITES);
    let (mut app, _cmd_rx) = emby_app_with_client(&http, LIB_ID, "musicvideos");
    app.seed_gui_emby_roots_for_test(0, vec![dated(typed_item("m-1", "A Movie", "Movie"), 0)]);
    seed_store(vec![typed_item("m-1", "A Movie", "Movie")]);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.set_summary_tab(identity(), GuiSummaryTab::Favourites);
    });
    assert_eq!(
        active_tab(&panel_of(&mut app)),
        Some(GuiSummaryTab::Favourites)
    );

    land_favourite_change(&mut app, "m-1", false);
    wait_for_client_event(&mut app);

    let panel = panel_of(&mut app);
    assert_eq!(
        tabs_of(&panel),
        [(GuiSummaryTab::Recent, 1)],
        "the empty Favourites tab paints no tab"
    );
    assert_eq!(
        active_tab(&panel),
        Some(GuiSummaryTab::Recent),
        "the active tab falls back to Recent"
    );
}

/// Contract (change `library-summary-panel` design D4): opening a plain Emby
/// library starts its favourites fetch eagerly, so the panel offers the
/// Favourites tab without the user asking for it.
#[test]
fn opening_a_plain_library_fetches_its_favourites_eagerly() {
    let _guard = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("Filters=IsFavorite", 200, EMPTY_FAVOURITES);
    let (mut app, _cmd_rx) = emby_app_with_client(&http, LIB_ID, "musicvideos");
    app.seed_gui_emby_roots_for_test(0, vec![dated(typed_item("m-1", "A Movie", "Movie"), 0)]);

    apply_gui_library_command(&mut app, GuiLibraryCommand::OpenDestination { position: 1 });

    assert!(
        favourites_loading(LIB_ID),
        "the open starts the library's favourites first load"
    );
}
