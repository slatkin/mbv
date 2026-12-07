//! The section batch's contracts (`gui-change-driven-sections` design D1, D2):
//! a tick sends the sections it changed, each under its revision, and nothing
//! else.

use mbv_client_core::{
    App, ClientTickHost, LibraryFetchEvent, stub_app_with_completed_emby_startup_and_contents,
    stub_app_with_queue,
};
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_gui::bridge::library::GuiLibraryCommand;
use mbv_gui::bridge::sections::{GuiSection, GuiSectionBatch};
use mbv_gui::core_thread::CoreInput;
use mbv_gui::gui_core::test_support::GuiStateSeams;
use mbv_gui::sections::{Section, SentRevisions};
use mbv_music_model::{MusicAlbum, MusicLibraryRef};
use mbv_net::mock_http::MockHttp;
use mbv_queue::ServiceKind;
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};
use rstest::rstest;

use crate::{TestCore, queue_key, test_core, test_core_with, test_emby_client};

/// The Music library the fixtures seed (`seed_gui_music_library_for_test`).
const MUSIC_LIB: &str = "lib-music";

/// The attached core's first batch carries `attach: null` (design D4): the
/// window's pre-attach state clears.
#[test]
fn the_first_batch_clears_the_attach_state() {
    let mut test = test_core(2);
    assert!(test.core.step());
    assert_eq!(
        test.next_batch().attach,
        Some(GuiSection {
            revision: 1,
            value: None,
        })
    );
}

/// The attached core's attach and theme sections mint past the revisions the
/// campaign sent (design D4), so the window never skips the `null` for a
/// revision it already holds.
#[test]
fn the_attached_core_continues_the_campaign_revisions() {
    let mut test = test_core(2);
    test.core.resume_after_attach(SentRevisions {
        attach: 4,
        theme: 2,
    });
    assert!(test.core.step());
    let batch = test.next_batch();
    assert_eq!(batch.attach.map(|section| section.revision), Some(5));
    assert_eq!(batch.theme.map(|section| section.revision), Some(3));
}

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

/// Open the Search field with a query (row 12.1).
fn open_search(test: &mut TestCore) {
    test.tx
        .send(CoreInput::Library(
            GuiLibraryCommand::SearchQuery {
                query: "blue".into(),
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

/// The search worker's result the search drain stores on the next step.
fn land_search_result(test: &mut TestCore) {
    test.core
        .app_mut()
        .send_gui_search_result_for_test("blue", vec![continue_item("blue-1")]);
}

/// One drain hook's row (design D3 rule 2): a settled first batch, then an
/// event the hook drains. The next batch carries only the gated sections the
/// event changed. `prepare` sends the input that opens the destination first.
#[rstest]
#[case::library_data(library_app, open_home, land_home_refresh, &[Section::Library])]
#[case::search_results(empty_app, open_search, land_search_result, &[Section::Search])]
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

/// Seed one Music library whose checked group `grp-hiphop` has no albums, so a
/// fetched group-album result changes what the Library section builds.
fn seed_empty_group_albums(test: &mut TestCore) {
    let http = MockHttp::new();
    let app = test.core.app_mut();
    app.seed_gui_music_library_for_test(test_emby_client(&http));
    app.seed_gui_library_groups_for_test(0, "grp-hiphop");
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
                service: ServiceKind::Emby,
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
