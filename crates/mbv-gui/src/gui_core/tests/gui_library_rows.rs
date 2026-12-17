//! Tests of the Library's in-view row art path (gui-delineated-rows design D7,
//! invariant 27): a `RowsInView` set queues nothing while navigation is in
//! flight, the idle pass fetches only the rows the set names, and an
//! interrupted row key is queued again once its retry time passes, while its
//! row is still in the stored set. The Emby runtime holds no client, so a
//! reservation stays visible and no request leaves the process; the retry
//! passes through the cache's own test hook instead of a sleep.

use super::*;
use crate::bridge::frame::summary::GuiSummaryMode;
use mbv_queue::ServiceKind;

const LIB_ID: &str = "lib-movies";

/// One movie row declaring a `Thumb` tag: the row chain's first kind.
fn tagged_movie(id: &str, thumb: &str) -> EmbyItem {
    let mut item = make_item(id, "Movie");
    item.id = id.to_owned();
    item.image_tags.thumb = thumb.to_owned();
    item
}

/// The row cache key an Emby row with a `Thumb` tag answers to at `size`
/// (design D6, D10).
fn row_key_at(item: &EmbyItem, size: mbv_images::RowSize) -> String {
    mbv_images::row::emby_row_request(item, false, size).cache_key
}

/// The row cache key an Emby row with a `Thumb` tag answers to in the Compact
/// layout every list starts in (design D6).
fn row_key(item: &EmbyItem) -> String {
    row_key_at(item, mbv_images::RowSize::Compact)
}

/// A stub `App` on a plain Emby library whose root list holds `items`, with the
/// image cache enabled and no Emby client: a reserved fetch stays visible.
fn app_with_rows(items: Vec<EmbyItem>) -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.clear_emby_runtime_for_test();
    app.configure_image_protocol_for_test(Some("kitty".to_owned()), true);
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = LIB_ID.to_owned();
    library.collection_type = "musicvideos".to_owned();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.emby_roots.insert(
            0,
            crate::gui_core::gui_library::GuiEmbyRootItems::Loaded(items),
        );
    });
    app
}

/// A stub `App` on a grouped Music library, with the image cache enabled and
/// no Emby client: a reserved fetch stays visible. The GUI's capabilities are
/// the ones that present the artist-name search.
fn app_with_grouped_music() -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.set_client_capabilities_for_test(mbv_client_core::transport_client_capabilities());
    app.clear_emby_runtime_for_test();
    app.configure_image_protocol_for_test(Some("kitty".to_owned()), true);
    let mut library = make_item("Music", "CollectionFolder");
    library.id = "lib-music".to_owned();
    library.collection_type = "music".to_owned();
    app.seed_music_levels_for_test(&["group", "album"]);
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// A set sent during navigation queues nothing; the idle pass then fetches only
/// the rows the set names, and the out-of-view row stays unfetched.
#[test]
fn a_set_sent_during_navigation_fetches_only_its_rows_once_idle() {
    let shown = tagged_movie("m-1", "t1");
    let hidden = tagged_movie("m-2", "t2");
    let mut app = app_with_rows(vec![shown.clone(), hidden.clone()]);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Emby,
            ids: vec![shown.id.clone()],
        },
    );
    assert!(
        !app.card_image_loading_for_test(&row_key(&shown)),
        "a set sent during navigation queues nothing"
    );

    app.backdate_navigation_for_test(Duration::from_secs(1));
    gui_queue_in_view_row_fetches(&mut app);

    assert!(
        app.card_image_loading_for_test(&row_key(&shown)),
        "the in-view row's fetch is queued once navigation is idle"
    );
    assert!(
        !app.card_image_loading_for_test(&row_key(&hidden)),
        "a row outside the set is never fetched"
    );
}

