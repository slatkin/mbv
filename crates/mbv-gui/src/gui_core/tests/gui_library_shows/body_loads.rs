//! The series Hero body's loads (change `shows-hero-season-sections`, the
//! requirement "The series Hero body loads every season's episodes"): a season
//! whose episodes have not landed paints its header with no row, no load notice
//! covers the sections that already landed, and each season header's own image
//! is requested through the in-view row art path every other list's rows take.
//! The fixtures seed a stub `App` alone, so no Service, worker, or mock
//! transport runs.

use super::*;
use crate::bridge::frame::hero::GuiSectionRowsFrame;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::{GuiHeroAct, GuiListAct};

/// The row keys the painted Hero body's list holds, in paint order.
fn body_row_keys(app: &mut App) -> Vec<GuiRowKey> {
    let GuiHeroBodyFrame::Tracklist { list, .. } = painted_hero(app).body else {
        panic!("a series Hero paints the seasons body");
    };
    list.rows.iter().map(|row| row.key.clone()).collect()
}

/// The season the Shows library's cached detail holds, as the body's own
/// projection reads it.
fn cached_season(app: &App, season_id: &str) -> EmbyItem {
    app.series_detail("series-a")
        .and_then(|detail| {
            detail
                .seasons
                .iter()
                .find(|season| season.id == season_id)
                .cloned()
        })
        .expect("the fixture's detail holds the season")
}

/// The row cache key a season's own image answers to in the Compact layout a
/// tree or a Hero body row requests (design D10). The square flag shapes the
/// rendition alone, so it names no key of its own.
fn season_row_key(season: &EmbyItem) -> String {
    mbv_images::row::emby_row_request(season, false, mbv_images::RowSize::Compact).cache_key
}

/// A stub `App` on the Shows destination whose one series holds one season with
/// an image of its own over one landed episode, whose image cache is enabled,
/// and which runs no Emby client, so a reserved fetch stays visible.
fn tagged_season_app() -> App {
    let mut app = shows_app(vec![series_item("series-a", "Alfred", "Alfred")]);
    app.clear_emby_runtime_for_test();
    app.configure_image_protocol_for_test(Some("kitty".to_owned()), true);
    let mut episode = make_item("Pilot", "Episode");
    episode.id = "ep-1".into();
    let mut season = make_item("Season 1", "Season");
    season.id = "season-1".into();
    season.image_tags.thumb = "season-thumb".into();
    app.seed_series_detail_for_test(
        "series-a",
        SeriesDetail {
            seasons: vec![season],
            episodes: [("season-1".to_string(), vec![episode])]
                .into_iter()
                .collect(),
        },
    );
    app
}

/// Contract (change `shows-hero-season-sections`, the requirement "The series
/// Hero body loads every season's episodes"): a season whose episodes have not
/// landed paints its header and no rows, and no load notice covers the sections
/// that already landed, so the landed season's rows show while another season
/// still loads.
#[test]
fn a_loading_season_paints_no_load_notice_over_the_landed_sections() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let GuiHeroBodyFrame::Tracklist { list, .. } = painted_hero(&mut app).body else {
        panic!("a series Hero paints the seasons body");
    };

    assert!(
        list.notice.is_none(),
        "the body carries no load notice, so none covers a section that landed"
    );
    let keys: Vec<&str> = list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "shows-season:season-1",
            "ep-1",
            "ep-2",
            "shows-season:season-2"
        ],
        "the landed season's rows show beside the season whose list has not landed"
    );
}

/// Contract (change `shows-hero-season-sections` design D2, the requirement
/// "The Shows series Hero body groups the series by season"): a season header
/// paints the season's own image, so the body's in-view report names its season
/// rows — and no episode leaf, which carries no thumb — and the idle pass
/// requests that season's row art through the path every other list's rows take.
#[test]
fn the_hero_bodys_season_row_requests_the_seasons_own_art() {
    let _guard = TestStateDirGuard::new();
    let mut app = tagged_season_app();
    let season = cached_season(&app, "season-1");
    let keys = body_row_keys(&mut app);

    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_hero(&GuiHeroAct::Body(GuiListAct::RowsInView(keys)))
    });

    assert_eq!(
        command,
        Some(GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::ShowsSeasons,
            ids: vec!["shows-season:season-1".to_owned()],
        }),
        "the report names the season header alone, because a leaf carries no thumb"
    );

    apply_gui_library_command(&mut app, command.expect("the report resolves a command"));
    app.backdate_navigation_for_test(Duration::from_secs(1));
    gui_queue_in_view_row_fetches(&mut app);

    assert!(
        app.card_image_loading_for_test(&season_row_key(&season)),
        "the season's own image is requested once navigation is idle"
    );
}

/// Contract (change `shows-hero-season-sections` design D4, D6): a series body
/// states that its sections hold the detailed episode rows, which is the fact
/// the window picks the `Seasons` look from, so a Music body's plain rows keep
/// the `Tracklist` look.
#[test]
fn the_series_body_states_the_detailed_rows_its_seasons_paint() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();

    let GuiHeroBodyFrame::Tracklist { section_rows, .. } = painted_hero(&mut app).body else {
        panic!("a series Hero paints the seasons body");
    };

    assert_eq!(
        section_rows,
        GuiSectionRowsFrame::Detailed,
        "a series body does not state the detailed rows its seasons paint"
    );
}
