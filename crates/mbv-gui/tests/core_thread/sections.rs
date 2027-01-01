//! The section batch's contracts (`gui-change-driven-sections` design D1, D2):
//! a tick sends the sections it changed, each under its revision, and nothing
//! else.

use mbv_client_core::OpdsReadingPosition;
use mbv_client_core::state::events::LibraryFindTarget;
use mbv_client_core::{
    App, LibraryFetchEvent, stub_app_with_completed_emby_startup_and_contents, stub_app_with_queue,
};
use mbv_config::TestStateDirGuard;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_gui::art::ArtRequest;
use mbv_gui::bridge::frame::hero::GuiHeroFactLabelFrame;
use mbv_gui::bridge::frame::list::{GuiListId, GuiRowKey};
use mbv_gui::bridge::intent::{GuiListAct, GuiListIntent};
use mbv_gui::bridge::layout::{LayoutReport, LayoutSize};
use mbv_gui::bridge::library::GuiLibraryCommand;
use mbv_gui::bridge::sections::GuiSectionBatch;
use mbv_gui::core_thread::CoreInput;
use mbv_gui::gui_core::test_support::GuiStateSeams;
use mbv_gui::gui_core::{GuiReaderCommand, GuiSnapcastCommand};
use mbv_gui::sections::Section;
use mbv_music_model::{MusicAlbum, MusicLibraryRef, MusicService};
use mbv_net::mock_http::MockHttp;
use mbv_opds::{BookFormat, OpdsAcquisitionLink, OpdsBook, OpdsClient};
use mbv_snapcast::{SnapState, SnapcastEvent};
use mbv_ui_model::context_menu::FindInLibraryRequest;
use mbv_ui_model::search_sidebar::{GlobalSearchHit, SearchScope, SearchService};
use mbv_ui_model::tab_selection::TabSelection;
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};
use rstest::rstest;

use crate::{
    TestCore, playing_core_with_commands, queue_key, test_core, test_core_with, test_emby_client,
};

/// The Music library the fixtures seed (`seed_gui_music_library_for_test`).
const MUSIC_LIB: &str = "lib-music";

/// One second of playback in Emby ticks (10 million per second), the unit the
/// playhead reports.
const SECOND: i64 = 10_000_000;

/// After a batch, `sync` re-sends every present section at the revision it
/// held (design D4) — except the playhead (design D5): its value is a
/// position-at-send sample the window stamps on receipt, so a replay would
/// rewind the position. Sync forgets the anchor, and the next collect
/// re-adopts a fresh one at a new revision, so the playhead rides the sync
/// batch with a revision strictly past the first batch's.
#[test]
fn sync_re_sends_every_present_section_at_its_revision() {
    let mut test = test_core(2);
    assert!(test.core.step());
    let first = test.next_batch();

    test.tx.send(CoreInput::Sync).unwrap();
    assert!(test.core.step());
    let second = test.next_batch();

    let mut held_at_its_revision = second.clone();
    held_at_its_revision.playhead = None;
    let mut expected = first.clone();
    expected.playhead = None;
    assert_eq!(held_at_its_revision, expected);
    let first_playhead = first.playhead.expect("the first batch carries the anchor");
    let second_playhead = second
        .playhead
        .expect("the sync batch re-adopts the anchor");
    assert!(second_playhead.revision > first_playhead.revision);
}

/// A queue cursor move sends `queue` with a new revision and no other section
/// (design D2): the cursor is the only fact the key changed, and the compare
/// finds no other section moved.
#[test]
fn a_queue_cursor_move_sends_only_the_queue_section() {
    let mut test = test_core(3);
    assert!(test.core.step());
    let first_revision = test
        .next_batch()
        .queue
        .map(|section| section.revision)
        .expect("the first batch carries the queue");

    test.tx
        .send(queue_key(KeyEvent::new(Key::Down, KeyModifiers::NONE)))
        .unwrap();
    assert!(test.core.step());
    let batch = test.next_batch();

    let queue = batch
        .queue
        .clone()
        .expect("the cursor move sends the queue");
    assert!(queue.revision > first_revision);
    assert_eq!(
        batch,
        GuiSectionBatch {
            queue: Some(queue),
            ..GuiSectionBatch::default()
        }
    );
}

/// The gated sections a batch carries (design D2), in ledger order.
fn carried_gated(batch: &GuiSectionBatch) -> Vec<Section> {
    [
        (Section::Theme, batch.theme.is_some()),
        (
            Section::Library,
            batch.library.is_some() || batch.row_menu.is_some(),
        ),
        (Section::Search, batch.search.is_some()),
        (Section::Settings, batch.settings.is_some()),
        (Section::Playlists, batch.playlists.is_some()),
        (Section::Snapcast, batch.snapcast.is_some()),
        (Section::Reader, batch.reader.is_some()),
    ]
    .into_iter()
    .filter_map(|(section, carried)| carried.then_some(section))
    .collect()
}

