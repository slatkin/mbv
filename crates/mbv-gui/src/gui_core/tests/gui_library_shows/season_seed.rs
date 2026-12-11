//! The section seed a tree season press leaves on its series' body (change
//! `shows-hero-season-sections` design D9): the press resolves the destination's
//! own select, and the frame's body carries the pressed season's header key
//! with a press number that rises on each press. The fixtures seed a stub `App`
//! alone, so no Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::hero::GuiSectionSeed;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;

/// Press the Shows tree row `key`: the list act the window sends, resolved by
/// the destination's own resolver and applied through its own dispatch.
fn press_tree_row(app: &mut App, key: &str) {
    let command = with_stub_gui(app, |core| {
        core.resolve_library_list(&GuiListAct::Press(GuiRowKey::new(key)))
    })
    .expect("the row press resolves a command");
    apply_gui_library_command(app, command);
}

/// The section seed the painted Hero's body carries, if it carries one.
fn body_seed(app: &mut App) -> Option<GuiSectionSeed> {
    match painted_hero(app).body {
        GuiHeroBodyFrame::Tracklist { section_seed, .. } => section_seed,
        // A series Hero always paints the seasons body, so these two are the
        // episode Hero's and no body at all.
        GuiHeroBodyFrame::Workspace(_) | GuiHeroBodyFrame::None => None,
    }
}

/// Contract (change `shows-hero-season-sections` design D9): a tree season
/// press opens that season's section on its own series' body and nowhere else.
/// The press stores the pressed season's header key with a press number, and
/// each press raises the number, so the window opens the section once per
/// press. The body of any other series carries no seed, and no build changes or
/// clears the seed its own series carries.
#[test]
fn a_tree_season_press_seeds_only_that_seriess_body() {
    let _guard = TestStateDirGuard::new();
    let mut app = series_tree_app();
    // A second series with a body of its own, so "that series only" has
    // another body to check.
    let mut other = make_item("Season 1", "Season");
    other.id = "season-b".into();
    app.seed_series_detail_for_test(
        "series-b",
        SeriesDetail {
            seasons: vec![other],
            episodes: std::collections::HashMap::new(),
        },
    );

    press_tree_row(&mut app, "shows-season:series-a:season-2");

    assert_eq!(
        body_seed(&mut app),
        Some(GuiSectionSeed {
            key: GuiRowKey::new("shows-season:season-2"),
            press: 1,
        }),
        "the press seeds the pressed season's section on its own series"
    );

    press_tree_row(&mut app, "shows-season:series-a:season-2");

    assert_eq!(
        body_seed(&mut app).map(|seed| seed.press),
        Some(2),
        "a second press of the same season raises the press number"
    );

    press_tree_row(&mut app, "shows-series:series-b");

    assert_eq!(
        body_seed(&mut app),
        None,
        "the seed stays with the series the press addressed"
    );

    press_tree_row(&mut app, "shows-series:series-a");

    assert_eq!(
        body_seed(&mut app),
        Some(GuiSectionSeed {
            key: GuiRowKey::new("shows-season:season-2"),
            press: 2,
        }),
        "no build changed or cleared the seed its own series carries"
    );
}
