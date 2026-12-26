//! Tests of the Shows destination's neutral list acts (gui-component-architecture
//! design D7, task 13.12): the core resolves an act keyed by a row's stable
//! identity to the command the destination's own press and play paths send, and
//! an Upcoming row — display-only (design D9) — resolves no act at all. The acts
//! the window owns (design D11) resolve to no command. The projection reads the
//! seeded `App` data alone, so no Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiPressMode};
use crate::gui_core::gui_library::GuiGroup;
use mbv_queue::TvContentMode;
use mbv_ui_msg::QueueInsertAt;
use rstest::rstest;

/// The stub's Shows library id.
const TV_LIB: &str = "lib-tv";

/// A series row of the series list, with its sort name.
fn series_item(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Series");
    item.id = id.to_string();
    item.sort_name = name.to_string();
    item
}

/// A stub `App` whose Shows library is the active destination, over `items` as
/// the series list's root level.
fn shows_app(items: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = TV_LIB.into();
    library.collection_type = "tvshows".into();
    let mut tab = LibraryTab::new(library);
    // The library already rests in the All mode its root load settles, so the
    // resolve's own load pass keeps the seeded series list instead of starting
    // a fetch that clears it.
    tab.tv_content_mode = Some(TvContentMode::All);
    tab.nav_stack.push(level(TV_LIB, "Shows", items));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// The All view's fixture: two root series, the first with a cached detail
/// whose one season has loaded its one episode.
fn series_tree_app() -> App {
    let mut app = shows_app(vec![
        series_item("series-a", "Alfred"),
        series_item("series-b", "Bridgerton"),
    ]);
    let mut episode = make_item("Second", "Episode");
    episode.id = "ep-2".into();
    episode.index_number = 2;
    let mut season = make_item("Season 1", "Season");
    season.id = "season-1".into();
    let detail = SeriesDetail {
        seasons: vec![season],
        episodes: [("season-1".to_string(), vec![episode])]
            .into_iter()
            .collect(),
    };
    app.seed_series_detail_for_test("series-a", detail);
    app
}

/// The command the active Shows destination resolves `act` to over `app`.
fn resolved(app: &mut App, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    with_stub_gui(app, |core| core.resolve_library_list(act))
}

/// Contract (design D7, D11): a double-click on an episode leaf plays that
/// episode; a press on an episode leaf selects it, so the tree focuses the leaf
/// and the Hero highlights it; a series press selects the series, whose detail
/// load the select starts; and a series toggle resolves no command, because the
/// open node is window list state and the press's select already starts the
/// load.
#[rstest]
#[case::activate_episode(
    GuiListAct::Activate(GuiRowKey::new("shows-episode:ep-2")),
    Some(GuiLibraryCommand::Row {
        dest: GuiRowDestination::Shows { lib_idx: 0 },
        verb: GuiRowVerb::Play,
        id: "ep-2".to_string(),
    }),
)]
#[case::press_episode_leaf(
    GuiListAct::Press(GuiRowKey::new("shows-episode:ep-2")),
    Some(GuiLibraryCommand::Row {
        dest: GuiRowDestination::Shows { lib_idx: 0 },
        verb: GuiRowVerb::Select,
        id: "shows-episode:ep-2".to_string(),
    }),
)]
#[case::press_series(
    GuiListAct::Press(GuiRowKey::new("shows-series:series-a")),
    Some(GuiLibraryCommand::Row {
        dest: GuiRowDestination::Shows { lib_idx: 0 },
        verb: GuiRowVerb::Select,
        id: "shows-series:series-a".to_string(),
    }),
)]
#[case::toggle_series(
    GuiListAct::Toggle(GuiRowKey::new("shows-series:series-a"), true),
    None
)]
fn shows_all_list_acts_resolve_to_the_commands_their_rows_run(
    #[case] act: GuiListAct,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = series_tree_app();

    assert_eq!(resolved(&mut app, &act), expected);
}

/// One Upcoming premiere of the stub's TV library.
fn premiere(series_id: &str, series_name: &str) -> mbv_emby_model::UpcomingPremiere {
    mbv_emby_model::UpcomingPremiere {
        series_id: mbv_ids::ItemId::new(series_id),
        series_name: series_name.into(),
        season: Some(1),
        episode: Some(2),
        title: "The Episode".into(),
        premiere_date: "2026-11-20T00:00:00.0000000Z".into(),
    }
}

