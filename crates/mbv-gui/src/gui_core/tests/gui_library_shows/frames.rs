//! Tests of the Shows destination's neutral frames (`gui-component-architecture`
//! design D6 and D5, tasks 2.3 and 2.4): the All series tree becomes one
//! `GuiListFrame` with a row per role it emits and its A to Z rail, the New and
//! Upcoming lists become one flat `GuiListFrame` each, and the selected series
//! or episode becomes one `GuiHeroFrame` whose body is the selected season's
//! episodes. The tests read the frames the projection mints from `App` data, so
//! they guard the mapping and not a hand-built frame.

use super::*;
use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::library::{
    GuiDestinationList, GuiLibraryDetail, GuiShowsDetail, GuiShowsList,
};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFrame, GuiListHeadingFrame, GuiListId, GuiListRowFrame,
    GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowKey,
    GuiRowMediaKind, GuiRowRole, GuiRowThumbFrame,
};

/// The Shows list's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn shows_list_frame(app: &mut App) -> GuiListFrame {
    GuiShowsList::from_projection(
        0,
        &crate::gui_core::test_support::gui_shows_projection(app, 0),
    )
    .list_frame()
    .expect("a content view mints a list frame")
}

/// The Shows Hero's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn shows_hero_frame(app: &mut App) -> crate::bridge::frame::hero::GuiHeroFrame {
    GuiShowsDetail::from_projection(&crate::gui_core::test_support::gui_shows_projection(app, 0))
        .hero_frame()
        .expect("the selected row has a Hero")
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// The body list of `hero`, which only a series Hero carries.
fn workspace_body(hero: &crate::bridge::frame::hero::GuiHeroFrame) -> &GuiListFrame {
    let GuiHeroBodyFrame::Workspace(body) = &hero.body else {
        panic!("the series Hero paints a Workspace body");
    };
    body
}

/// A letter heading above the first series of its letter (design D6): a
/// `Heading` row that paints no press, and the rail's anchor for that letter.
#[test]
fn the_shows_tree_heads_each_letter_with_a_heading_row() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let frame = shows_list_frame(&mut app);

    let heading = row(&frame, "shows-letter:A");
    assert_eq!(heading.role, GuiRowRole::Heading);
    assert_eq!(heading.cells.title, "A");
    assert_eq!(heading.hover_actions.actions, Vec::new());
    assert!(!heading.expandable);
    let letters = frame.letters.as_ref().expect("the tree paints a rail");
    let anchored: Vec<(char, Option<&str>)> = letters
        .letters
        .iter()
        .filter(|letter| letter.letter == 'A' || letter.letter == 'B')
        .map(|letter| (letter.letter, letter.first.as_ref().map(GuiRowKey::as_str)))
        .collect();
    assert_eq!(
        anchored,
        [
            ('A', Some("shows-series:series-a")),
            ('B', Some("shows-series:series-b"))
        ]
    );
}

/// The tree's top-level series row (design D6): a `Root` at depth zero that
/// opens, carries its art thumb, and offers play, enqueue, and shuffle beside
/// its open control.
#[test]
fn the_shows_tree_roots_each_series() {
    let _guard = TestStateDirGuard::new();
    let mut first = series_item("series-a", "Alfred", "Alfred");
    first.image_tags.thumb = "tag".into();
    let key = mbv_images::row::emby_row_request(&first, false).cache_key;
    let mut app = shows_app(vec![first]);
    let still = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        450,
        300,
        image::Rgba([20, 40, 60, 255]),
    ));
    app.seed_card_image_for_test(key, still);

    let frame = shows_list_frame(&mut app);

    let series = row(&frame, "shows-series:series-a");
    assert_eq!(series.role, GuiRowRole::Root);
    assert_eq!(series.depth, 0);
    assert_eq!(series.cells.title, "Alfred");
    assert!(series.expandable);
    assert!(series.hover_actions.toggle);
    assert_eq!(
        series.hover_actions.actions,
        vec![
            GuiRowActionId::Play,
            GuiRowActionId::Enqueue,
            GuiRowActionId::Shuffle,
        ]
    );
    let Some(GuiRowThumbFrame::Image { square, .. }) = &series.art else {
        panic!("the seeded image is the series row's thumb");
    };
    assert!(!*square, "a 3:2 still cover-fills the thumb");
}

