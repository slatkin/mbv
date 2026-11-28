//! Tests of the Favourites Hero's act resolution (`gui-component-architecture`
//! design D7, task 3.6): one case per act the Hero accepts, each asserting the
//! command the Hero's own controls and its heart send today, and the explicit
//! no-op of the acts it carries no control for.

use rstest::rstest;

use crate::bridge::frame::hero::{GuiHeroActionId, GuiHeroFactsFrame};
use crate::bridge::frame::library::{GuiArtShapeFrame, GuiEmbyHeroFrame};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::GuiHeroHeart;

use super::*;

/// The Favourites Hero frame the tests address, over `heart`.
fn hero(heart: Option<GuiHeroHeart>) -> GuiEmbyHeroFrame {
    GuiEmbyHeroFrame {
        title: "Lighthouse".to_owned(),
        facts: GuiHeroFactsFrame {
            pills: Vec::new(),
            rows: Vec::new(),
        },
        overview: None,
        art_shape: GuiArtShapeFrame::Portrait,
        art: None,
        cast: Vec::new(),
        heart,
    }
}

/// The carried list over `hero`, with `mov-1` selected.
fn list(hero: GuiEmbyHeroFrame) -> GuiFavouritesList {
    GuiFavouritesList {
        loading: false,
        rows: Vec::new(),
        selected: Some("mov-1".to_owned()),
        hero: Some(hero),
    }
}

/// The Hero's Play and Enqueue run the shared item commands over the list's pick.
#[rstest]
#[case::play(
    GuiHeroActionId::new("play"),
    GuiLibraryCommand::Play {
        item_id: "mov-1".to_owned(),
    }
)]
#[case::enqueue(
    GuiHeroActionId::new("enqueue"),
    GuiLibraryCommand::AddToQueue {
        item_id: "mov-1".to_owned(),
    }
)]
fn a_hero_action_runs_the_selected_rows_command(
    #[case] id: GuiHeroActionId,
    #[case] expected: GuiLibraryCommand,
) {
    let command = resolve_hero(&list(hero(None)), &GuiHeroAct::Action(id));

    assert_eq!(command, Some(expected));
}

/// An action id the Hero paints no control for runs nothing.
#[test]
fn an_unknown_hero_action_sends_no_command() {
    let command = resolve_hero(
        &list(hero(None)),
        &GuiHeroAct::Action(GuiHeroActionId::new("shuffle")),
    );

    assert_eq!(command, None);
}

/// A list carrying no Hero, and one carrying no selected row, paint no control,
/// so their action runs nothing.
#[rstest]
#[case::no_hero(GuiFavouritesList {
    loading: false,
    rows: Vec::new(),
    selected: Some("mov-1".to_owned()),
    hero: None,
})]
#[case::no_selection(GuiFavouritesList {
    loading: false,
    rows: Vec::new(),
    selected: None,
    hero: Some(hero(None)),
})]
fn a_list_with_no_hero_or_no_selection_sends_no_action(#[case] list: GuiFavouritesList) {
    let command = resolve_hero(&list, &GuiHeroAct::Action(GuiHeroActionId::new("play")));

    assert_eq!(command, None);
}

/// The heart's press carries the state the act names, and an item that supports
/// no favourite paints no heart, so its toggle runs nothing.
#[rstest]
#[case::favourite(true)]
#[case::unfavourite(false)]
fn the_heart_flips_the_items_favourite(#[case] favourite: bool) {
    let heart = GuiHeroHeart {
        item_id: "mov-1".to_owned(),
        favourite: !favourite,
    };

    let command = resolve_hero(
        &list(hero(Some(heart))),
        &GuiHeroAct::SetFavourite(favourite),
    );

    assert_eq!(
        command,
        Some(GuiLibraryCommand::SetFavourite {
            item_id: "mov-1".to_owned(),
            favourite,
        })
    );
}

/// A Hero whose item supports no favourite carries no heart, so its toggle runs
/// nothing.
#[test]
fn a_hero_with_no_heart_sends_no_favourite() {
    let command = resolve_hero(&list(hero(None)), &GuiHeroAct::SetFavourite(true));

    assert_eq!(command, None);
}

/// The Favourites Hero paints no body band, so a body act runs nothing.
#[test]
fn a_body_act_runs_nothing() {
    let command = resolve_hero(
        &list(hero(None)),
        &GuiHeroAct::Body(GuiListAct::Activate(GuiRowKey::new("mov-1"))),
    );

    assert_eq!(command, None);
}
