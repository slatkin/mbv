//! Tests of the Home destination's neutral frames (design D5, D6, D13): each
//! projection row becomes the neutral row of its role with the projection's
//! stable key, the Continue-watching row's trailing text is the time left
//! typed `Time`, and the selected row's Hero carries the parent title rule.
//! The projection reads the seeded snapshot and store alone, so no Service,
//! worker, or mock transport runs.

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

/// The Home section's neutral frames over `app`.
fn section_of(app: &mut App) -> GuiLibrarySection {
    crate::gui_core::test_support::with_stub_gui(app, section)
}

#[test]
fn each_projection_row_becomes_the_neutral_row_of_its_role() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_app(vec![continue_item("cw-first", "Movie One", 0, 0)]);
    seed_recently_added(&mut app);

    let frame = section_of(&mut app);

    let rows = &frame.list.rows;
    assert_eq!(
        rows.len(),
        5,
        "two headings, the gap between them, and one item row per section"
    );
    assert_eq!(rows[0].role, GuiRowRole::Heading);
    assert_eq!(rows[0].key.as_str(), "home-heading:Continue watching");
    assert_eq!(rows[1].role, GuiRowRole::Leaf);
    assert_eq!(rows[1].key.as_str(), "home-continue:cw-first");
    assert_eq!(rows[2].role, GuiRowRole::Spacer);
    assert_eq!(
        rows[2].key.as_str(),
        "home-spacer:Recently added",
        "the gap is keyed by the heading it precedes"
    );
    assert_eq!(rows[3].role, GuiRowRole::Heading);
    assert_eq!(rows[3].key.as_str(), "home-heading:Recently added");
    assert_eq!(rows[4].role, GuiRowRole::Leaf);
}

#[test]
fn a_continue_row_carries_the_time_left_as_a_time_segment() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_app(vec![continue_item(
        "cw-first",
        "Movie One",
        2700 * mbv_emby_model::TICKS_PER_SECOND,
        3600 * mbv_emby_model::TICKS_PER_SECOND,
    )]);

    let frame = section_of(&mut app);

    assert_eq!(
        frame.list.rows[1].cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "15m left".to_owned(),
            kind: GuiMetaKindFrame::Time,
        }),
        "the runtime less the saved position, typed as a time"
    );
}

#[test]
fn the_hero_frame_titles_the_header_with_the_parent_and_names_the_item_in_the_detail() {
    let _guard = TestStateDirGuard::new();
    let mut episode = make_item("An episode", "Episode");
    episode.id = "cw-ep".to_string();
    episode.series_name = "The Show".to_string();
    let mut app = home_app(vec![episode]);

    let frame = section_of(&mut app);

    let hero = frame.hero.expect("the selected row's Hero paints");
    assert_eq!(
        hero.header.title, "The Show",
        "the parent titles the header"
    );
    assert_eq!(
        hero.detail.label, "An episode",
        "the item's own name labels the detail"
    );
    assert_eq!(
        hero.detail.name.as_deref(),
        Some("An episode"),
        "the item's own name paints in the detail's name line"
    );
    assert!(
        hero.detail.name_episode,
        "a parented detail names an episode"
    );
}
