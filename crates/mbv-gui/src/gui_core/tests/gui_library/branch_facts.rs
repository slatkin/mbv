//! Tests of the branch rows' facts (`gui-tree-row-roles` design D10, tasks
//! 3.1 to 3.3): an album row subtitles its year and carries its track count
//! and total time once its tracklist lands, and a season row carries its
//! episode count once its episodes land. The fixtures seed a stub `App` alone,
//! so no Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::list::{GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame};
use mbv_queue::TvContentMode;

/// The Shows library's id in the fixture.
const SHOWS_LIB: &str = "lib-tv";

/// The Music list's row for `album_id` of the collection `collection_key` over
/// the stub `App`: the row key carries the collection's prefix
/// (`tree-accordion-library-roots` design D5).
fn album_row_of(app: &mut App, collection_key: &str, album_id: &str) -> GuiListRowFrame {
    let key = format!("collection:{collection_key}/album:{album_id}");
    let section =
        with_stub_gui(app, GuiCore::gui_library_section).expect("the Music section paints");
    section
        .list
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .cloned()
        .expect("the album row paints")
}

/// A stub `App` whose Shows library is active, holding one series whose first
/// season has landed two episodes and whose second season has not.
fn shows_tree_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Shows", "CollectionFolder");
    library.id = SHOWS_LIB.into();
    library.collection_type = "tvshows".into();
    let mut tab = LibraryTab::new(library);
    tab.tv_content_mode = Some(TvContentMode::All);
    let mut series = make_item("Alfred", "Series");
    series.id = "series-a".into();
    series.sort_name = "Alfred".into();
    tab.nav_stack.push(level(SHOWS_LIB, "Shows", vec![series]));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    let mut first = make_item("Pilot", "Episode");
    first.id = "ep-1".into();
    first.index_number = 1;
    let mut second = make_item("Second", "Episode");
    second.id = "ep-2".into();
    second.index_number = 2;
    let mut landed = make_item("Season 1", "Season");
    landed.id = "season-1".into();
    let mut pending = make_item("Season 2", "Season");
    pending.id = "season-2".into();
    pending.child_count = Some(12);
    app.seed_series_detail_for_test(
        "series-a",
        SeriesDetail {
            seasons: vec![landed, pending],
            episodes: [("season-1".to_string(), vec![first, second])]
                .into_iter()
                .collect(),
        },
    );
    app
}

/// The Shows tree's row for `season_id` over the stub `App`.
fn season_row_of(app: &mut App, season_id: &str) -> GuiListRowFrame {
    let key = format!("shows-season:series-a:{season_id}");
    let section =
        with_stub_gui(app, GuiCore::gui_library_section).expect("the Shows section paints");
    section
        .list
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .cloned()
        .expect("the season row paints")
}

/// Contract (task 3.1, design D10): an album row subtitles its year and paints
/// its facts — the track count and total time — only once its tracklist lands.
/// The collection holds two albums, because a one-album artist is flattened into
/// its album and paints no album row (design D9).
#[test]
fn an_album_row_subtitles_its_year_and_facts_wait_for_its_total() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    );
    let before = album_row_of(&mut app, HIPHOP, "alb-ill");
    assert_eq!(before.cells.subtitle.as_deref(), Some("1986"));
    assert_eq!(before.cells.facts, Vec::new(), "no facts before the total");
    assert_eq!(before.cells.trailing, None, "the year left the trail");

    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![
            cached_track("trk-1", "Rhymin & Stealin", 1, 248),
            cached_track("trk-2", "The New Style", 2, 275),
        ],
    );
    let after = album_row_of(&mut app, HIPHOP, "alb-ill");
    assert_eq!(after.cells.subtitle.as_deref(), Some("1986"));
    assert_eq!(
        after.cells.facts,
        [
            GuiMetaSegmentFrame {
                text: "2".to_string(),
                kind: GuiMetaKindFrame::Count,
            },
            GuiMetaSegmentFrame {
                text: " tracks".to_string(),
                kind: GuiMetaKindFrame::Plain,
            },
            GuiMetaSegmentFrame {
                text: "8:43".to_string(),
                kind: GuiMetaKindFrame::Time,
            },
        ]
    );
}

/// Contract (spec "A tree parent row shows its child count"): a season row
/// counts its landed episodes, and before that load the count its listing gave;
/// its subtitle stays empty.
#[test]
fn a_season_row_counts_its_episodes_before_and_after_their_load() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = shows_tree_app();
    let landed = season_row_of(&mut app, "season-1");
    assert_eq!(
        landed.cells.facts,
        [GuiMetaSegmentFrame {
            text: "2 episodes".to_string(),
            kind: GuiMetaKindFrame::Plain,
        }]
    );
    assert_eq!(landed.cells.subtitle, None);
    let pending = season_row_of(&mut app, "season-2");
    assert_eq!(
        pending.cells.facts,
        [GuiMetaSegmentFrame {
            text: "12 episodes".to_string(),
            kind: GuiMetaKindFrame::Plain,
        }],
        "the listing's own count shows before the load"
    );
}

/// Contract (spec "A tree parent row shows its child count"): a series row
/// paints its season count at its trailing end.
#[test]
fn a_series_row_counts_its_seasons() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = shows_tree_app();
    let section =
        with_stub_gui(&mut app, GuiCore::gui_library_section).expect("the Shows section paints");
    let series = section
        .list
        .rows
        .iter()
        .find(|row| row.key.as_str() == "shows-series:series-a")
        .expect("the series row paints");
    assert_eq!(
        series.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "2 seasons".to_string(),
            kind: GuiMetaKindFrame::Count,
        })
    );
}
