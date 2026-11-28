//! The Shows destination's neutral frames (`gui-component-architecture` task
//! 13.2, design D6 and D5): the All tree's rows and letter rail, the New and
//! Upcoming flat rows, and the series and episode Hero with its fact rows, its
//! empty cast, and the Episodes Workspace body. The fixtures seed a stub `App`
//! alone, so no Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::hero::{GuiHeroFactLabelFrame, GuiHeroFactRowFrame};
use crate::gui_core::GuiLibraryCommand;
use crate::gui_core::gui_library::GuiSectionRequest;
use crate::gui_core::test_support::{apply_gui_library_command, with_stub_gui};
use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::test_support::make_item;
use mbv_emby_model::{EmbyItem, UpcomingPremiere};
use mbv_ui_model::browse::{BrowseLevel, BrowseResting, SeriesDetail, ServerRows};
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;

/// The Shows section frame over the stub `App` a test holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, |core| section(core, 0, Some("Shows"))).expect("the Shows section paints")
}

/// A series row of the series list, with its sort name.
fn series_item(id: &str, name: &str, sort_name: &str) -> EmbyItem {
    let mut item = make_item(name, "Series");
    item.id = id.to_string();
    item.sort_name = sort_name.to_string();
    item
}

/// A browse level over `items`, as the series list's root level.
fn level(items: Vec<EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: "lib-tv".to_string(),
        title: "Shows".to_string(),
        items,
        rows: ServerRows::new(0),
        resting: BrowseResting::new(0, 0),
        item_types: None,
        unplayed_only: false,
        sort_by: "SortName".to_string(),
        sort_order: "Ascending".to_string(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: None,
        music_grouping: None,
    }
}

/// A stub `App` whose Shows library is the active destination, with no root
/// level yet.
fn empty_shows_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = "lib-tv".into();
    library.collection_type = "tvshows".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::EmbyLibrary(0));
    app
}

/// A stub `App` whose Shows library is the active destination, with the
/// series list's root level.
fn shows_app(items: Vec<EmbyItem>) -> App {
    let mut app = empty_shows_app();
    app.edit_library_for_test(0, |library| library.nav_stack.push(level(items)));
    app
}

/// The All view's fixture: two root series, the first with a cached detail
/// whose first season has loaded episodes and whose second season has not.
fn series_tree_app() -> App {
    let mut first = series_item("series-a", "Alfred", "Alfred");
    first.image_tags.thumb = "tag".into();
    first.genres = vec!["Drama".into()];
    first.production_year = 2013;
    first.end_year = 2022;
    first.studios = vec!["FX".into()];
    let second = series_item("series-b", "Bridgerton", "Bridgerton");
    let mut app = shows_app(vec![first, second]);
    let mut played = make_item("Pilot", "Episode");
    played.id = "ep-1".into();
    played.index_number = 1;
    played.played = true;
    let mut resumed = make_item("Second", "Episode");
    resumed.id = "ep-2".into();
    resumed.index_number = 2;
    resumed.playback_position_ticks = 300 * mbv_emby_model::TICKS_PER_SECOND;
    resumed.runtime_ticks = 1200 * mbv_emby_model::TICKS_PER_SECOND;
    let mut season = make_item("Season 1", "Season");
    season.id = "season-1".into();
    let mut later = make_item("Season 2", "Season");
    later.id = "season-2".into();
    let detail = SeriesDetail {
        seasons: vec![season, later],
        episodes: [("season-1".to_string(), vec![played, resumed])]
            .into_iter()
            .collect(),
    };
    app.seed_series_detail_for_test("series-a", detail);
    app
}

/// One episode of the New list, dated by `date_added` as the TV Latest fetch
/// returns it.
fn new_episode(id: &str, name: &str, date_added: &str) -> EmbyItem {
    let mut item = make_item(name, "Episode");
    item.id = id.to_string();
    item.series_name = "Show".into();
    item.date_added = date_added.into();
    item
}

/// A stub `App` whose Shows library holds the New list of two episodes, newest
/// first, and whose active view is New.
fn new_view_app() -> App {
    let mut app = empty_shows_app();
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.shows_new.insert(
            "lib-tv".into(),
            GuiSectionRequest::Landed(vec![
                new_episode("ep-old", "Old", "2026-11-01T00:00:00.0000000Z"),
                new_episode("ep-new", "New", "2026-11-10T00:00:00.0000000Z"),
            ]),
        );
    });
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::LibrarySetView {
            lib_idx: 0,
            view: GuiLibraryView::New,
        },
    );
    app
}