/// An interrupted in-view row key is queued again when its retry time passes
/// (invariant 27), and only while the key is still in the stored set.
#[test]
fn an_interrupted_in_view_key_is_queued_again_only_while_it_stays_in_the_set() {
    let row = tagged_movie("m-1", "t1");
    let mut app = app_with_rows(vec![row.clone()]);
    let key = row_key(&row);
    app.backdate_navigation_for_test(Duration::from_secs(1));
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Emby,
            ids: vec![row.id.clone()],
        },
    );
    app.interrupt_card_image_fetch_for_test(&key);
    let checked = Instant::now();

    app.backdate_navigation_for_test(Duration::from_secs(1));
    gui_queue_in_view_row_fetches(&mut app);
    assert!(
        gui_art_retry_due(&app, checked, checked + Duration::from_secs(3600)),
        "the interrupted key holds a retry time"
    );
    assert!(
        !app.card_image_loading_for_test(&key),
        "a key still waiting out its retry is not fetched again"
    );

    app.pass_interrupted_fetch_retries_for_test();
    app.backdate_navigation_for_test(Duration::from_secs(1));
    gui_queue_in_view_row_fetches(&mut app);
    assert!(
        app.card_image_loading_for_test(&key),
        "the passed retry queues the in-view key again"
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Emby,
            ids: Vec::new(),
        },
    );
    app.interrupt_card_image_fetch_for_test(&key);
    app.pass_interrupted_fetch_retries_for_test();
    app.backdate_navigation_for_test(Duration::from_secs(1));
    gui_queue_in_view_row_fetches(&mut app);
    assert!(
        !app.card_image_loading_for_test(&key),
        "a key whose row left the set is not queued again"
    );
}

/// A row whose artwork policy declares no source makes no request, whatever
/// the set names: the Emby row with no declared image and no series.
#[test]
fn an_in_view_row_without_a_source_queues_nothing() {
    let mut row = make_item("Plain", "BoxSet");
    row.id = "m-plain".to_owned();
    let mut app = app_with_rows(vec![row.clone()]);
    app.backdate_navigation_for_test(Duration::from_secs(1));

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Emby,
            ids: vec![row.id.clone(), "absent".to_owned()],
        },
    );

    assert_eq!(
        app.card_image_fetch_count_for_test(),
        0,
        "a row with no declared image and an absent id reserve no fetch"
    );
}

/// The stored set is per list, and only the active destination's list queues:
/// a set of another list fetches nothing until its own destination is open.
#[test]
fn a_set_of_another_list_queues_nothing() {
    let row = tagged_movie("m-1", "t1");
    let mut app = app_with_rows(vec![row.clone()]);
    app.backdate_navigation_for_test(Duration::from_secs(1));

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Feeds,
            ids: vec![row.id.clone()],
        },
    );
    app.backdate_navigation_for_test(Duration::from_secs(1));
    gui_queue_in_view_row_fetches(&mut app);

    assert!(
        !app.card_image_loading_for_test(&row_key(&row)),
        "the Emby row is not in the Feeds list's set"
    );
}

/// Contract (change `library-summary-panel` design D5): the summary panel's
/// in-view set and the main list's are stored apart, so the panel's report
/// leaves the list's rows in place and the list's report leaves the panel's.
#[test]
fn a_summary_set_and_the_main_list_set_keep_their_own_rows() {
    let mut app = app_with_rows(vec![tagged_movie("m-1", "t1")]);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Emby,
            ids: vec!["m-1".to_owned()],
        },
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Summary,
            ids: vec!["shows-recent:m-2".to_owned()],
        },
    );

    let (main, summary) = crate::gui_core::test_support::stub_gui_state(|gui| {
        (
            gui.rows_in_view.get(&GuiRowArtScope::Emby).cloned(),
            gui.rows_in_view.get(&GuiRowArtScope::Summary).cloned(),
        )
    });
    assert_eq!(
        main,
        Some(vec!["m-1".to_owned()]),
        "the panel's report leaves the main list's set in place"
    );
    assert_eq!(
        summary,
        Some(vec!["shows-recent:m-2".to_owned()]),
        "the main list's report leaves the panel's set in place"
    );
}

/// Contract (change `library-summary-panel` design D5): the panel's mode picks
/// the layout its rows read and fetch, so the carousel's cards take the
/// Thumbnails grid's Tile size and the vertical list's rows stay Compact.
#[test]
fn the_summary_row_layout_follows_the_panel_mode() {
    assert_eq!(
        crate::gui_core::gui_library::summary_row_layout(GuiSummaryMode::Carousel),
        Some(GuiListLayout::Thumbnails),
        "the carousel's cards read and fetch the Thumbnails grid's size"
    );
    assert_eq!(
        crate::gui_core::gui_library::summary_row_layout(GuiSummaryMode::List),
        None,
        "the vertical list's rows stay Compact"
    );
}