/// A Continue Watching item whose id is its name.
fn continue_item(id: &str) -> EmbyItem {
    let mut item = make_item(id, "Movie");
    item.id = id.to_string();
    item
}

/// An App whose Home bootstrap completes on the first step, with two
/// Continue Watching items for the Home rows.
fn library_app() -> App {
    stub_app_with_completed_emby_startup_and_contents(
        Vec::new(),
        vec![continue_item("cw-first"), continue_item("cw-second")],
    )
}

fn empty_app() -> App {
    stub_app_with_queue(0)
}

/// Open Home, the first destination (position 0).
fn open_home(test: &mut TestCore) {
    test.tx
        .send(CoreInput::Library(
            GuiLibraryCommand::OpenDestination { position: 0 }.into(),
        ))
        .unwrap();
}

/// Open the Search field with a query over every Service (design D2).
fn open_search(test: &mut TestCore) {
    test.tx
        .send(CoreInput::Library(
            GuiLibraryCommand::SearchQuery {
                query: "blue".into(),
                scope: SearchScope::All,
            }
            .into(),
        ))
        .unwrap();
}

/// A Home refresh the Library drain applies on the next step.
fn land_home_refresh(test: &mut TestCore) {
    test.core
        .app_mut()
        .queue_home_content_refreshed_for_test(vec![continue_item("cw-third")]);
}

/// One landed Global Search hit, keyed by its own Service-qualified key.
fn search_hit(id: &str) -> GlobalSearchHit {
    GlobalSearchHit {
        key: format!("emby:{id}"),
        title: id.to_owned(),
        subtitle: "Movie".to_owned(),
        target: FindInLibraryRequest::Emby {
            item_id: id.to_owned(),
            item_type: "Movie".to_owned(),
        },
        menu_item: None,
    }
}

/// The search worker's answer the search drain stores on the next step. The
/// first query of a fresh store carries the fence `1`.
fn land_search_result(test: &mut TestCore) {
    test.core.app_mut().send_gui_search_result_for_test(
        1,
        SearchService::Emby,
        vec![search_hit("blue-1")],
    );
}

/// Open the Snapcast Settings screen, and start the Snapcast worker phase so a
/// landed `SnapcastEvent` carries the current worker's token (design D9).
fn open_snapcast_settings(test: &mut TestCore) {
    test.core.app_mut().record_snapcast_worker_start_for_test();
    test.tx
        .send(CoreInput::Snapcast(GuiSnapcastCommand::OpenSetup))
        .unwrap();
}

/// The Snapserver's Ready snapshot the Snapcast worker lands: no group or stream.
fn land_snapserver_ready(test: &mut TestCore) {
    let server = serde_json::from_value(serde_json::json!({ "groups": [], "streams": [] }))
        .expect("an empty server snapshot parses");
    test.core
        .app()
        .land_snapcast_event_for_test(SnapcastEvent::Ready(SnapState { server }));
}

/// The OPDS catalog's base URL. It must remain an IP literal so the default
/// resolver never attempts DNS; the mock transport ignores it.
const OPDS_URL: &str = "http://127.0.0.1:1";

/// The id of the one book the Books fixtures hold.
const BOOK_ID: &str = "urn:dune";

/// The EPUB acquisition URL of that book.
const EPUB_HREF: &str = "http://127.0.0.1:1/books/dune.epub";

/// An App whose Books destination is presented over one catalog book, with the
/// OPDS Service Ready over `http`. A Read downloads through `http` and opens the
/// book at the core's next drain, with no request leaving the process.
fn books_app_over(http: &MockHttp) -> App {
    let mut app = empty_app();
    let client = OpdsClient::new(OPDS_URL, "ada", "secret").with_test_agent(http.agent());
    app.install_opds_catalog_for_test(client);
    app.seed_active_tab_for_test(TabSelection::OpdsBooks);
    app.seed_opds_catalog_for_test(vec![OpdsBook {
        id: BOOK_ID.to_owned(),
        title: "Dune".to_owned(),
        authors: vec!["Frank Herbert".to_owned()],
        summary: None,
        published: None,
        categories: Vec::new(),
        cover_href: None,
        acquisitions: vec![OpdsAcquisitionLink {
            href: EPUB_HREF.to_owned(),
            mime_type: "application/epub+zip".to_owned(),
            length_bytes: None,
        }],
    }]);
    app.answer_opds_requests_inline_for_test();
    app
}

