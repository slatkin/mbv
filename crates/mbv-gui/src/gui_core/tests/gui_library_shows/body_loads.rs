//! The series Hero body's loads (change `shows-hero-season-sections`, the
//! requirement "The series Hero body loads every season's episodes"): a season
//! whose episodes have not landed paints its header with no row, and no load
//! notice covers the sections that already landed.
//! The fixtures seed a stub `App` alone, so no Service, worker, or mock
//! transport runs.

use super::*;
use crate::bridge::frame::hero::GuiSectionRowsFrame;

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
