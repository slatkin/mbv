//! Tests of the Feeds destination's neutral frames (design D6 and D5): a name
//! sort emits a `Heading` row before each lettered run and a flat `Leaf` row
//! per entry keyed by the encoded `(subscription url, guid)` identity, a date
//! sort carries the projection's newest-first order, and the selected entry's
//! Hero body narrows to that entry's own subscription with each body row
//! keyed by its entry identity. The fixtures seed a stub `App` alone, so no
//! Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::hero::GuiHeroMetaFrame;
use crate::bridge::frame::list::GuiRowRole;
use crate::gui_core::test_support::{gui_feeds_select, set_gui_list_sort, with_stub_gui};
use crate::gui_core::{GuiFeedEntryId, GuiListSort, GuiSortTarget};
use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::TICKS_PER_SECOND;
use mbv_ui_model::ui_util::fmt_publish_date_short;

/// The two subscriptions the fixture configures: the feed identity is the
/// URL, as the fetch stamps it on every entry.
const FEED_A: &str = "https://example.test/a";
const FEED_B: &str = "https://example.test/b";

/// The Feeds section's neutral frames over the stub `App` a test holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, section)
}

/// The row id one entry's frame carries: its encoded `(url, guid)` identity.
fn entry_key(feed: &str, guid: &str) -> String {
    GuiFeedEntryId::new(feed.to_owned(), guid.to_owned()).encode()
}

/// The row keys a list frame carries, in paint order.
fn row_keys(list: &GuiListFrame) -> Vec<&str> {
    list.rows.iter().map(|row| row.key.as_str()).collect()
}

/// The one row whose key is `key`.
fn row<'a>(list: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    list.rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .expect("the list carries the row")
}

