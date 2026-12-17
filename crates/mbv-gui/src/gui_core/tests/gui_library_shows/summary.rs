//! The Shows destination's summary panel (change `library-summary-panel` design
//! D4): the Recent, Favourites, and Upcoming tabs — the rows they hold and their
//! order, the pick each hands the Hero, and the image an Upcoming row takes from
//! its series. The fixtures seed a stub `App` alone, so no Service, worker, or
//! mock transport runs.

use super::*;
use crate::bridge::frame::list::GuiMetaKindFrame;
use crate::gui_core::gui_library::GuiSectionRequest;

/// One episode of a TV library's New list, dated by `date_added` as the TV
/// Latest fetch returns it, with a runtime so its Hero's meta line carries a
/// short fact after the series name.
fn new_episode(id: &str, name: &str, date_added: &str) -> EmbyItem {
    let mut item = make_item(name, "Episode");
    item.id = id.to_string();
    item.series_name = "Show".into();
    item.date_added = date_added.into();
    item.runtime_ticks = 1200 * mbv_emby_model::TICKS_PER_SECOND;
    item
}

/// One Upcoming premiere of a TV library.
fn premiere(
    series_id: &str,
    series_name: &str,
    premiere_date: &str,
) -> mbv_emby_model::UpcomingPremiere {
    mbv_emby_model::UpcomingPremiere {
        series_id: mbv_ids::ItemId::new(series_id),
        series_name: series_name.into(),
        season: Some(1),
        episode: Some(2),
        title: "The Episode".into(),
        premiere_date: premiere_date.into(),
    }
}

/// Contract: Recent holds every TV library's latest episodes from the last
/// seven days, newest first and once each, drops episodes older than seven
/// days, and gives the picked episode to the Hero.
#[test]
fn recent_merges_the_latest_episodes_and_gives_the_picked_hero() {
    let _guard = TestStateDirGuard::new();
    let mut app = empty_shows_app();
    let newest = crate::gui_core::test_support::date_added_secs_ago(3600);
    let mid = crate::gui_core::test_support::date_added_secs_ago(3 * 86_400);
    let oldest = crate::gui_core::test_support::date_added_secs_ago(6 * 86_400);
    let expired = crate::gui_core::test_support::date_added_secs_ago(8 * 86_400);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.shows_new.insert(
            "lib-a".into(),
            GuiSectionRequest::Landed(vec![
                new_episode("ep-old", "Old", &oldest),
                new_episode("ep-new", "New", &newest),
                new_episode("ep-expired", "Expired", &expired),
            ]),
        );
        gui.shows_new.insert(
            "lib-b".into(),
            GuiSectionRequest::Landed(vec![
                new_episode("ep-mid", "Mid", &mid),
                new_episode("ep-new", "New", &newest),
            ]),
        );
    });
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Row {
            dest: GuiRowDestination::Shows { lib_idx: 0 },
            verb: GuiRowVerb::Select,
            id: "shows-recent:ep-new".to_string(),
        },
    );

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    let ids: Vec<&str> = projection
        .recent
        .iter()
        .map(|row| row.id.as_str())
        .collect();
    assert_eq!(ids, ["ep-new", "ep-mid", "ep-old"]);
    assert_eq!(projection.recent[0].title, "Show");
    assert_eq!(projection.recent[0].subtitle.as_deref(), Some("New"));
    assert!(
        projection.recent[0].date.is_some(),
        "the row carries its date"
    );
    assert_eq!(projection.selected.as_deref(), Some("ep-new"));
    assert_eq!(
        projection.picked_row.as_deref(),
        Some("shows-recent:ep-new")
    );
    let hero = projection.hero.expect("the Hero paints");
    assert_eq!(hero.title, "New");
    assert_eq!(
        hero.parent.as_deref(),
        Some("Show"),
        "the flat episode's parent is its series, from the split title"
    );

    // The painted Hero (design D3, D6): the episode's own name titles it, and
    // its series leads the meta line, because the episode belongs to it — then
    // the episode's own short facts, and no body.
    let frame = painted_hero(&mut app);
    assert_eq!(
        frame.title, "New",
        "the episode's own name is the Hero's title"
    );
    assert_eq!(
        meta_text(&frame.meta),
        ["Show", "20:00"],
        "the series leads the meta line, then the episode's own runtime"
    );
    assert_eq!(
        frame.meta[0].segments.first().map(|segment| segment.kind),
        Some(GuiMetaKindFrame::Plain),
        "the series is a plain entry: no Shows row names a library place"
    );
    assert!(!frame.meta[0].place, "the series entry opens nothing");
}