/// One Upcoming premiere of the TV library.
fn premiere(series_id: &str, series_name: &str, premiere_date: &str) -> UpcomingPremiere {
    UpcomingPremiere {
        series_id: mbv_ids::ItemId::new(series_id),
        series_name: series_name.into(),
        season: Some(1),
        episode: Some(2),
        title: "The Episode".into(),
        premiere_date: premiere_date.into(),
    }
}

/// A stub `App` whose Shows library holds two Upcoming premieres, soonest
/// first, and whose active view is Upcoming.
fn upcoming_view_app() -> App {
    let mut app = empty_shows_app();
    let later = premiere("series-a", "Show A", "2026-12-01T00:00:00.0000000Z");
    let sooner = premiere("series-b", "Show B", "2026-11-20T00:00:00.0000000Z");
    app.seed_tv_upcoming_snapshot_for_test("lib-tv", vec![later, sooner]);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::LibrarySetView {
            lib_idx: 0,
            view: GuiLibraryView::Upcoming,
        },
    );
    app
}

/// One rail letter's anchored row.
fn rail_anchor(letters: &GuiLettersFrame, letter: char) -> Option<&str> {
    letters
        .letters
        .iter()
        .find(|entry| entry.letter == letter)
        .and_then(|entry| entry.first.as_ref())
        .map(GuiRowKey::as_str)
}

/// Contract (design D6): the All frame is a tree that emits one `Heading` row
/// per rail letter, then the letter's series `Root` rows, each series' `Branch`
/// season rows at depth one, and the loaded season's `Leaf` episodes at depth
/// two — and its header offers the tree controls.
#[test]
fn the_all_tree_frame_emits_the_heading_root_branch_and_leaf_rows() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let list = section_of(&mut app).list;

    assert_eq!(list.shape, GuiListShape::Tree, "All paints the tree shape");
    assert_eq!(list.id.to_string(), "shows:0:all");
    let rows: Vec<(&str, GuiRowRole, usize)> = list
        .rows
        .iter()
        .map(|row| (row.key.as_str(), row.role, row.depth))
        .collect();
    assert_eq!(
        rows,
        [
            ("shows-letter:A", GuiRowRole::Heading, 0),
            ("shows-series:series-a", GuiRowRole::Root, 0),
            ("shows-season:series-a:season-1", GuiRowRole::Branch, 1),
            ("shows-episode:ep-1", GuiRowRole::Leaf, 2),
            ("shows-episode:ep-2", GuiRowRole::Leaf, 2),
            ("shows-season:series-a:season-2", GuiRowRole::Branch, 1),
            ("shows-letter:B", GuiRowRole::Heading, 0),
            ("shows-series:series-b", GuiRowRole::Root, 0),
        ],
        "the tree emits its heading, root, branch, and leaf rows in paint order"
    );
    assert!(
        list.header.expand_all && list.header.collapse_all,
        "a tree list's header offers Expand all and Collapse all"
    );
}

/// Contract (design D6): the tree's collection rows carry the hover controls a
/// collection offers, and a series or season that holds or awaits children is
/// expandable — a season whose episode load has not landed included.
#[test]
fn the_all_tree_collection_rows_carry_their_hover_controls() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let list = section_of(&mut app).list;

    let collection_actions = vec![
        GuiRowActionId::Play,
        GuiRowActionId::Enqueue,
        GuiRowActionId::Shuffle,
    ];
    let series = &list.rows[1];
    assert_eq!(series.cells.title, "Alfred");
    assert_eq!(series.hover_actions.actions, collection_actions);
    assert!(
        series.expandable && series.hover_actions.toggle,
        "a series with a cached detail opens"
    );
    let loaded = &list.rows[2];
    assert_eq!(loaded.cells.title, "Season 1");
    assert_eq!(loaded.hover_actions.actions, collection_actions);
    assert!(
        loaded.expandable && loaded.hover_actions.toggle,
        "a season with landed episodes opens"
    );
    let awaiting = &list.rows[5];
    assert_eq!(awaiting.cells.title, "Season 2");
    assert!(
        awaiting.expandable && awaiting.hover_actions.toggle,
        "a season whose episode load has not landed still opens, so its open asks for the load"
    );
}

