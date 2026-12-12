//! Tests of the Home destination's neutral frames: each projection item row
//! keeps the stable key a `GuiListAct` addresses. The projection reads the
//! seeded snapshot and store alone, so no Service, worker, or mock transport
//! runs.

use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_client_core::state::playback::DestinationLatestSource;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_queue::QueueItem;
use mbv_ui_model::tab_selection::TabSelection;

use super::*;
use crate::bridge::frame::hero::GuiHeroMetaFrame;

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

/// Pick the `Continue watching` row `id`: no row is picked on open, so the Hero
/// paints only after a pick.
fn pick_continue_row(id: &str) {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.home_selection
            .set(crate::gui_core::GuiHomeRowId::Continue(id.to_owned()));
    });
}

/// The Home projection and the neutral frames minted from it over `app`.
fn frames_of(app: &mut App) -> (GuiHomeProjection, GuiLibrarySection) {
    crate::gui_core::test_support::with_stub_gui(app, |core| {
        let projection = core.gui_home_projection();
        (projection, section(core))
    })
}

/// One Continue Watching episode of `series`, so the item's payload names the
/// larger unit the Hero's meta line leads with.
fn continue_episode(id: &str, name: &str, series: &str) -> EmbyItem {
    let mut item = make_item(name, "Episode");
    item.id = id.to_string();
    item.series_name = series.to_string();
    item
}

/// The text of each Hero meta entry, in paint order: the entry's segments
/// joined.
fn meta_text(meta: &[GuiHeroMetaFrame]) -> Vec<String> {
    meta.iter()
        .map(|entry| {
            entry
                .segments
                .iter()
                .map(|segment| segment.text.as_str())
                .collect()
        })
        .collect()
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

/// Contract (gui-library-first-layout design D8): Home names the Trailing
/// column, and each item row moves its trailing text into that one cell, typed
/// by its section — `Time` on a `Continue watching` row, `Date` on a
/// `Recently added` one — so no item row rides the trailing text. The heading
/// and spacer rows stay structural.
#[test]
fn the_item_rows_move_their_trailing_text_into_the_trailing_column() {
    let _guard = TestStateDirGuard::new();
    let now = mbv_ui_model::feed_age::current_time_secs();
    let mut app = home_app(vec![continue_item(
        "cw-first",
        "Movie One",
        0,
        3600 * mbv_emby_model::TICKS_PER_SECOND,
    )]);
    app.seed_home_recently_added_for_test(
        DestinationLatestSource::Audiobookshelf("pod-lib".to_string()),
        vec![recent_episode("recent-episode", now - 3600)],
    );

    let (_, frame) = frames_of(&mut app);

    assert_eq!(
        frame.list.header.columns,
        [GuiFactColumn::Trailing],
        "Home names the trailing column"
    );
    let items: Vec<&GuiListRowFrame> = frame
        .list
        .rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Leaf)
        .collect();
    let time_left = items[0].columns[0]
        .as_ref()
        .expect("the time left cell is filled");
    assert_eq!(time_left.text, "1h 0m left");
    assert_eq!(
        time_left.kind,
        GuiMetaKindFrame::Time,
        "a Continue watching cell keeps the time type"
    );
    assert!(
        items[0].cells.trailing.is_none(),
        "no item row rides the trailing text"
    );
    let date = mbv_ui_model::ui_util::row_date(Some(now - 3600)).expect("the instant formats");
    let added = items[1].columns[0]
        .as_ref()
        .expect("the date cell is filled");
    assert_eq!(added.text, date);
    assert_eq!(
        added.kind,
        GuiMetaKindFrame::Date,
        "a Recently added cell keeps the date type"
    );
    assert!(items[1].cells.trailing.is_none());
    assert!(
        frame
            .list
            .rows
            .iter()
            .filter(|row| row.role != GuiRowRole::Leaf)
            .all(|row| row.columns.is_empty() && row.cells.trailing.is_none()),
        "the heading and spacer rows stay structural"
    );
    assert!(
        items.iter().all(|row| row.description.is_none()),
        "a Home item with no overview fills no description line"
    );
}

/// Contract (spec `gui-client`, *The Hero title is the picked item's own
/// name*, scenario "A Home Hero's series name opens its library place"): an
/// episode's Hero titles the episode, and its meta line leads with the series
/// name as the entry that opens the item's library place — so the title
/// itself is no link.
#[test]
fn an_episodes_hero_titles_the_episode_and_places_its_series_first() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_app(vec![continue_episode(
        "cw-ep",
        "The Inner Light",
        "The Show",
    )]);
    pick_continue_row("cw-ep");

    let (_, frame) = frames_of(&mut app);

    let hero = frame.hero.expect("the selected row paints a Hero");
    assert_eq!(
        hero.title, "The Inner Light",
        "the item's own name is the Hero's title"
    );
    assert!(
        !hero.title_link,
        "the larger unit carries the place link, so the title opens nothing"
    );
    let place = hero
        .meta
        .first()
        .expect("the larger unit leads the meta line");
    assert_eq!(meta_text(&hero.meta[..1]), ["The Show"]);
    assert!(
        place.place,
        "the series name opens the item's library place"
    );
}

/// Contract (spec `gui-client`, *The Hero title is the picked item's own
/// name*, scenario "A Home movie's title opens its library place"): an item
/// with no larger unit links its own title to its library place and leads the
/// meta line with its own short facts.
#[test]
fn a_movies_hero_links_its_title_and_leads_with_its_own_facts() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_app(vec![continue_item(
        "cw-first",
        "Movie One",
        0,
        1200 * mbv_emby_model::TICKS_PER_SECOND,
    )]);
    pick_continue_row("cw-first");

    let (_, frame) = frames_of(&mut app);

    let hero = frame.hero.expect("the selected row paints a Hero");
    assert_eq!(hero.title, "Movie One", "the item's own name is the title");
    assert!(
        hero.title_link,
        "a movie's own title opens its library place"
    );
    assert_eq!(
        meta_text(&hero.meta),
        ["20:00"],
        "the item's own facts lead the meta line, with no place entry"
    );
}
