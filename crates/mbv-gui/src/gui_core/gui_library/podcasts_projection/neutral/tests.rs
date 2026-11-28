//! Tests of the Podcasts destination's neutral frames (design D6 and D5): a
//! name sort emits a `Heading` row before each lettered run and a flat `Leaf`
//! row per episode keyed by the encoded `(library_item_id, episode_id)`
//! identity, a date sort carries the projection's newest-first order, and the
//! selected episode's Hero takes the show as its header title with the
//! episode policy's Square art and the duration pill over the Published row.
//! The fixtures seed a stub `App` alone, so no Service, worker, or mock
//! transport runs.

use super::*;
use crate::bridge::frame::hero::{GuiHeroFactLabelFrame, GuiHeroFactRowFrame, GuiHeroPillFrame};
use crate::bridge::frame::list::{GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowRole};
use crate::gui_core::test_support::{set_gui_list_sort, with_stub_gui};
use crate::gui_core::{GuiListSort, GuiPodcastEpisodeId, GuiSortTarget};
use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;

/// The Podcasts section's neutral frames over the stub `App` a test holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, |core| section(core, 1, Some("Podcasts")))
}

/// The row id one episode's frame carries: its encoded identity.
fn episode_key(show: &str, episode: &str) -> String {
    GuiPodcastEpisodeId::new(show.to_owned(), episode.to_owned()).encode()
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

/// Contract (design D6): a name sort emits a letter `Heading` before each
/// lettered run and one flat `Leaf` row per episode at depth zero, keyed by
/// the encoded identity rather than a row position.
#[test]
fn each_episode_becomes_a_leaf_row_under_its_letter_heading() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();
    set_gui_list_sort(&mut app, GuiSortTarget::Podcasts(1), GuiListSort::Title);

    let list = section_of(&mut app).list;

    let rows: Vec<(String, GuiRowRole, usize)> = list
        .rows
        .iter()
        .map(|row| (row.key.as_str().to_owned(), row.role, row.depth))
        .collect();
    assert_eq!(
        rows,
        [
            ("podcasts-letter:O".to_owned(), GuiRowRole::Heading, 0),
            (episode_key("show-a", "a-old"), GuiRowRole::Leaf, 0),
            ("podcasts-letter:U".to_owned(), GuiRowRole::Heading, 0),
            (episode_key("show-a", "a-undated"), GuiRowRole::Leaf, 0),
            ("podcasts-letter:B".to_owned(), GuiRowRole::Heading, 0),
            (episode_key("show-b", "b-new"), GuiRowRole::Leaf, 0),
        ],
        "the name sort emits its letter heading before each run of episodes, \
         and the shared title key files `A Old` under O because it strips the \
         leading article"
    );
    assert_eq!(
        list.rows[0].cells.title, "O",
        "a heading row paints the letter as its title"
    );
}

/// Contract (design D6): the frame carries the projection's date order — the
/// newest episode first with an undated episode last — and no letter rail,
/// because the date sorts carry no letter.
#[test]
fn the_date_sorted_frame_orders_the_rows_newest_first_with_the_undated_last() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();

    let list = section_of(&mut app).list;

    let titles: Vec<&str> = list
        .rows
        .iter()
        .map(|row| row.cells.title.as_str())
        .collect();
    assert_eq!(
        titles,
        ["B New", "A Old", "A Undated"],
        "the frame carries the newest-first order with the undated episode last"
    );
    assert!(
        list.letters.is_none(),
        "the date sort carries no letter, so the frame paints no rail"
    );
}

/// Contract (design D5, invariant 30): the selected episode's Hero takes its
/// show as the header title, names the episode in the detail block, and
/// reserves the episode policy's Square artwork box holding the show's cover.
#[test]
fn the_hero_takes_the_show_as_its_header_title_with_the_square_art_shape() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();

    let hero = section_of(&mut app)
        .hero
        .expect("the selected episode's Hero paints");

    assert_eq!(
        hero.header.title, "Show B",
        "the show is the largest unit, so it takes the header title"
    );
    assert_eq!(hero.detail.label, "B New");
    assert_eq!(
        hero.detail.name.as_deref(),
        Some("B New"),
        "the episode names itself once the show took the header"
    );
    assert!(
        hero.detail.name_episode,
        "a parented detail names an episode"
    );
    assert_eq!(
        hero.art_shape,
        GuiArtShapeFrame::Square,
        "every podcast episode's artwork policy is Square"
    );
    assert!(hero.art.is_some(), "the parent show's cover rides the Hero");
}

/// Contract (design D1, D5): the Hero's facts are the episode builder's — the
/// duration as the header's one pill over the publish date as the detail's one
/// labelled row.
#[test]
fn the_hero_carries_the_duration_pill_over_the_published_row() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();

    let hero = section_of(&mut app)
        .hero
        .expect("the selected episode's Hero paints");

    assert_eq!(
        hero.header.pills,
        vec![GuiHeroPillFrame {
            segments: vec![GuiMetaSegmentFrame {
                text: "20:00".to_owned(),
                kind: GuiMetaKindFrame::Time,
            }],
            link: None,
        }],
        "the episode's duration is the header's one pill"
    );
    assert_eq!(
        hero.detail.rows,
        vec![GuiHeroFactRowFrame {
            label: GuiHeroFactLabelFrame::Published,
            value: vec![GuiMetaSegmentFrame {
                text: mbv_ui_model::ui_util::fmt_publish_date(1_800_000_000),
                kind: GuiMetaKindFrame::Date,
            }],
        }],
        "the publish date is the detail's one labelled row"
    );
}