/// Contract (design D6): the tree's episode leaves carry their index number and
/// name, their runtime as a time-typed trailing cell, and the play and enqueue
/// controls of an item that is no collection.
#[test]
fn the_all_tree_episode_rows_carry_their_number_and_runtime() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let list = section_of(&mut app).list;

    let first = &list.rows[3];
    assert_eq!(first.cells.number.as_deref(), Some("1"));
    assert_eq!(first.cells.title, "Pilot");
    assert_eq!(
        first.cells.trailing, None,
        "an episode of unknown runtime paints no gutter value"
    );
    let second = &list.rows[4];
    assert_eq!(second.cells.number.as_deref(), Some("2"));
    assert_eq!(
        second.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "20:00".to_owned(),
            kind: GuiMetaKindFrame::Time,
        }),
        "the runtime paints as a time-typed trailing cell"
    );
    assert_eq!(
        second.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
        "an episode offers play and enqueue, never shuffle or a toggle"
    );
}

/// Contract (design D6): the All frame's rail spans A to Z and anchors each
/// letter on the first series row under it.
#[test]
fn the_all_tree_frame_anchors_each_rail_letter_on_its_first_series() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let list = section_of(&mut app).list;

    let letters = list.letters.as_ref().expect("the All tree paints a rail");
    assert_eq!(letters.letters.len(), 26, "the rail spans A to Z");
    assert_eq!(rail_anchor(letters, 'A'), Some("shows-series:series-a"));
    assert_eq!(rail_anchor(letters, 'B'), Some("shows-series:series-b"));
    assert_eq!(rail_anchor(letters, 'C'), None, "no series starts with C");
}

/// Contract (design D6, D9): New is a flat list of leaf rows, newest first,
/// each with the series as its title, the episode as its subtitle, its date as
/// a date-typed trailing cell, and play and enqueue — and no rail while the
/// sort is by date.
#[test]
fn the_new_frame_emits_flat_leaf_rows_with_their_date() {
    let _guard = TestStateDirGuard::new();
    let mut app = new_view_app();

    let list = section_of(&mut app).list;

    assert_eq!(list.shape, GuiListShape::Flat);
    assert_eq!(list.id.to_string(), "shows:0:new");
    let keys: Vec<&str> = list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["ep-new", "ep-old"], "the newest episode is first");
    let roles: Vec<(GuiRowRole, usize)> =
        list.rows.iter().map(|row| (row.role, row.depth)).collect();
    assert_eq!(roles, [(GuiRowRole::Leaf, 0), (GuiRowRole::Leaf, 0)]);
    let newest = &list.rows[0];
    assert_eq!(newest.cells.title, "Show", "the series names the row");
    assert_eq!(newest.cells.subtitle.as_deref(), Some("New"));
    assert_eq!(
        newest.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "10 Nov".to_owned(),
            kind: GuiMetaKindFrame::Date,
        }),
        "the added date paints as a date-typed trailing cell"
    );
    assert_eq!(
        newest.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
    assert!(
        list.letters.is_none(),
        "the date sort carries no letter, so the frame paints no rail"
    );
}

/// Contract (design D9): Upcoming is a flat list of leaf rows, soonest first,
/// each with the premiere's series, number and title, its date as a
/// date-typed trailing cell, and no hover action, because a premiere is
/// display-only.
#[test]
fn the_upcoming_frame_emits_display_only_flat_rows() {
    let _guard = TestStateDirGuard::new();
    let mut app = upcoming_view_app();

    let list = section_of(&mut app).list;

    assert_eq!(list.shape, GuiListShape::Flat);
    let keys: Vec<&str> = list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            premiere("series-b", "Show B", "2026-11-20T00:00:00.0000000Z").stable_key(),
            premiere("series-a", "Show A", "2026-12-01T00:00:00.0000000Z").stable_key(),
        ],
        "the soonest premiere is first"
    );
    let soonest = &list.rows[0];
    assert_eq!(soonest.role, GuiRowRole::Leaf);
    assert_eq!(soonest.cells.title, "Show B");
    assert_eq!(
        soonest.cells.subtitle.as_deref(),
        Some("S01:E02 — The Episode")
    );
    assert_eq!(
        soonest.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "20 Nov".to_owned(),
            kind: GuiMetaKindFrame::Date,
        })
    );
    assert!(
        soonest.hover_actions.actions.is_empty() && !soonest.hover_actions.toggle,
        "a premiere takes no play, enqueue, or toggle"
    );
    assert!(list.letters.is_none(), "an Upcoming row carries no letter");
}