/// Contract: a pick of a Recent row moves the fill and the Hero to that
/// episode, over a series the destination also holds.
#[test]
fn a_picked_recent_row_gives_the_hero_its_episode() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();
    let old = crate::gui_core::test_support::date_added_secs_ago(4 * 86_400);
    let new = crate::gui_core::test_support::date_added_secs_ago(3600);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.shows_new.insert(
            "lib-tv".into(),
            GuiSectionRequest::Landed(vec![
                new_episode("ep-old", "Old", &old),
                new_episode("ep-new", "New", &new),
            ]),
        );
    });

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Row {
            dest: GuiRowDestination::Shows { lib_idx: 0 },
            verb: GuiRowVerb::Select,
            id: "shows-recent:ep-old".to_string(),
        },
    );
    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    assert_eq!(projection.selected.as_deref(), Some("ep-old"));
    assert_eq!(
        projection.picked_row.as_deref(),
        Some("shows-recent:ep-old")
    );
}

/// Contract: Favourites holds the favourite series in title order, then the
/// favourite episodes; a favourite of another type shows nowhere.
#[test]
fn favourites_holds_series_in_title_order_before_episodes() {
    let _guard = TestStateDirGuard::new();
    let mut app = empty_shows_app();
    let mut box_set = make_item("Aaa", "BoxSet");
    box_set.id = "box-a".into();
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites.insert(
            "lib-tv".into(),
            GuiSectionRequest::Landed(vec![
                new_episode("ep-a", "Alpha", "2026-11-01T00:00:00.0000000Z"),
                series_item("series-z", "Zulu", "Zulu"),
                box_set,
                series_item("series-m", "Mike", "Mike"),
            ]),
        );
    });

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    let series: Vec<&str> = projection
        .favourite_series
        .iter()
        .map(|node| node.id.as_str())
        .collect();
    assert_eq!(series, ["series-m", "series-z"]);
    let episodes: Vec<&str> = projection
        .favourite_episodes
        .iter()
        .map(|row| row.id.as_str())
        .collect();
    assert_eq!(episodes, ["ep-a"]);
}

/// Contract (design D9): Upcoming holds the merged premieres, soonest first.
#[test]
fn upcoming_holds_the_premieres_soonest_first() {
    let _guard = TestStateDirGuard::new();
    let mut app = empty_shows_app();
    let later = premiere("series-a", "Show A", "2026-12-01T00:00:00.0000000Z");
    let sooner = premiere("series-b", "Show B", "2026-11-20T00:00:00.0000000Z");
    app.seed_tv_upcoming_snapshot_for_test("lib-a", vec![later.clone()]);
    app.seed_tv_upcoming_snapshot_for_test("lib-b", vec![sooner.clone()]);

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    let ids: Vec<&str> = projection
        .upcoming
        .iter()
        .map(|row| row.id.as_str())
        .collect();
    assert_eq!(ids, [sooner.stable_key(), later.stable_key()]);
    assert_eq!(projection.upcoming[0].title, "Show B");
    assert_eq!(
        projection.upcoming[0].subtitle.as_deref(),
        Some("S01:E02 — The Episode")
    );
}

/// Contract (design D9): a play or enqueue command on an Upcoming row acts on
/// nothing, so the Owner's queue stays untouched.
#[test]
fn an_upcoming_row_resolves_no_playable_item() {
    let _guard = TestStateDirGuard::new();
    let mut app = empty_shows_app();
    app.seed_tv_upcoming_snapshot_for_test(
        "lib-a",
        vec![premiere(
            "series-a",
            "Show A",
            "2026-11-20T00:00:00.0000000Z",
        )],
    );
    let id = crate::gui_core::test_support::gui_shows_projection(&mut app, 0).upcoming[0]
        .id
        .clone();

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| {
            crate::gui_core::gui_library::shows_projection::items::shows_item(&app, gui, 0, &id)
        }),
        None
    );
}

/// An Upcoming row shows its series' image (gui-delineated-rows design D5,
/// D6): the premiere has no Hero, so its row takes the row chain addressed to
/// the premiere's series, under the series' own declared tag — the image a
/// series row shows.
#[test]
fn an_upcoming_row_shows_its_series_image() {
    let _guard = TestStateDirGuard::new();
    let mut series = series_item("series-a", "Show A", "Show A");
    series.image_tags.thumb = "t1".into();
    // The premiere sits in the summary panel's carousel, whose cards read the
    // Thumbnails grid's Tile size (change `library-summary-panel` design D5).
    let key =
        mbv_images::row::emby_row_request(&series, false, mbv_images::RowSize::Tile).cache_key;
    let mut app = shows_app(vec![series]);
    app.seed_tv_upcoming_snapshot_for_test(
        "lib-a",
        vec![premiere(
            "series-a",
            "Show A",
            "2026-12-01T00:00:00.0000000Z",
        )],
    );
    let still = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        128,
        72,
        image::Rgba([20, 40, 60, 255]),
    ));
    app.seed_card_image_for_test(key.clone(), still);

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    assert_eq!(
        projection.upcoming[0].art,
        GuiRowArt::Image {
            key: key.clone(),
            square: false
        },
        "the premiere row shows the series image under the series' tag"
    );
    assert_eq!(projection.upcoming[0].media, GuiRowMediaKind::Video);
}
