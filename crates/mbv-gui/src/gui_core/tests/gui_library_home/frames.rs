//! Tests of the Home destination's neutral frames (`gui-component-architecture`
//! design D6 and D5, task 2.5): the flat list's two sections become one
//! `GuiListFrame` with a row per role it emits — the section headings, the gap
//! between them, and the item rows — and the selected row becomes one
//! `GuiHeroFrame` with no body band. The tests read the frames the projection
//! mints from `App` data, so they guard the mapping and not a hand-built frame.

use super::*;
use crate::bridge::frame::hero::{GuiHeroActionId, GuiHeroBodyFrame};
use crate::bridge::frame::library::{
    GuiDestinationList, GuiHomeDetail, GuiHomeList, GuiLibraryDetail,
};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFrame, GuiListHeadingFrame, GuiListRowFrame, GuiMetaKindFrame,
    GuiMetaSegmentFrame, GuiRowActionId, GuiRowMediaKind, GuiRowRole, GuiRowThumbFrame,
};

/// The Home list's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn home_list_frame(app: &mut App) -> GuiListFrame {
    GuiHomeList::from_projection(&gui_home_projection(app)).list_frame()
}

/// The Home Hero's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn home_hero_frame(app: &mut App) -> crate::bridge::frame::hero::GuiHeroFrame {
    GuiHomeDetail::from_projection(&gui_home_projection(app))
        .hero_frame()
        .expect("the selected row has a Hero")
}

/// The stub `App` both sections populate: one resumable Continue watching
/// movie, then the seeded Recently added rows.
fn two_section_app() -> App {
    let mut app = home_app(vec![continue_item(
        "cw-first",
        "Movie One",
        600 * mbv_emby_model::TICKS_PER_SECOND,
        1200 * mbv_emby_model::TICKS_PER_SECOND,
    )]);
    seed_recently_added(&mut app);
    app
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// A section heading (design D6): a `Heading` row that carries the section's
/// name as its title cell and paints no press. The header names Home in words
/// and the list paints no rail.
#[test]
fn the_home_list_heads_each_section_with_a_heading_row() {
    let _guard = TestStateDirGuard::new();
    let mut app = two_section_app();

    let frame = home_list_frame(&mut app);

    let heading = row(&frame, "home-heading:Continue watching");
    assert_eq!(heading.role, GuiRowRole::Heading);
    assert_eq!(heading.cells.title, "Continue watching");
    assert_eq!(heading.hover_actions.actions, Vec::new());
    assert!(!heading.expandable);
    assert_eq!(
        frame.header.heading,
        GuiListHeadingFrame::Title("Home".to_owned())
    );
    assert!(frame.letters.is_none(), "Home paints no letter rail");
}

/// The gap between the two sections (design D6): a `Spacer` row keyed by the
/// heading it precedes, with no cell, no press, and no art.
#[test]
fn the_home_list_carries_the_section_gap_as_a_spacer_row() {
    let _guard = TestStateDirGuard::new();
    let mut app = two_section_app();

    let frame = home_list_frame(&mut app);

    let spacer = row(&frame, "home-spacer:Recently added");
    assert_eq!(spacer.role, GuiRowRole::Spacer);
    assert_eq!(spacer.cells.title, "");
    assert_eq!(spacer.hover_actions.actions, Vec::new());
    assert!(spacer.art.is_none() && spacer.play.is_none());
}

/// An item row (design D6): a flat leaf keyed by its stable id, carrying the
/// shared row state, its art thumb, and the hover controls its kind offers —
/// and its trailing text typed by its section, the time left on a Continue
/// watching row and the date on a Recently added one.
#[test]
fn the_home_list_rows_carry_their_facts_and_typed_trailing_text() {
    let _guard = TestStateDirGuard::new();
    let mut app = two_section_app();

    let frame = home_list_frame(&mut app);

    let continued = row(&frame, "home-continue:cw-first");
    assert_eq!(continued.role, GuiRowRole::Leaf);
    assert_eq!(continued.depth, 0);
    assert_eq!(continued.cells.title, "Movie One");
    assert_eq!(
        continued.play,
        Some(GuiHomeRowStateFrame::Active { progress: Some(50) })
    );
    assert!(!continued.playing, "the Home list paints no playing row");
    let Some(GuiRowThumbFrame::NoSource(GuiRowMediaKind::Video)) = &continued.art else {
        panic!("an item with no image paints its media kind");
    };
    assert_eq!(
        continued.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
    assert_eq!(
        continued.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "10m left".to_owned(),
            kind: GuiMetaKindFrame::Time,
        })
    );
    let recent = row(&frame, "home-recent:Audiobookshelf:pod-lib:recent-episode");
    assert_eq!(
        recent.cells.trailing.as_ref().map(|text| text.kind),
        Some(GuiMetaKindFrame::Date),
        "a Recently added row keeps its date"
    );
}

/// The Home Hero (design D5): the selected row's Hero with its facts, its art,
/// its cast, and the Play and Enqueue actions, and no body band.
#[test]
fn the_home_hero_paints_no_body_band() {
    let _guard = TestStateDirGuard::new();
    let mut app = two_section_app();

    let hero = home_hero_frame(&mut app);

    assert_eq!(hero.body, GuiHeroBodyFrame::None);
    assert_eq!(hero.header.title, "Movie One");
    assert_eq!(hero.detail.label, "Movie One");
    assert_eq!(hero.detail.name, None, "a movie is its own largest unit");
    let actions: Vec<&str> = hero.actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(actions, ["play", "enqueue"]);
    assert_eq!(hero.actions[0].id, GuiHeroActionId::new("play"));
    let favourite = hero.favourite.expect("a movie supports favourites");
    assert_eq!(favourite.item.as_str(), "cw-first");
    assert!(!favourite.favourite, "the stub item is no favourite");
}

/// Switching to Home sends its list and Hero frames (task 2.12): the neutral
/// Library section carries the list part's flat frame and the detail part's
/// picked-row Hero.
#[test]
fn switching_to_home_sends_its_list_and_hero_frames() {
    let _guard = TestStateDirGuard::new();
    let mut app = two_section_app();

    let (neutral, GuiDestinationList::Home(list), GuiLibraryDetail::Home(detail)) =
        neutral_library_pass(&mut app)
    else {
        panic!("the active destination is Home");
    };

    assert_eq!(neutral.list, list.list_frame());
    assert_eq!(neutral.hero, detail.hero_frame());
}