/// A season row under its series (design D6): a `Branch` at depth one, keyed by
/// the series and the season. A season whose episodes have landed and hold none
/// paints no open control, and one whose load has not landed opens to ask for
/// it.
#[test]
fn the_shows_tree_branches_each_season() {
    let _guard = TestStateDirGuard::new();
    let mut app = shows_app(vec![series_item("series-a", "Alfred", "Alfred")]);
    let mut loaded = make_item("Season 1", "Season");
    loaded.id = "season-1".into();
    let mut unloaded = make_item("Season 2", "Season");
    unloaded.id = "season-2".into();
    let mut empty = make_item("Specials", "Season");
    empty.id = "season-specials".into();
    let mut pilot = make_item("Pilot", "Episode");
    pilot.id = "ep-1".into();
    app.seed_series_detail_for_test(
        "series-a",
        SeriesDetail {
            seasons: vec![loaded, unloaded, empty],
            episodes: [
                ("season-1".to_string(), vec![pilot]),
                ("season-specials".to_string(), Vec::new()),
            ]
            .into_iter()
            .collect(),
        },
    );

    let frame = shows_list_frame(&mut app);

    let season_1 = row(&frame, "shows-season:series-a:season-1");
    assert_eq!(season_1.role, GuiRowRole::Branch);
    assert_eq!(season_1.depth, 1);
    assert_eq!(season_1.cells.title, "Season 1");
    assert!(season_1.expandable, "a season holding episodes opens");
    assert!(season_1.hover_actions.toggle);
    assert_eq!(
        season_1.hover_actions.actions,
        vec![
            GuiRowActionId::Play,
            GuiRowActionId::Enqueue,
            GuiRowActionId::Shuffle,
        ]
    );
    assert!(
        row(&frame, "shows-season:series-a:season-2").expandable,
        "a season whose load has not landed opens to ask for it"
    );
    let specials = row(&frame, "shows-season:series-a:season-specials");
    assert!(
        !specials.expandable && !specials.hover_actions.toggle,
        "a landed season with no episode paints no open control"
    );
}

/// An episode row under its season (design D6): a `Leaf` at depth two, whose
/// number and runtime paint the number and trailing cells, whose carried state
/// picks the row's tone, and whose hover offers play and enqueue alone.
#[test]
fn the_shows_tree_leaves_each_episode() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let frame = shows_list_frame(&mut app);

    let played = row(&frame, "shows-episode:ep-1");
    assert_eq!(played.role, GuiRowRole::Leaf);
    assert_eq!(played.depth, 2);
    assert_eq!(played.cells.number.as_deref(), Some("1"));
    assert_eq!(played.cells.title, "Pilot");
    assert_eq!(
        played.cells.trailing, None,
        "an unknown runtime paints no gutter value"
    );
    assert_eq!(played.play, Some(GuiHomeRowStateFrame::Played));
    assert!(!played.playing, "the tree paints no playing mark");
    assert_eq!(
        played.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
    let resumed = row(&frame, "shows-episode:ep-2");
    assert_eq!(
        resumed.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "20:00".to_owned(),
            kind: GuiMetaKindFrame::Time,
        })
    );
    assert_eq!(
        resumed.play,
        Some(GuiHomeRowStateFrame::Active { progress: Some(25) })
    );
}

/// The New view's rows (design D6): a flat list of leaves at depth zero, whose
/// second title line and date gutter are the old Home section's, and whose art
/// thumb carries the row's own state. The date-sorted list paints no rail.
#[test]
fn the_new_view_projects_flat_rows() {
    let _guard = TestStateDirGuard::new();
    let mut app = empty_shows_app();
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.shows_new.insert(
            "lib-a".into(),
            GuiSectionRequest::Landed(vec![new_episode(
                "ep-new",
                "New",
                "2026-11-10T00:00:00.0000000Z",
            )]),
        );
    });
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::LibrarySetView {
            lib_idx: 0,
            view: GuiLibraryView::New,
        },
    );

    let frame = shows_list_frame(&mut app);

    assert_eq!(frame.shape, GuiListShape::Flat);
    let flat = row(&frame, "ep-new");
    assert_eq!(flat.role, GuiRowRole::Leaf);
    assert_eq!(flat.depth, 0);
    assert_eq!(flat.cells.title, "Show");
    assert_eq!(flat.cells.subtitle.as_deref(), Some("New"));
    assert_eq!(
        flat.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "10 Nov".to_owned(),
            kind: GuiMetaKindFrame::Date,
        })
    );
    assert_eq!(
        flat.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
    assert_eq!(
        flat.art,
        Some(GuiRowThumbFrame::NoSource(GuiRowMediaKind::Video)),
        "an item with no image source paints the video icon"
    );
    assert!(
        frame.letters.is_none(),
        "the date-sorted list paints no rail"
    );
}

/// The Upcoming view's rows (design D6): every premiere is display-only, so it
/// offers no hover action and carries the series name over the premiere line.
#[test]
fn the_upcoming_view_projects_display_only_rows() {
    let _guard = TestStateDirGuard::new();
    let mut app = empty_shows_app();
    let premiere = premiere("series-a", "Show A", "2026-11-20T00:00:00.0000000Z");
    app.seed_tv_upcoming_snapshot_for_test("lib-a", vec![premiere.clone()]);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::LibrarySetView {
            lib_idx: 0,
            view: GuiLibraryView::Upcoming,
        },
    );

    let frame = shows_list_frame(&mut app);

    let flat = row(&frame, &premiere.stable_key());
    assert_eq!(flat.cells.title, "Show A");
    assert_eq!(
        flat.cells.subtitle.as_deref(),
        Some("S01:E02 — The Episode")
    );
    assert!(
        flat.hover_actions.actions.is_empty(),
        "a display-only premiere takes no play and no enqueue"
    );
}