/// One drain hook's row (design D3 rule 2): a settled first batch, then an
/// event the hook drains. The next batch carries only the gated sections the
/// event changed. `prepare` sends the input that opens the destination first.
#[rstest]
#[case::library_data(library_app, open_home, land_home_refresh, &[Section::Library])]
#[case::search_results(empty_app, open_search, land_search_result, &[Section::Search])]
// Drain case (`event-driven-core-mailbox`, design D6): the Snapcast origin marks
// the Snapcast and Settings sections, so an open Settings screen follows a
// Ready Snapserver.
#[case::snapcast_ready(
    empty_app,
    open_snapcast_settings,
    land_snapserver_ready,
    &[Section::Settings, Section::Snapcast]
)]
fn a_drain_hook_sends_the_gated_sections_it_changed(
    #[case] app: fn() -> App,
    #[case] prepare: fn(&mut TestCore),
    #[case] land: fn(&mut TestCore),
    #[case] expected: &[Section],
) {
    let mut test = test_core_with(app());
    prepare(&mut test);
    assert!(test.core.step());
    test.next_batch();

    land(&mut test);
    assert!(test.core.step());
    assert_eq!(carried_gated(&test.next_batch()), expected.to_vec());
}

/// Seed one Music library whose collection `grp-hiphop` has no albums, so a
/// fetched group-album result changes what the Library section builds.
fn seed_empty_group_albums(test: &mut TestCore) {
    let http = MockHttp::new();
    let app = test.core.app_mut();
    app.seed_gui_music_library_for_test(test_emby_client(&http));
    app.seed_gui_music_albums_for_test(0, "grp-hiphop", &[]);
}

/// Land one `GroupAlbums` result on the App's Client-only fetch channel, as a
/// fetch worker would (design D5): a scripted send with no worker and no wait.
fn land_group_albums(test: &mut TestCore) {
    test.core
        .app_mut()
        .send_library_fetch_event_for_test(LibraryFetchEvent::GroupAlbums {
            lib_idx: 0,
            library: MusicLibraryRef {
                service: MusicService::Emby,
                library_id: MUSIC_LIB.to_string(),
            },
            group_id: "grp-hiphop".to_owned(),
            result: Ok(vec![MusicAlbum {
                id: "alb-new".to_string(),
                name: "MusicAlbum".to_string(),
                artist: String::new(),
                artist_refs: Vec::new(),
                year: 0,
                child_count: None,
                cover_id: None,
            }]),
        });
}

/// A landed Client-only fetch result marks the Library section (design D3
/// rule 2, the `drain_client_events` row): the GUI Library's own stores are
/// the Library section's source, so that drain's row names the Library, as
/// the library drain's row does. The event lands on the App's channel and the
/// core's own step drains it, so this covers the tick host's wiring: the
/// stores the drain installed reach the step's batch. Regression for the
/// review finding that `drain_client_events` installed its results and marked
/// nothing.
#[test]
fn a_landed_client_result_sends_the_library_section() {
    let mut test = test_core_with(empty_app());
    seed_empty_group_albums(&mut test);
    assert!(test.core.step());
    test.next_batch();

    land_group_albums(&mut test);
    assert!(test.core.step());

    assert_eq!(carried_gated(&test.next_batch()), [Section::Library]);
    assert_eq!(
        test.core
            .app_mut()
            .gui_group_album_ids_for_test(0, "grp-hiphop"),
        Some(vec!["alb-new".to_owned()])
    );
}

/// An Owner status whose playing position drifted (`event-driven-core-mailbox`
/// D9): the landed status, with no input, arms the step's collect, and the
/// playhead anchor re-adopts the drifted position. No gated section moves.
#[test]
fn an_owner_status_with_a_drifted_position_sends_the_playhead_with_no_input() {
    let (mut test, _cmd_rx) = playing_core_with_commands(3);
    assert!(test.core.step());
    test.next_batch();

    test.core
        .app()
        .set_playing_position_for_test(5 * SECOND, false);
    test.core.app().land_owner_status_for_test();
    assert!(test.core.step());

    let batch = test.next_batch();
    assert!(batch.playhead.is_some());
    assert_eq!(carried_gated(&batch), Vec::<Section>::new());
}

