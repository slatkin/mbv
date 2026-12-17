//! Tests of the GUI Library's Shows projection (add-gui-library-panel
//! design D14; gui-collection-dropdown design D8): the series list's tree —
//! the series nodes with their rail letters, their seasons, and each season's
//! episodes or `None` while unloaded — the series Hero from the TUI's series
//! producer with its one Workspace section per season, and the stale
//! selection's first-row fallback. The projection reads the seeded `App` data alone, so no
//! Service, worker, or mock transport runs. The section seed a tree season press
//! leaves lives in the `season_seed` child module, and the body's own loads in
//! the `body_loads` one.

use super::*;
use mbv_queue::ServiceKind;

use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame, GuiHeroMetaFrame};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiMetaKindFrame, GuiRowActionId, GuiRowRole,
};
use crate::gui_core::gui_library::GuiSectionRequest;
use mbv_client_core::config::TestStateDirGuard;
use mbv_queue::TvContentMode;
use mbv_ui_model::media_list::{ActiveProgress, MediaSemanticState};
use rstest::rstest;

mod body_loads;
mod season_seed;

/// The Hero frame the window paints for the active destination.
fn painted_hero(app: &mut App) -> GuiHeroFrame {
    with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the presented destination paints a section")
        .hero
        .expect("the selected row's Hero paints")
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

/// A series row of the series list, with its sort name.
fn series_item(id: &str, name: &str, sort_name: &str) -> EmbyItem {
    let mut item = make_item(name, "Series");
    item.id = id.to_string();
    item.sort_name = sort_name.to_string();
    item
}

/// A browse level over `items`, as the series list's landed All root: the
/// Series item type and the `SortName` order the All fetch asks for, and the
/// All mode stamped on it.
fn level(items: Vec<EmbyItem>) -> mbv_ui_model::browse::BrowseLevel {
    mbv_ui_model::browse::BrowseLevel {
        parent_id: "lib-tv".to_string(),
        title: "Shows".to_string(),
        items,
        rows: mbv_ui_model::browse::ServerRows::new(0),
        resting: mbv_ui_model::browse::BrowseResting::new(0, 0),
        item_types: Some("Series".to_string()),
        unplayed_only: false,
        sort_by: "SortName".to_string(),
        sort_order: "Ascending".to_string(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: Some(TvContentMode::All),
    }
}

/// A stub `App` whose Shows library is the active destination, with no root
/// level yet — the shape a launch restored onto Shows presents.
fn empty_shows_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = "lib-tv".into();
    library.collection_type = "tvshows".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// A stub `App` whose Shows library is the active destination, with the
/// series list's root level landed in the All mode.
fn shows_app(items: Vec<EmbyItem>) -> App {
    let mut app = empty_shows_app();
    app.edit_library_for_test(0, |library| {
        library.tv_content_mode = Some(TvContentMode::All);
        library.nav_stack.push(level(items));
    });
    app
}

/// The All series mode's fixture (design D14): two root series, the first
/// with a cached detail whose first season has loaded episodes and whose
/// second season has not, and a selected series in the App's Shows selection.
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
    crate::gui_core::test_support::gui_tv_select_series(&mut app, 0, "series-a");
    app
}

/// The All series mode's tree (design D14): the nodes are the root level's
/// series in the server's `SortName` order, each with its rail letter over the
/// sort name and its seasons from the cached detail — the loaded season's
/// episode rows and `None` for a season whose load has not landed — and the
/// picked series is the Hero's.
#[test]
fn the_series_mode_projects_the_tree() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    let ids: Vec<&str> = projection
        .series
        .iter()
        .map(|node| node.id.as_str())
        .collect();
    assert_eq!(
        ids,
        ["series-a", "series-b"],
        "the tree's nodes are the root series"
    );
    let letters: Vec<char> = projection
        .series
        .iter()
        .map(|node| node.sort_letter)
        .collect();
    assert_eq!(letters, ['A', 'B'], "the rail letters read the sort names");
    assert_eq!(
        projection.selected.as_deref(),
        Some("series-a"),
        "the picked series node is the Hero's"
    );
    let tree = &projection.series[0];
    assert!(tree.expandable, "a series with a season is expandable");
    let seasons: Vec<&str> = tree
        .seasons
        .iter()
        .map(|season| season.id.as_str())
        .collect();
    assert_eq!(seasons, ["season-1", "season-2"]);
    assert_eq!(
        tree.seasons[0].episodes.as_ref().map(Vec::len),
        Some(2),
        "the loaded season carries its episode rows"
    );
    assert!(
        tree.seasons[1].episodes.is_none(),
        "an unloaded season carries None, so its open asks for the load"
    );
    assert!(
        projection.series[1].seasons.is_empty() && projection.series[1].expandable,
        "a series without a cached detail paints closed and expandable"
    );
}