/// The series Hero (design D5): the series' header pills, its block over the
/// selected season with the episode count, the Play and Enqueue actions, the
/// heart, and the Episodes body with its season dropdown and the playing row.
#[test]
fn the_series_hero_projects_its_facts_and_episodes_body() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();
    let mut playing = make_item("Pilot", "Episode");
    playing.id = "ep-1".into();
    app.adopt_playing_queue_items_with_active_for_test(
        vec![mbv_queue::QueueItem::Emby(Box::new(playing))],
        0,
        0,
    );
    app.edit_player_status_for_test(|status| {
        status.active = true;
        status.current_idx = 0;
    });

    let hero = shows_hero_frame(&mut app);

    assert_eq!(hero.header.title, "Alfred");
    assert_eq!(
        hero.header
            .pills
            .iter()
            .map(|pill| pill.segments.iter().map(|s| s.text.as_str()).collect())
            .collect::<Vec<String>>(),
        ["2013 - 2022", "Drama", "2 Seasons"]
    );
    assert_eq!(hero.detail.label, "Alfred");
    assert_eq!(hero.detail.name.as_deref(), Some("Season 1"));
    assert!(!hero.detail.name_episode);
    assert_eq!(
        hero.detail.pills[0].segments,
        [GuiMetaSegmentFrame {
            text: "2 episodes".to_owned(),
            kind: GuiMetaKindFrame::Plain,
        }]
    );
    assert_eq!(hero.detail.rows.len(), 1, "the Network row");
    assert_eq!(
        hero.actions
            .iter()
            .map(|action| (action.id.as_str(), action.label.as_str()))
            .collect::<Vec<_>>(),
        [("play", "Play"), ("enqueue", "Enqueue")]
    );
    let favourite = hero
        .favourite
        .as_ref()
        .expect("a series supports favourites");
    assert_eq!(favourite.item.as_str(), "series-a");
    assert!(!favourite.favourite);

    let body = workspace_body(&hero);
    assert_eq!(body.id, GuiListId::new("shows-hero:series-a"));
    assert_eq!(
        body.header.heading,
        GuiListHeadingFrame::Title("Episodes".to_owned())
    );
    let seasons = &body.header.choices[0];
    assert_eq!(seasons.id.as_str(), "seasons");
    assert_eq!(seasons.label, "Season 1");
    let entries: Vec<(&str, &str, bool)> = seasons
        .entries
        .iter()
        .map(|entry| (entry.key.as_str(), entry.label.as_str(), entry.checked))
        .collect();
    assert_eq!(
        entries,
        [
            ("season-1", "Season 1", true),
            ("season-2", "Season 2", false)
        ]
    );
    let rows: Vec<(&str, &str, &str)> = body
        .rows
        .iter()
        .map(|row| {
            (
                row.key.as_str(),
                row.cells.number.as_deref().unwrap_or_default(),
                row.cells.title.as_str(),
            )
        })
        .collect();
    assert_eq!(rows, [("ep-1", "1", "Pilot"), ("ep-2", "2", "Second")]);
    let playing: Vec<bool> = body.rows.iter().map(|row| row.playing).collect();
    assert_eq!(
        playing,
        [true, false],
        "the row whose episode plays at the playhead keeps its own mark"
    );
    assert!(body.notice.is_none());
}

/// The episode Hero of the New view (design D5): the series takes the header
/// and the episode paints in the block's name line, one step smaller, with no
/// body band.
#[test]
fn the_episode_hero_takes_the_series_in_the_header() {
    let _guard = TestStateDirGuard::new();
    let mut app = empty_shows_app();
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.shows_new.insert(
            "lib-a".into(),
            GuiSectionRequest::Landed(vec![new_episode(
                "ep-new",
                "New",
                "2026-11-10T00:00:00.0000000Z",
            )]),
        );
    });
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::LibrarySetView {
            lib_idx: 0,
            view: GuiLibraryView::New,
        },
    );

    let hero = shows_hero_frame(&mut app);

    assert_eq!(hero.header.title, "Show", "the series took the header");
    assert_eq!(hero.detail.label, "New");
    assert_eq!(hero.detail.name.as_deref(), Some("New"));
    assert!(hero.detail.name_episode);
    assert_eq!(hero.detail.pills, Vec::new());
    assert!(matches!(hero.body, GuiHeroBodyFrame::None));
}

/// Switching to Shows sends its list and Hero frames (task 2.12): the neutral
/// Library section carries the All tree and the selected series' Hero.
#[test]
fn switching_to_shows_sends_its_list_and_hero_frames() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let (neutral, GuiDestinationList::Shows(list), GuiLibraryDetail::Shows(detail)) =
        neutral_library_pass(&mut app)
    else {
        panic!("the active destination is Shows");
    };

    assert_eq!(
        neutral.list,
        list.list_frame().expect("the All view mints a list frame")
    );
    assert_eq!(neutral.hero, detail.hero_frame());
}