/// Contract (design D5): the series Hero's header carries the series' name and
/// fact pills, its detail block carries the labelled fact rows, and Shows has
/// no cast.
#[test]
fn the_series_hero_frame_carries_the_series_fact_rows_and_no_cast() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let hero = section_of(&mut app).hero.expect("the series Hero paints");

    assert_eq!(hero.header.title, "Alfred");
    let pills: Vec<String> = hero
        .header
        .pills
        .iter()
        .map(|pill| pill.segments.iter().map(|s| s.text.as_str()).collect())
        .collect();
    assert_eq!(pills, ["2013 - 2022", "Drama", "2 Seasons"]);
    assert_eq!(
        hero.detail.rows,
        vec![GuiHeroFactRowFrame {
            label: GuiHeroFactLabelFrame::Network,
            value: vec![GuiMetaSegmentFrame {
                text: "FX".to_owned(),
                kind: GuiMetaKindFrame::Plain,
            }],
        }],
        "the network is the Hero's one labelled fact row"
    );
    assert!(hero.cast.is_empty(), "no Shows item carries a cast");
    let actions: Vec<&str> = hero.actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(actions, ["play", "enqueue"]);
}

/// Contract (design D5, D6): the series Hero's body is one Episodes Workspace
/// over the selected season, whose header holds the season dropdown and whose
/// rows are the season's episodes, keyed by the bare episode id the Workspace's
/// commands name.
#[test]
fn the_series_hero_body_is_the_selected_seasons_episodes_workspace() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let hero = section_of(&mut app).hero.expect("the series Hero paints");

    let GuiHeroBodyFrame::Workspace(body) = hero.body else {
        panic!("the series Hero paints its Episodes body");
    };
    assert_eq!(body.id.to_string(), "shows-hero:series-a");
    assert_eq!(body.shape, GuiListShape::Flat);
    assert_eq!(
        body.header.heading,
        GuiListHeadingFrame::Title("Episodes".to_owned())
    );
    let choice = &body.header.choices[0];
    assert_eq!(choice.id.as_str(), "seasons");
    assert_eq!(choice.label, "Season 1", "the trigger names the selection");
    let entries: Vec<(&str, bool)> = choice
        .entries
        .iter()
        .map(|entry| (entry.key.as_str(), entry.checked))
        .collect();
    assert_eq!(entries, [("season-1", true), ("season-2", false)]);
    let keys: Vec<&str> = body.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        ["ep-1", "ep-2"],
        "the body keys its rows by the bare episode id"
    );
    let numbers: Vec<Option<&str>> = body
        .rows
        .iter()
        .map(|row| row.cells.number.as_deref())
        .collect();
    assert_eq!(numbers, [Some("1"), Some("2")]);
    assert_eq!(
        body.rows[1].cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "20:00".to_owned(),
            kind: GuiMetaKindFrame::Time,
        })
    );
    assert!(
        body.notice.is_none(),
        "a landed season paints no loading notice"
    );
}

/// Contract (design D5): the body marks the row of the episode playing at the
/// playhead, and only that row.
#[test]
fn the_workspace_marks_the_playing_episode_row() {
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

    let hero = section_of(&mut app).hero.expect("the series Hero paints");

    let GuiHeroBodyFrame::Workspace(body) = hero.body else {
        panic!("the series Hero paints its Episodes body");
    };
    let marks: Vec<bool> = body.rows.iter().map(|row| row.playing).collect();
    assert_eq!(
        marks,
        [true, false],
        "the playing episode's row alone carries the mark"
    );
}

/// Contract (design D5, invariant 30): an episode Hero takes its series as the
/// header title, names the episode in the detail block, and paints no body.
#[test]
fn the_episode_hero_frame_paints_no_body_and_names_its_series_in_the_header() {
    let _guard = TestStateDirGuard::new();
    let mut app = new_view_app();

    let hero = section_of(&mut app).hero.expect("the episode Hero paints");

    assert_eq!(
        hero.header.title, "Show",
        "the series takes the header title"
    );
    assert_eq!(hero.detail.label, "New");
    assert_eq!(
        hero.detail.name.as_deref(),
        Some("New"),
        "the episode names itself in the detail block"
    );
    assert!(hero.detail.name_episode);
    assert_eq!(hero.body, GuiHeroBodyFrame::None);
    assert!(hero.cast.is_empty(), "no Shows item carries a cast");
}
