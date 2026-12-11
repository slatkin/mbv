//! Tests of the Podcasts destination's neutral frames (design D6): every
//! episode row is keyed by the encoded `(library_item_id, episode_id)`
//! identity rather than a row position, and a date sort carries the
//! projection's newest-first order with an undated episode last. The fixtures
//! seed a stub `App` alone, so no Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::hero::GuiHeroMetaFrame;
use crate::bridge::frame::list::{GuiListRowFrame, GuiRowRole};
use crate::gui_core::test_support::{gui_podcast_select, set_gui_list_sort, with_stub_gui};
use crate::gui_core::{GuiListSort, GuiPodcastEpisodeId, GuiSortTarget};
use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_ui_model::ui_util::fmt_publish_date_short;

/// The Podcasts section's neutral frames over the stub `App` a test holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, |core| section(core, 1, Some("Podcasts")))
}

/// The row id one episode's frame carries: its encoded identity.
fn episode_key(show: &str, episode: &str) -> String {
    GuiPodcastEpisodeId::new(show.to_owned(), episode.to_owned()).encode()
}

/// The one leaf row whose key is `key`.
fn row<'a>(list: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    list.rows
        .iter()
        .find(|row| row.role == GuiRowRole::Leaf && row.key.as_str() == key)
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

/// The keys of the episode rows, in frame order: every heading row skipped.
fn episode_row_keys(list: &GuiListFrame) -> Vec<&str> {
    list.rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Leaf)
        .map(|row| row.key.as_str())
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

/// A stub `App` whose podcast library 1 holds two shows and their cached
/// episodes, over an Audiobookshelf setup whose closed loopback port never
/// leaves the process because the stub enables no image protocol: the data a
/// landed show catalog and episode fan-out leave.
fn podcast_app() -> App {
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.config_for_test(|config| {
        config.audiobookshelf_setup =
            Some(mbv_config::AudiobookshelfSetup::new("http://127.0.0.1:1"));
    });
    app.seed_gui_podcast_shows_for_test(1, &[("show-a", "Show A"), ("show-b", "Show B")]);
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-a",
        Some("show-a-cover"),
        &[
            (
                "a-old",
                "A Old",
                Some("The A show's older episode."),
                Some(1_700_000_000),
                Some(600.0),
            ),
            ("a-undated", "A Undated", None, None, Some(600.0)),
        ],
    );
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-b",
        Some("show-b-cover"),
        &[(
            "b-new",
            "B New",
            Some("The B show's newest episode."),
            Some(1_800_000_000),
            Some(1200.0),
        )],
    );
    app
}

/// Contract (design D6): every episode row carries its encoded identity as its
/// key, so a row addresses the episode it shows rather than a position.
#[test]
fn each_episode_row_is_keyed_by_the_encoded_identity() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();
    set_gui_list_sort(&mut app, GuiSortTarget::Podcasts(1), GuiListSort::Title);

    let list = section_of(&mut app).list;

    let mut keys = episode_row_keys(&list);
    keys.sort_unstable();
    let mut expected = vec![
        episode_key("show-a", "a-old"),
        episode_key("show-a", "a-undated"),
        episode_key("show-b", "b-new"),
    ];
    expected.sort_unstable();
    assert_eq!(keys, expected);
}

/// Contract (design D6, D5): a date sort carries the projection's order — the
/// newest episode first, an undated episode last.
#[test]
fn the_date_sort_orders_the_episodes_newest_first_with_the_undated_last() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();

    let list = section_of(&mut app).list;

    assert_eq!(
        episode_row_keys(&list),
        [
            episode_key("show-b", "b-new"),
            episode_key("show-a", "a-old"),
            episode_key("show-a", "a-undated"),
        ]
    );
}

/// Contract (design D3, D6): the selected episode's Hero titles itself with the
/// episode's own name, and its meta line starts with the show's name, then the
/// episode's own short facts.
#[test]
fn the_episode_hero_titles_the_episode_and_opens_the_meta_line_with_the_show() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();
    gui_podcast_select(
        &mut app,
        1,
        &mbv_ui_msg::PodcastEpisodeTarget::new("show-b".into(), "b-new".into()),
    );

    let hero = section_of(&mut app)
        .hero
        .expect("the episode's Hero paints");

    assert_eq!(hero.title, "B New", "the episode's own name is the title");
    assert!(
        !hero.title_link,
        "a Podcasts Hero names no library place, so no title is a link"
    );
    assert_eq!(
        meta_text(&hero.meta),
        ["Show B".to_owned(), "20:00".to_owned()],
        "the show's name leads the meta line and the duration follows it"
    );
    assert_eq!(
        hero.body,
        GuiHeroBodyFrame::None,
        "Podcasts paints no Hero list band"
    );
}

/// Contract (gui-library-first-layout design D8): the Podcasts list names the
/// Date, Duration, and Description columns and fills each from its episode — the
/// Duration with the time left while the row resumes — a fact the episode does
/// not hold leaves its cell empty without shifting the others, the show's name
/// stays under the title, and no fact rides the trailing text.
#[test]
fn the_episode_rows_fill_the_date_duration_and_description_columns() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();
    app.seed_gui_podcast_progress_for_test(1, "show-a", "a-old", 300.0, false);

    let list = section_of(&mut app).list;

    assert_eq!(
        list.header.columns,
        [
            GuiFactColumn::Date,
            GuiFactColumn::Duration,
            GuiFactColumn::Description
        ],
        "the list names the date, duration, and description columns"
    );
    let resuming = row(&list, &episode_key("show-a", "a-old"));
    assert_eq!(
        column_texts(resuming),
        [
            Some(fmt_publish_date_short(1_700_000_000).as_str()),
            Some("5:00"),
            Some("The A show's older episode.")
        ],
        "the publish date, the time the resuming episode has left, and its \
         description fill the columns"
    );
    assert_eq!(
        resuming.cells.subtitle.as_deref(),
        Some("Show A"),
        "the show's name stays under the title"
    );
    assert!(
        resuming.cells.trailing.is_none(),
        "the date no longer rides the trailing text"
    );
    let sparse = row(&list, &episode_key("show-a", "a-undated"));
    assert_eq!(
        column_texts(sparse),
        [None, Some("10:00"), None],
        "an episode with no date and no description keeps those cells empty, \
         so the duration never shifts out of its column"
    );
}
