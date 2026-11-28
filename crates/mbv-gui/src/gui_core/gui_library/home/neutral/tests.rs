//! Tests of the Home destination's neutral frames: each projection item row
//! keeps the stable key a `GuiListAct` addresses, and its trailing text is
//! typed by the section it belongs to. The projection reads the seeded
//! snapshot and store alone, so no Service, worker, or mock transport runs.

use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_client_core::state::playback::DestinationLatestSource;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_queue::QueueItem;
use mbv_ui_model::tab_selection::TabSelection;

use super::*;

/// One Continue Watching row's Emby item, `position_ticks` of resume.
fn continue_item(id: &str, name: &str, position_ticks: i64, runtime_ticks: i64) -> EmbyItem {
    let mut item = make_item(name, "Movie");
    item.id = id.to_string();
    item.playback_position_ticks = position_ticks;
    item.runtime_ticks = runtime_ticks;
    item
}

/// One `Recently added` row's Audiobookshelf podcast episode, one hour old.
fn recent_episode(episode_id: &str, pub_date_secs: u64) -> QueueItem {
    QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(
        mbv_queue::AudiobookshelfQueueItem {
            library_item_id: "pod-lib".into(),
            episode_id: episode_id.into(),
            title: "Episode".into(),
            show_title: Some("The Show".into()),
            author: None,
            description: None,
            duration_ticks: None,
            position_ticks: 0,
            played: false,
            pub_date_secs: Some(pub_date_secs),
            is_finished: false,
            cover_path: None,
        },
    ))
}

/// The stub `App` with `items` as the Continue Watching snapshot, Home the
/// active destination, and no store rows.
fn home_app(items: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    app.seed_home_content_for_test(items);
    app.seed_active_tab_for_test(TabSelection::Home);
    app
}

/// The store's one `Recently added` episode, inside the 14-day cutoff at
/// seeding time.
fn seed_recently_added(app: &mut App) {
    let now = mbv_ui_model::feed_age::current_time_secs();
    app.seed_home_recently_added_for_test(
        DestinationLatestSource::Audiobookshelf("pod-lib".to_string()),
        vec![recent_episode("recent-episode", now - 3600)],
    );
}

/// The Home projection and the neutral frames minted from it over `app`.
fn frames_of(app: &mut App) -> (GuiHomeProjection, GuiLibrarySection) {
    crate::gui_core::test_support::with_stub_gui(app, |core| {
        let projection = core.gui_home_projection();
        (projection, section(core))
    })
}

/// The stable key of every projection item row, in paint order.
fn projected_item_keys(projection: &GuiHomeProjection) -> Vec<String> {
    projection
        .rows
        .iter()
        .filter_map(|row| match row {
            GuiHomeRow::Item(item) => Some(item.id.row_key()),
            GuiHomeRow::Heading { .. } | GuiHomeRow::Spacer => None,
        })
        .collect()
}

/// The key of every pressable frame row, in paint order.
fn painted_item_keys(frame: &GuiLibrarySection) -> Vec<&str> {
    frame
        .list
        .rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Leaf)
        .map(|row| row.key.as_str())
        .collect()
}

/// The trailing segment's data type on every pressable frame row, in paint
/// order.
fn trailing_kinds(frame: &GuiLibrarySection) -> Vec<Option<GuiMetaKindFrame>> {
    frame
        .list
        .rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Leaf)
        .map(|row| row.cells.trailing.as_ref().map(|segment| segment.kind))
        .collect()
}

#[test]
fn every_item_row_keeps_the_projection_key_it_is_addressed_by() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_app(vec![continue_item("cw-first", "Movie One", 0, 0)]);
    seed_recently_added(&mut app);

    let (projection, frame) = frames_of(&mut app);

    assert_eq!(
        painted_item_keys(&frame),
        projected_item_keys(&projection),
        "the key a GuiListAct names is the key the frame mints"
    );
}

#[test]
fn the_trailing_segment_is_typed_by_the_rows_section() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_app(vec![continue_item(
        "cw-first",
        "Movie One",
        2700 * mbv_emby_model::TICKS_PER_SECOND,
        3600 * mbv_emby_model::TICKS_PER_SECOND,
    )]);
    seed_recently_added(&mut app);

    let (_, frame) = frames_of(&mut app);

    assert_eq!(
        trailing_kinds(&frame),
        vec![Some(GuiMetaKindFrame::Time), Some(GuiMetaKindFrame::Date)],
        "a Continue watching row carries time left, a Recently added row a date"
    );
}
