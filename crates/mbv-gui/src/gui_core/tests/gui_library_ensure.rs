//! The GUI Library destination driver's contract (gui-one-destination-ensure
//! design D1, D3, tasks 1.2 and 2.2): `App::run_gui_destination_loads` runs
//! one site's three load steps in the shared order — root, then selection,
//! then dependents — and stops at the first step that calls for a load. The
//! site here is a recording one, so the tests prove the order and the stop
//! with no Service, no client, and no fetch.

use std::cell::RefCell;

use super::*;
use crate::gui_core::gui_library::ensure::{
    GuiDestinationLoads, GuiStepOutcome, reanchor_landed_item,
};
use mbv_ui_model::browse::{BrowseResting, ServerRows};

/// One step of a destination load pass, as the recording site saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoadStep {
    Root,
    Selection,
    Dependents,
}

/// A site that records each step it runs, in call order, and reports that
/// `halt_at` called for a load.
#[derive(Debug)]
struct RecordingLoads<'a> {
    steps: &'a RefCell<Vec<LoadStep>>,
    halt_at: Option<LoadStep>,
}

impl RecordingLoads<'_> {
    /// Record `step`, and report the pass ended when it is the halt step.
    fn record(&self, step: LoadStep) -> GuiStepOutcome {
        self.steps.borrow_mut().push(step);
        if self.halt_at == Some(step) {
            GuiStepOutcome::LoadStarted
        } else {
            GuiStepOutcome::Continue
        }
    }
}

impl GuiDestinationLoads for RecordingLoads<'_> {
    fn ensure_root(&self, _app: &mut App, _gui: &mut GuiClientState) -> GuiStepOutcome {
        self.record(LoadStep::Root)
    }

    fn ensure_selection(&self, _app: &mut App, _gui: &mut GuiClientState) -> GuiStepOutcome {
        self.record(LoadStep::Selection)
    }

    fn ensure_dependents(&self, _app: &mut App, _gui: &mut GuiClientState) {
        self.record(LoadStep::Dependents);
    }
}

#[test]
fn driver_runs_root_then_selection_then_dependents() {
    let mut app = make_app_stub();
    let mut gui = GuiClientState::new(false);
    let steps = RefCell::new(Vec::new());
    crate::gui_core::gui_library::ensure::run_gui_destination_loads(
        &mut app,
        &mut gui,
        &RecordingLoads {
            steps: &steps,
            halt_at: None,
        },
    );
    assert_eq!(
        steps.into_inner(),
        vec![LoadStep::Root, LoadStep::Selection, LoadStep::Dependents]
    );
}

/// A step that calls for a load ends the pass (design D3), so the driver never
/// starts a dependent load in the same pass as the load it depends on.
#[test]
fn driver_stops_at_the_step_that_calls_for_a_load() {
    let mut app = make_app_stub();
    let mut gui = GuiClientState::new(false);
    let steps = RefCell::new(Vec::new());
    crate::gui_core::gui_library::ensure::run_gui_destination_loads(
        &mut app,
        &mut gui,
        &RecordingLoads {
            steps: &steps,
            halt_at: Some(LoadStep::Selection),
        },
    );
    assert_eq!(
        steps.into_inner(),
        vec![LoadStep::Root, LoadStep::Selection]
    );
}

/// A browse level over `items`, hanging off `parent_id`.
fn level(parent_id: &str, title: &str, items: Vec<EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: parent_id.to_string(),
        title: title.to_string(),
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
    }
}

/// One Emby row of a landed level.
fn row(id: &str, name: &str, item_type: &str) -> EmbyItem {
    let mut item = make_item(name, item_type);
    item.id = id.to_string();
    item
}

/// A stub `App` whose one library of `collection_type` holds `levels`, its
/// deepest level resting its cursor on `cursor`: the state an item-targeted
/// navigation leaves behind.
fn landed_app(collection_type: &str, mut levels: Vec<BrowseLevel>, cursor: usize) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Library", "CollectionFolder");
    library.id = "lib-land".into();
    library.collection_type = collection_type.into();
    let mut tab = LibraryTab::new(library);
    if let Some(deepest) = levels.last_mut() {
        deepest.set_resting_cursor(cursor);
    }
    tab.nav_stack = levels;
    app.push_library_for_test(tab);
    app
}

/// Contract (user request 2026-11-29): a landing on a TV library re-anchors
/// the GUI's Shows selection to the landed series, so a Home Hero title link
/// lands on the show's row and not on the list's first row.
#[test]
fn a_landed_series_becomes_the_shows_selection() {
    let mut app = landed_app(
        "tvshows",
        vec![level(
            "lib-land",
            "TV",
            vec![
                row("series-a", "A", "Series"),
                row("series-b", "B", "Series"),
            ],
        )],
        1,
    );
    let mut gui = GuiClientState::new(false);

    reanchor_landed_item(&mut app, &mut gui, 0);

    assert_eq!(
        gui.tv_shows
            .get(&0)
            .and_then(|selection| selection.series_id.saved())
            .map(String::as_str),
        Some("series-b")
    );
}

/// Contract (user request 2026-11-29): a landing on a plain Emby library
/// re-anchors its pick to the landed row, so a Home Hero title link lands on
/// the movie's row.
#[test]
fn a_landed_emby_item_becomes_the_library_pick() {
    let mut app = landed_app(
        "movies",
        vec![level(
            "lib-land",
            "Movies",
            vec![row("movie-a", "A", "Movie"), row("movie-b", "B", "Movie")],
        )],
        1,
    );
    let mut gui = GuiClientState::new(false);

    reanchor_landed_item(&mut app, &mut gui, 0);

    assert_eq!(
        gui.emby_libs
            .get(&0)
            .and_then(|selection| selection.picked_row.saved())
            .map(String::as_str),
        Some("movie-b")
    );
}

/// Contract (user request 2026-11-29; change `tree-accordion-library-roots`
/// design D9): a landing on a grouped Music library re-anchors the destination's
/// kept album to the landed album, so a Home Hero title link lands on the
/// album's row.
#[test]
fn a_landed_album_becomes_the_music_pick() {
    let mut app = landed_app(
        "music",
        vec![
            level("lib-land", "Music", vec![row("group-1", "Group", "Folder")]),
            level(
                "group-1",
                "Group",
                vec![
                    row("album-a", "A", "MusicAlbum"),
                    row("album-b", "B", "MusicAlbum"),
                ],
            ),
        ],
        1,
    );
    app.seed_grouped_music_levels_for_test();
    let mut gui = GuiClientState::new(false);

    reanchor_landed_item(&mut app, &mut gui, 0);

    assert_eq!(
        gui.music_kept_albums
            .get(&MusicDestination::emby(0))
            .and_then(|pick| pick.saved())
            .map(String::as_str),
        Some("album-b")
    );
}