/// The text of each Fact cell of `row`, in column order: `None` for an empty
/// cell.
fn column_texts(row: &GuiListRowFrame) -> Vec<Option<&str>> {
    row.columns
        .iter()
        .map(|cell| cell.as_ref().map(|cell| cell.text.as_str()))
        .collect()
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

/// A stub `App` whose two subscriptions' fetches have landed: `Bravo` (300)
/// and `Alpha` (100) for the first, `Delta` (200) and an undated `Charlie` for
/// the second. The fetch boundary is the App's own result channel, so no
/// request leaves the process.
fn feeds_app() -> App {
    let mut app = make_app_stub();
    app.seed_gui_feeds_for_test(&[("Feed A", FEED_A), ("Feed B", FEED_B)]);
    app.send_gui_feed_fetch_result_for_test(0, &[("Bravo", Some(300)), ("Alpha", Some(100))]);
    app.send_gui_feed_fetch_result_for_test(1, &[("Delta", Some(200)), ("Charlie", None)]);
    assert!(
        app.drain_feed_tab_results_for_test(),
        "both results drained"
    );
    app
}

/// A stub `App` whose one subscription's fetch landed the entries a test
/// builds, so the test owns the durations and positions the Duration column
/// reads.
fn feeds_app_with(entries: &[mbv_queue::FeedEntry]) -> App {
    let mut app = make_app_stub();
    app.seed_gui_feeds_for_test(&[("Feed A", FEED_A)]);
    app.send_gui_feed_entries_for_test(0, entries);
    assert!(
        app.drain_feed_tab_results_for_test(),
        "the fetch's result drained"
    );
    app
}

/// One feed entry the fixture lands, titled by its guid: its publish instant in
/// unix seconds, its duration in seconds, and the position in seconds it keeps.
fn feed_entry(
    guid: &str,
    pub_date_secs: Option<u64>,
    duration_secs: Option<u64>,
    position_secs: u64,
) -> mbv_queue::FeedEntry {
    mbv_queue::FeedEntry {
        guid: guid.to_owned(),
        title: guid.to_owned(),
        enclosure_url: Some(format!("https://example.test/{guid}.mp3")),
        link: None,
        mime_type: Some("audio/mpeg".to_owned()),
        duration_ticks: duration_secs.map(|secs| secs * TICKS_PER_SECOND as u64),
        pub_date_secs,
        feed_kind: Some(mbv_queue::FeedKind::Audio),
        feed_id: None,
        position_ticks: i64::try_from(position_secs).unwrap_or(0) * TICKS_PER_SECOND,
        played: false,
        image_url: None,
    }
}

/// Contract (design D6): a name sort emits a letter `Heading` before each
/// lettered run and one flat `Leaf` row per entry at depth zero, keyed by the
/// encoded identity rather than a row position.
#[test]
fn each_entry_becomes_a_leaf_row_under_its_letter_heading() {
    let _guard = TestStateDirGuard::new();
    let mut app = feeds_app();
    set_gui_list_sort(&mut app, GuiSortTarget::Feeds, GuiListSort::Title);

    let list = section_of(&mut app).list;

    let rows: Vec<(String, GuiRowRole, usize)> = list
        .rows
        .iter()
        .map(|row| (row.key.as_str().to_owned(), row.role, row.depth))
        .collect();
    assert_eq!(
        rows,
        [
            ("feeds-letter:A".to_owned(), GuiRowRole::Heading, 0),
            (entry_key(FEED_A, "Alpha"), GuiRowRole::Leaf, 0),
            ("feeds-letter:B".to_owned(), GuiRowRole::Heading, 0),
            (entry_key(FEED_A, "Bravo"), GuiRowRole::Leaf, 0),
            ("feeds-letter:C".to_owned(), GuiRowRole::Heading, 0),
            (entry_key(FEED_B, "Charlie"), GuiRowRole::Leaf, 0),
            ("feeds-letter:D".to_owned(), GuiRowRole::Heading, 0),
            (entry_key(FEED_B, "Delta"), GuiRowRole::Leaf, 0),
        ],
        "the name sort emits its letter heading before each run of entries, \
         and every entry is one flat leaf keyed by its own identity"
    );
}

/// Contract (design D6): the frame carries the projection's date order — the
/// newest entry first with an undated entry last — and no letter heading,
/// because the date sorts carry no letter.
#[test]
fn the_date_sorted_frame_orders_the_rows_newest_first_with_the_undated_last() {
    let _guard = TestStateDirGuard::new();
    let mut app = feeds_app();

    let list = section_of(&mut app).list;

    assert_eq!(
        row_keys(&list),
        [
            entry_key(FEED_A, "Bravo"),
            entry_key(FEED_B, "Delta"),
            entry_key(FEED_A, "Alpha"),
            entry_key(FEED_B, "Charlie"),
        ],
        "the frame carries the newest-first order with the undated entry last"
    );
    assert!(
        list.rows.iter().all(|row| row.role == GuiRowRole::Leaf),
        "a date sort carries no letter, so the frame emits no heading row"
    );
}

/// Contract (gui-library-first-layout design D8): the Feeds list names the Date
/// and Duration columns and fills each from its entry — the Duration with the
/// entry's total whatever position it keeps — an entry that holds no fact leaves
/// its cell empty without shifting the other, the subscription's name stays
/// under the title, and no fact rides the trailing text.
#[test]
fn the_entry_rows_fill_the_date_and_duration_columns() {
    let _guard = TestStateDirGuard::new();
    let mut app = feeds_app_with(&[
        feed_entry("Dated", Some(300), Some(1200), 0),
        feed_entry("Started", Some(200), Some(600), 300),
        feed_entry("Bare", None, None, 0),
    ]);

    let list = section_of(&mut app).list;

    assert_eq!(
        list.header.columns,
        [GuiFactColumn::Date, GuiFactColumn::Duration],
        "the list names the date and duration columns"
    );
    let dated = row(&list, &entry_key(FEED_A, "Dated"));
    assert_eq!(
        column_texts(dated),
        [Some(fmt_publish_date_short(300).as_str()), Some("20:00")],
        "the publish date and the total duration fill the columns"
    );
    assert_eq!(
        dated.cells.subtitle.as_deref(),
        Some("Feed A"),
        "the subscription's name stays under the title"
    );
    assert!(
        dated.cells.trailing.is_none(),
        "the date no longer rides the trailing text"
    );
    assert_eq!(
        column_texts(row(&list, &entry_key(FEED_A, "Started"))),
        [Some(fmt_publish_date_short(200).as_str()), Some("10:00")],
        "a started entry still shows its total duration, never its time left"
    );
    assert_eq!(
        column_texts(row(&list, &entry_key(FEED_A, "Bare"))),
        [None, None],
        "an entry with no date and no duration keeps both cells empty"
    );
}

/// Contract (design D5, D6): the selected entry's Hero body is one Workspace
/// list per subscription, keyed by that subscription, and it holds only that
/// subscription's entries, each keyed by its own entry identity.
#[test]
fn the_hero_body_narrows_to_the_selected_entrys_subscription() {
    let _guard = TestStateDirGuard::new();
    let mut app = feeds_app();
    gui_feeds_select(&mut app, &entry_key(FEED_B, "Delta"));

    let hero = section_of(&mut app)
        .hero
        .expect("the selected entry's Hero paints");
    let GuiHeroBodyFrame::Workspace(body) = hero.body else {
        panic!("the Feeds Hero paints its entries as one Workspace list");
    };

    assert_eq!(
        body.id.to_string(),
        "feeds-hero:Feed B",
        "the body list is keyed by the entry's own subscription"
    );
    assert_eq!(
        row_keys(&body),
        [entry_key(FEED_B, "Delta"), entry_key(FEED_B, "Charlie")],
        "the body holds only the selected entry's subscription, in list order"
    );
    assert!(
        body.header.columns.is_empty() && body.rows.iter().all(|row| row.columns.is_empty()),
        "the body is no main list: its header names no Fact column and no row fills one"
    );
    assert_eq!(
        row(&body, &entry_key(FEED_B, "Delta"))
            .cells
            .trailing
            .as_ref()
            .map(|trailing| trailing.text.as_str()),
        Some(fmt_publish_date_short(200).as_str()),
        "a body row keeps its gutter date in the trailing cell"
    );
    assert_eq!(
        row(&body, &entry_key(FEED_B, "Charlie")).cells.trailing,
        None,
        "an undated body row keeps its trailing cell empty"
    );
}

/// Contract (design D3, D6): the selected entry's Hero titles itself with the
/// entry's own name, and its meta line starts with the feed's name, then the
/// entry's own short facts.
#[test]
fn the_entry_hero_titles_the_entry_and_opens_the_meta_line_with_the_feed() {
    let _guard = TestStateDirGuard::new();
    let mut app = feeds_app();
    gui_feeds_select(&mut app, &entry_key(FEED_A, "Bravo"));

    let hero = section_of(&mut app).hero.expect("the entry's Hero paints");

    assert_eq!(hero.title, "Bravo", "the entry's own name is the title");
    assert!(
        !hero.title_link,
        "a Feeds Hero names no library place, so no title is a link"
    );
    assert_eq!(
        meta_text(&hero.meta),
        ["Feed A".to_owned()],
        "the feed's name leads the meta line; this entry's fetch carries no duration"
    );
}