/// `CoreInput::Art` and `CoreInput::Layout` skip `SectionLedger::collect()`
/// (`event-driven-core-mailbox` D9). A playhead drift is pending, and only a
/// collect sends it: neither input sends a batch, and the `Sync` that follows
/// runs a collect and sends the playhead.
#[test]
fn art_and_layout_inputs_skip_the_section_collect() {
    let (mut test, _cmd_rx) = playing_core_with_commands(3);
    assert!(test.core.step());
    test.next_batch();

    test.core
        .app()
        .set_playing_position_for_test(5 * SECOND, false);
    let art = ArtRequest {
        path: String::new(),
        reply: Box::new(|_| {}),
    };
    test.tx.send(CoreInput::Art(art)).unwrap();
    assert!(test.core.step());
    test.batches.try_recv().unwrap_err();

    let layout = LayoutReport {
        lists: Vec::new(),
        container_size: LayoutSize::default(),
    };
    test.tx.send(CoreInput::Layout(layout)).unwrap();
    assert!(test.core.step());
    test.batches.try_recv().unwrap_err();

    test.tx.send(CoreInput::Sync).unwrap();
    assert!(test.core.step());
    assert!(test.next_batch().playhead.is_some());
}

/// Regression for `event-driven-core-mailbox` (D7, fact 5): a library find
/// closes an open Snapcast screen in the batch that carries the find. The find
/// runs in the Library build, and `Snapcast` adopts after `Library`, so the
/// Snapcast section the batch sends already shows the closed screen.
#[test]
fn a_library_find_closes_an_open_snapcast_screen_in_the_same_batch() {
    let mut test = test_core_with(empty_app());
    seed_empty_group_albums(&mut test);
    test.tx
        .send(CoreInput::Snapcast(GuiSnapcastCommand::Toggle))
        .unwrap();
    assert!(test.core.step());
    let opened = test
        .next_batch()
        .snapcast
        .expect("the first batch carries the Snapcast section");
    assert!(opened.value.screen_open);

    test.core
        .app_mut()
        .seed_pending_library_find_for_test(LibraryFindTarget::Music {
            service: MusicService::Emby,
            lib_idx: 0,
            group_id: None,
            artist_id: None,
            artist_name: None,
            album_id: None,
            track_id: None,
        });
    test.core.mark_library_landing_for_test();
    assert!(test.core.step());

    let closed = test
        .next_batch()
        .snapcast
        .expect("the find's batch carries the Snapcast section");
    assert!(!closed.value.screen_open);
}

/// Drain case (`event-driven-core-mailbox`, design D6): a Read that lands at the
/// core's drain opens the book, so the step that drains it sends the Reader
/// section.
#[test]
fn an_opened_book_sends_the_reader_section() {
    let _dir = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("GET /books/dune.epub ", 200, "epub-bytes");
    let mut test = test_core_with(books_app_over(&http));
    assert!(test.core.step());
    test.next_batch();

    test.core
        .app_mut()
        .open_opds_reader_book(BOOK_ID, BookFormat::Epub);
    assert!(test.core.step());

    assert_eq!(carried_gated(&test.next_batch()), [Section::Reader]);
}

/// Regression for `event-driven-core-mailbox` (design D7, row 4.3): a reader
/// progress report marks the Library section, so the picked book's Books Hero
/// shows the progress the reader records. The reader's position did not move,
/// so the Reader section is unchanged.
#[test]
fn a_reader_progress_report_sends_the_library_section() {
    let _dir = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("GET /books/dune.epub ", 200, "epub-bytes");
    let mut test = test_core_with(books_app_over(&http));
    assert!(test.core.step());
    test.next_batch();
    test.core
        .app_mut()
        .open_opds_reader_book(BOOK_ID, BookFormat::Epub);
    assert!(test.core.step());
    test.next_batch();
    // The Books Hero paints the picked book, and its progress is the one the
    // reader records, so the pick comes first.
    test.tx
        .send(CoreInput::List(GuiListIntent::new(
            GuiListId::new("library:opds:tree"),
            GuiListAct::Press(GuiRowKey::new("opds-book:urn:dune")),
        )))
        .unwrap();
    assert!(test.core.step());
    test.next_batch();

    test.tx
        .send(CoreInput::Reader(GuiReaderCommand::ReportProgress {
            position: OpdsReadingPosition::chapter(0),
            percentage: 0.5,
        }))
        .unwrap();
    assert!(test.core.step());

    let batch = test.next_batch();

    assert_eq!(carried_gated(&batch), [Section::Library]);
    let hero = batch
        .library
        .and_then(|section| section.value)
        .and_then(|library| library.hero)
        .expect("the Library section paints the Books Hero");
    let progress: Vec<&str> = hero
        .rows
        .iter()
        .filter(|row| matches!(row.label, GuiHeroFactLabelFrame::Progress))
        .flat_map(|row| row.value.iter().map(|segment| segment.text.as_str()))
        .collect();
    assert_eq!(progress, ["50%"]);
}
