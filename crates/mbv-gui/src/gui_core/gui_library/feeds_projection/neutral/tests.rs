//! Tests of the Feeds destination's neutral frames (design D6 and D5): a name
//! sort emits a `Heading` row before each lettered run and a flat `Leaf` row
//! per entry keyed by the encoded `(subscription url, guid)` identity, a date
//! sort carries the projection's newest-first order, and the selected entry's
//! Hero body narrows to that entry's own subscription with each body row
//! keyed by its entry identity. The fixtures seed a stub `App` alone, so no
//! Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::list::GuiRowRole;
use crate::gui_core::test_support::{gui_feeds_select, set_gui_list_sort, with_stub_gui};
use crate::gui_core::{GuiFeedEntryId, GuiListSort, GuiSortTarget};
use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;

/// The two subscriptions the fixture configures: the feed identity is the
/// URL, as the fetch stamps it on every entry.
const FEED_A: &str = "https://example.test/a";
const FEED_B: &str = "https://example.test/b";

/// The Feeds section's neutral frames over the stub `App` a test holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, |core| section(core, Some("Feeds")))
}

/// The row id one entry's frame carries: its encoded `(url, guid)` identity.
fn entry_key(feed: &str, guid: &str) -> String {
    GuiFeedEntryId::new(feed.to_owned(), guid.to_owned()).encode()
}

/// The row keys a list frame carries, in paint order.
fn row_keys(list: &GuiListFrame) -> Vec<&str> {
    list.rows.iter().map(|row| row.key.as_str()).collect()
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
}

/// Contract (design D3, D6): the selected entry's Hero titles itself with the
/// entry's own name, and its meta line starts with the feed's name, then the
/// entry's own short facts.
#[test]
fn the_entry_hero_titles_the_entry_and_opens_the_meta_line_with_the_feed() {
    let _guard = TestStateDirGuard::new();
    let mut app = feeds_app();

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