/// PR 1021 regression: presenting Shows with an empty root starts the series
/// root load from the frame ensure, without the `OpenDestination` click that was
/// the only trigger. A launch restored onto Shows paints an empty list until
/// that click. Two frame passes must leave one loading root, so the trigger
/// does not fire again while the request is in flight.
#[test]
fn presenting_an_empty_shows_root_starts_the_root_load_once_without_an_open_destination_click() {
    let _guard = TestStateDirGuard::new();
    let mut app = empty_shows_app();

    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Shows { lib_idx: 0 },
    );
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Shows { lib_idx: 0 },
    );

    assert_eq!(
        app.libs_for_test()[0].nav_stack.len(),
        1,
        "one root level is started"
    );
    let root = &app.libs_for_test()[0].nav_stack[0];
    assert!(
        root.loading,
        "the root level is loading, so the next frame does not re-request it"
    );
    assert_eq!(
        root.tv_content_mode.as_ref(),
        Some(&TvContentMode::All),
        "the root load is the All series list the Shows destination presents"
    );
}

/// The series Hero comes from the D1 series builder (design D14;
/// gui-hero-design-polish design D1): the year range, each genre, and the
/// season count, and the network as pills — and the Workspace holds one
/// section per season, each with its own landed episodes and their
/// played/progress states (change `shows-hero-season-sections` design D2).
#[test]
fn the_series_hero_carries_the_d1_facts_and_the_workspace() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    let hero = projection.hero.expect("the series Hero paints");
    assert_eq!(hero.title, "Alfred");
    assert_eq!(
        hero.parent, None,
        "a series is its own largest unit, so it has no parent"
    );
    assert_eq!(
        pill_texts(&hero.facts),
        vec!["2013 - 2022", "Drama", "2 Seasons", "FX"],
        "the Hero carries the D1 series builder's pills"
    );
    assert_eq!(
        row_texts(&hero.facts),
        vec![],
        "the series Hero has no fact row"
    );
    assert_eq!(
        hero.art_shape,
        crate::gui_core::gui_library::GuiArtShape::Portrait,
        "the series art is its Primary poster, not the landscape chain"
    );
    assert!(hero.art.is_some(), "the declared poster fetches its art");
    let workspace = hero
        .workspace
        .expect("the series Hero carries its Workspace");
    let sections: Vec<(&str, &str)> = workspace
        .seasons
        .iter()
        .map(|season| (season.season_id.as_str(), season.name.as_str()))
        .collect();
    assert_eq!(
        sections,
        [("season-1", "Season 1"), ("season-2", "Season 2"),],
        "the Workspace holds one section per season, under the Service's names"
    );
    assert_eq!(
        workspace.seasons[0].episode_count,
        Some(2),
        "the landed list names the first season's episode count"
    );
    let states: Vec<MediaSemanticState> = workspace.seasons[0]
        .episodes
        .iter()
        .flatten()
        .map(|row| row.state.clone())
        .collect();
    assert_eq!(
        states,
        vec![
            MediaSemanticState::Played,
            MediaSemanticState::Active {
                progress: Some(ActiveProgress::new(25))
            },
        ],
        "the landed section's rows carry the played/progress states"
    );
    assert!(
        workspace.seasons[0].episodes.is_some() && workspace.seasons[1].episodes.is_none(),
        "only the season whose list landed counts as arrived"
    );

    // The painted Hero (design D3, D6; change `shows-hero-season-sections`
    // design D3): the series' own name titles it, and its pills lead the meta
    // line — the year span, the genres, the season count, and the network. A series is its
    // own largest unit, so nothing leads the line and no entry opens a place,
    // and the open season's header carries its episode count.
    let frame = painted_hero(&mut app);
    assert_eq!(
        frame.title, "Alfred",
        "the series' own name is the Hero's title"
    );
    assert!(!frame.title_link, "a series sits in no larger unit");
    assert_eq!(
        meta_text(&frame.meta),
        ["2013 - 2022", "Drama", "2 Seasons", "FX"],
        "the series' own short facts lead, and no season count follows"
    );
    assert!(
        frame.cast.is_empty(),
        "no Shows item carries a cast, so none rides"
    );
}