/// A cached image of one pixel, enough for the row budget to count it.
fn cached_pixel() -> mbv_images::CachedImage {
    mbv_images::CachedImage {
        img: Some(image::DynamicImage::ImageRgba8(
            image::RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255])),
        )),
        source: None,
        cover_box: None,
        applied_logo_key: None,
    }
}

/// The 2026-11-20 TV Library thumbnail reload: a `RowsInView` set marks its
/// cached rows as read, so the row budget evicts a row the window scrolled past
/// before the row it still paints, even when the painted row was cached first.
#[test]
fn a_set_keeps_its_cached_rows_when_the_row_budget_overflows() {
    let painted = tagged_movie("m-1", "t1");
    let mut app = app_with_rows(vec![painted.clone()]);
    let key = row_key(&painted);
    app.complete_card_image_fetch_for_test(&key, cached_pixel());
    for index in 0..511 {
        app.complete_card_image_fetch_for_test(&format!("row:filler:{index}"), cached_pixel());
    }

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Emby,
            ids: vec![painted.id.clone()],
        },
    );
    app.complete_card_image_fetch_for_test("row:filler:overflow", cached_pixel());

    assert!(app.image_cached(&key), "the in-view row stays cached");
    assert!(
        !app.image_cached("row:filler:0"),
        "the oldest untouched row is evicted instead"
    );
}

/// dcc-5.1-5.6 review P1: an artist-name search's answer re-queues the row art
/// it unblocks. The answer records the Service id the folder-named artist row
/// resolves through, so the Client's stores re-queue the in-view rows and the
/// row's `Primary` fetch starts; before the fix the answer recorded the id and
/// the row waited for the next navigation.
#[test]
fn an_artist_search_answer_queues_the_row_art_it_unblocks() {
    let mut app = app_with_grouped_music();
    let name = "The Smiths";
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Music,
            ids: vec![format!("artist-name:{name}")],
        },
    );
    app.backdate_navigation_for_test(Duration::from_secs(1));
    let key = mbv_images::row::emby_row_primary_request("artist-9", mbv_images::RowSize::Compact)
        .cache_key;
    assert!(
        !app.card_image_loading_for_test(&key),
        "the row has no source until its name resolves"
    );

    crate::gui_core::test_support::stub_gui_state(|gui| {
        app.handle_lib_event(
            LibEvent::Music(MusicEvent::ArtistNameSearched {
                name: name.to_owned(),
                candidates: Some(vec![(name.to_owned(), "artist-9".to_owned())]),
            }),
            Some(gui),
        );
    });

    assert!(
        app.card_image_loading_for_test(&key),
        "the answer re-queues the in-view row art"
    );
}

/// Contract (design D10; the row image size class): the rows in view request
/// the size their destination's List layout paints, so a layout change asks for
/// the Thumbnails grid's Tile key where the Compact list asked for the small
/// thumb's.
#[test]
fn a_thumbnails_layout_change_requests_tile_size_images_for_the_rows_in_view() {
    let shown = tagged_movie("m-1", "t1");
    let mut app = app_with_rows(vec![shown.clone()]);
    let tile_key = row_key_at(&shown, mbv_images::RowSize::Tile);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Emby,
            ids: vec![shown.id.clone()],
        },
    );
    app.backdate_navigation_for_test(Duration::from_secs(1));
    gui_queue_in_view_row_fetches(&mut app);

    assert!(
        app.card_image_loading_for_test(&row_key(&shown)),
        "a list with no stored layout requests the Compact size"
    );
    assert!(
        !app.card_image_loading_for_test(&tile_key),
        "the Compact list asks for no Tile image"
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ListLayout {
            target: crate::gui_core::gui_library::GuiLayoutList::Library(0),
            layout: GuiListLayout::Thumbnails,
        },
    );

    assert!(
        app.card_image_loading_for_test(&tile_key),
        "the Thumbnails change re-requests the rows in view at the Tile size"
    );
}