/// A stub `App` whose Shows destination holds one premiere.
fn upcoming_app() -> App {
    let mut app = shows_app(Vec::new());
    app.seed_tv_upcoming_snapshot_for_test(TV_LIB, vec![premiere("series-a", "Show A")]);
    app
}

/// Contract (design D9): an Upcoming row is display-only, so neither a
/// double-click nor the row's play control resolves a command.
#[test]
fn an_upcoming_row_resolves_no_act() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = upcoming_app();
    let id = gui_shows_projection(&mut app, 0).upcoming[0].id.clone();
    let key = format!("shows-upcoming:{id}");

    assert_eq!(
        resolved(&mut app, &GuiListAct::Activate(GuiRowKey::new(key.clone()))),
        None,
        "an Upcoming row's double-click plays nothing"
    );
    assert_eq!(
        resolved(
            &mut app,
            &GuiListAct::RowAction(GuiRowKey::new(key), GuiRowActionId::Play)
        ),
        None,
        "an Upcoming row's play control plays nothing"
    );
}

/// Contract (user request 2026-12-26): a category header's hover control acts
/// on every series under that header, and on no other.
#[test]
fn a_letter_headers_play_covers_its_series() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = shows_app(vec![
        series_item("series-a", "Alpha"),
        series_item("series-b", "Beta"),
        series_item("series-z", "Zulu"),
    ]);
    let header = GuiRowKey::new(GuiShowsSection::new(GuiShowsLetterGroup::of('A')).row_id());

    let command = resolved(
        &mut app,
        &GuiListAct::RowAction(header, GuiRowActionId::Play),
    );

    assert_eq!(
        command,
        Some(GuiLibraryCommand::Group {
            group: GuiGroup::Folders {
                lib_idx: 0,
                ids: vec!["series-a".into(), "series-b".into()],
            },
            verb: GroupVerb::Play,
        })
    );
}

/// Contract (change `shows-hero-season-sections` design D7): a season header's
/// own Play, Enqueue, and Shuffle act on that season's id, the same three the
/// tree's season rows take, while the Hero's own buttons keep acting on the
/// picked series, whose folder paths expand it into every episode.
#[test]
fn a_season_headers_action_targets_that_season() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = series_tree_app();
    crate::gui_core::test_support::gui_tv_select_series(&mut app, 0, "series-a");
    let header = GuiRowKey::new("shows-season:season-1");
    let season_row = |verb| GuiLibraryCommand::Row {
        dest: GuiRowDestination::Shows { lib_idx: 0 },
        verb,
        id: "season-1".to_string(),
    };
    let cases: [(&str, GuiRowActionId, GuiLibraryCommand); 3] = [
        ("play", GuiRowActionId::Play, season_row(GuiRowVerb::Play)),
        (
            "enqueue",
            GuiRowActionId::Enqueue,
            season_row(GuiRowVerb::Queue(QueueInsertAt::Tail)),
        ),
        (
            "shuffle",
            GuiRowActionId::Shuffle,
            GuiLibraryCommand::Shuffle {
                row: GuiLibraryMenuRow::Emby("season-1".into()),
            },
        ),
    ];

    for (control, action, expected) in cases {
        let command = with_stub_gui(&mut app, |core| {
            core.resolve_library_hero(&GuiHeroAct::Body(
                GuiListAct::RowAction(header.clone(), action),
                GuiPressMode::Plain,
            ))
        });
        assert_eq!(
            command,
            Some(expected),
            "a season header's {control} acts on its season"
        );
    }

    let hero_play = with_stub_gui(&mut app, |core| {
        core.resolve_library_hero(&GuiHeroAct::Action(GuiHeroActionId::new("play")))
    });
    assert_eq!(
        hero_play,
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Shows { lib_idx: 0 },
            verb: GuiRowVerb::Play,
            id: "series-a".to_string(),
        }),
        "the Hero's own play still acts on the picked series"
    );
}

/// Contract (change `shows-hero-season-sections` design D7): the Hero's
/// buttons act on the picked series, whose shared folder paths expand it into
/// every episode, so the series Hero's Shuffle shuffles the series itself.
#[test]
fn the_series_heros_shuffle_shuffles_the_series() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = series_tree_app();
    crate::gui_core::test_support::gui_tv_select_series(&mut app, 0, "series-a");

    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_hero(&GuiHeroAct::Action(GuiHeroActionId::new("shuffle")))
    });

    assert_eq!(
        command,
        Some(GuiLibraryCommand::Shuffle {
            row: GuiLibraryMenuRow::Emby("series-a".into()),
        })
    );
}