/// The series Hero's body is the seasons list (change
/// `shows-hero-season-sections` design D1, D3): one expandable `Heading` row per
/// season, keyed by `shows-season:{season_id}`, carrying the Service's name,
/// the episode count, the season's thumb, and its Play, Enqueue, and Shuffle;
/// then the landed season's episode leaves, keyed by the bare episode id with
/// the runtime as the trailing value and the play state. A season whose list has
/// not landed paints its heading alone, so the body does not count as landed.
#[test]
fn the_series_hero_paints_one_season_section_per_season() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let frame = painted_hero(&mut app);

    let GuiHeroBodyFrame::Tracklist {
        list,
        sections_landed,
        section_seed,
        ..
    } = &frame.body
    else {
        panic!("a series Hero paints the seasons body");
    };
    let keys: Vec<&str> = list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "shows-season:season-1",
            "ep-1",
            "ep-2",
            "shows-season:season-2"
        ],
        "one heading per season, over the landed season's bare-id leaves"
    );
    let heading = &list.rows[0];
    assert_eq!(heading.role, GuiRowRole::Heading);
    assert!(heading.expandable, "a season section opens");
    assert_eq!(heading.cells.title, "Season 1");
    assert_eq!(
        heading.cells.subtitle.as_deref(),
        Some("2 episodes"),
        "the heading carries the season's episode count"
    );
    assert_eq!(
        heading.hover_actions.actions,
        vec![
            GuiRowActionId::Play,
            GuiRowActionId::Enqueue,
            GuiRowActionId::Shuffle
        ],
        "a season's own controls act on the season"
    );
    let leaves = &list.rows[1];
    assert_eq!(leaves.role, GuiRowRole::Leaf);
    assert_eq!(leaves.key.as_str(), "ep-1");
    assert_eq!(leaves.cells.title, "Pilot");
    assert_eq!(
        leaves.play,
        Some(GuiHomeRowStateFrame::from(&MediaSemanticState::Played)),
        "the leaf carries the episode's play state"
    );
    assert_eq!(
        list.rows[2]
            .cells
            .trailing
            .as_ref()
            .map(|value| value.text.as_str()),
        Some("20:00"),
        "the leaf's trailing value is the episode's runtime"
    );
    assert!(
        !sections_landed,
        "a season whose list has not landed leaves the body unlanded"
    );
    assert_eq!(
        *section_seed, None,
        "a body no tree season press addressed carries no seed"
    );
    assert!(
        list.header.choices.is_empty(),
        "the body carries no season dropdown"
    );
}

