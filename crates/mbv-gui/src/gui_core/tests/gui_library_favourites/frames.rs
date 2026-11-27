//! Tests of the Favourites view's neutral frames (`gui-component-architecture`
//! design D6 and D5, task 2.6): the favourites rows become one flat
//! `GuiListFrame` with the plain library's own row mapping — the shared Emby
//! play state included — and the picked row becomes one `GuiHeroFrame` with no
//! body band. The tests read the frames the projection mints from `App` data,
//! so they guard the mapping and not a hand-built frame.

use super::*;
use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::library::GuiDestinationList;
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFrame, GuiListId, GuiListRowFrame, GuiRowRole,
};

/// The favourites list's neutral frame over `app`'s projection, as the neutral
/// section carries it: the library's own index and the destination its view
/// dropdown names.
fn favourites_list_frame(app: &mut App) -> GuiListFrame {
    favourites_list(app).list_frame(0, GuiDestinationKind::Shows { lib_idx: 0 })
}

/// The carried favourites list part over `app`'s projection.
fn favourites_list(app: &mut App) -> crate::bridge::frame::library::GuiFavouritesList {
    let projection = gui_shows_projection(app, 0);
    crate::bridge::frame::library::GuiFavouritesList::from_projection(
        projection
            .favourites
            .as_ref()
            .expect("the view carries the list"),
    )
}

/// The picked row's neutral Hero frame over `app`'s projection.
fn favourites_hero_frame(app: &mut App) -> crate::bridge::frame::hero::GuiHeroFrame {
    favourites_list(app)
        .hero_frame()
        .expect("the picked row has a Hero")
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// The favourites rows (design D6): flat leaves keyed by their stable Service
/// ids, in the list's own collections-first order, each carrying the shared
/// Emby play state. The list paints no rail, and its header marks the view
/// dropdown at Favourites.
#[test]
fn the_favourites_rows_carry_their_play_state() {
    let _guard = TestStateDirGuard::new();
    let mut watched = typed_item("series-z", "Zulu", "Series");
    watched.played = true;
    let mut app = favourites_app(vec![typed_item("ep-a", "Alpha", "Episode"), watched]);

    let frame = favourites_list_frame(&mut app);

    assert_eq!(frame.id, GuiListId::new("favourites:0"));
    assert!(frame.letters.is_none(), "the list paints no rail");
    assert!(frame.notice.is_none(), "a landed list paints no line");
    let keys: Vec<&str> = frame.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["series-z", "ep-a"], "the collection leads the media");
    let series = row(&frame, "series-z");
    assert_eq!(series.role, GuiRowRole::Leaf);
    assert_eq!(series.cells.title, "Zulu");
    assert_eq!(
        series.play,
        Some(GuiHomeRowStateFrame::Played),
        "the favourite row carries the shared Emby play state"
    );
}

/// The Favourites Hero (design D5): the picked row's Hero with its facts and
/// the Play and Enqueue actions, and no body band.
#[test]
fn the_favourites_hero_paints_no_body_band() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(vec![typed_item("series-z", "Zulu", "Series")]);

    let hero = favourites_hero_frame(&mut app);

    assert_eq!(hero.body, GuiHeroBodyFrame::None);
    assert_eq!(hero.header.title, "Zulu");
    assert_eq!(hero.detail.label, "Zulu");
    let actions: Vec<&str> = hero.actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(actions, ["play", "enqueue"]);
}

/// Switching to a Shows Favourites view sends the favourites frames (task
/// 2.12): the Shows list part mints no frame on the view, so the neutral
/// section carries the favourites list and its picked row's Hero.
#[test]
fn switching_to_a_shows_favourites_view_sends_the_favourites_frames() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(vec![typed_item("series-z", "Zulu", "Series")]);

    let (neutral, GuiDestinationList::Shows(list), _) = neutral_library_pass(&mut app) else {
        panic!("the active destination is Shows");
    };
    let favourites = list
        .favourites
        .as_ref()
        .expect("the favourites view carries the list");

    assert_eq!(
        neutral.list,
        favourites.list_frame(0, GuiDestinationKind::Shows { lib_idx: 0 })
    );
    assert_eq!(neutral.hero, favourites.hero_frame());
}