/// A stale selection leaves no Hero (design D2, D12): a stored id the series
/// list no longer carries selects no row, so the Hero never names a row the
/// frame did not paint.
#[test]
fn a_stale_selection_leaves_no_hero() {
    let _guard = TestStateDirGuard::new();
    let mut app = shows_app(vec![
        series_item("series-a", "Alfred", "Alfred"),
        series_item("series-b", "Bridgerton", "Bridgerton"),
    ]);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.tv_shows
            .entry(0)
            .or_default()
            .series_id
            .set("series-gone".into());
    });

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    assert_eq!(
        projection.selected, None,
        "the stale selection selects no row"
    );
    assert!(projection.hero.is_none(), "the Hero is hidden with it");
}

/// The Hero's art box follows the fetched image's own pixels, not only the
/// policy's declared arm (design D5's painted-shape rule, which the TUI's
/// `HeroArtwork::painted_shape` re-arms on). A series declares the portrait
/// arm, and when its Primary image is a landscape still the box must take the
/// image's arm: otherwise the Hero paints a landscape still inside a 3:4 box,
/// which is the GUI/TUI divergence this guards.
#[test]
fn the_series_heroes_art_box_follows_the_fetched_images_own_aspect() {
    let _guard = TestStateDirGuard::new();
    let mut first = series_item("series-a", "Alfred", "Alfred");
    first.image_tags.thumb = "tag".into();
    let mut app = shows_app(vec![first]);
    crate::gui_core::test_support::gui_tv_select_series(&mut app, 0, "series-a");
    let still = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        450,
        300,
        image::Rgba([20, 40, 60, 255]),
    ));
    app.insert_cached_image_for_test(
        &mbv_images::series_image_cache_key("series-a", &["Primary"]),
        mbv_images::CachedImage {
            source: Some(mbv_client_core::test_source(&still)),
            img: Some(still),
            cover_box: None,
            applied_logo_key: None,
        },
    );

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    let hero = projection.hero.expect("the series Hero paints");
    assert!(hero.art.is_some(), "the seeded image is the Hero's art");
    assert_eq!(
        hero.art_shape,
        crate::gui_core::gui_library::GuiArtShape::Landscape,
        "the box follows the fetched still's 3:2 pixels, not the declared portrait arm"
    );
}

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

/// One pill's text of `facts`, in paint order.
fn pill_texts(facts: &GuiHeroFacts) -> Vec<String> {
    facts
        .pills
        .iter()
        .map(|pill| pill.segments.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

/// One row of `facts` as `(label, text)`, in paint order.
fn row_texts(facts: &GuiHeroFacts) -> Vec<(GuiHeroFactLabel, String)> {
    facts
        .rows
        .iter()
        .map(|row| {
            (
                row.label,
                row.value.iter().map(|s| s.text.as_str()).collect(),
            )
        })
        .collect()
}

/// The playing episode rides the Shows projection (gui-hero-design-polish
/// design D6): an Emby episode at the displayed playhead names its id, and
/// another Emby item or an idle playhead names none.
#[rstest]
#[case::an_active_episode("Episode", true, Some("ep-1"))]
#[case::an_active_music_track("Audio", true, None)]
#[case::an_idle_episode("Episode", false, None)]
fn the_playing_episode_rides_the_shows_projection(
    #[case] item_type: &str,
    #[case] active: bool,
    #[case] expected: Option<&str>,
) {
    let mut app = empty_shows_app();
    let mut item = make_item("Pilot", item_type);
    item.id = "ep-1".into();
    app.adopt_playing_queue_items_with_active_for_test(
        vec![mbv_queue::QueueItem::Emby(Box::new(item))],
        0,
        0,
    );
    app.edit_player_status_for_test(|status| {
        status.active = active;
        status.current_idx = 0;
    });

    let projection = crate::gui_core::test_support::gui_shows_projection(&mut app, 0);

    assert_eq!(projection.playing_episode_id.as_deref(), expected);
}
