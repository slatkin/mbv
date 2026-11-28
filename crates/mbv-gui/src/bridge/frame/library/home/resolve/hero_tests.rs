//! Tests of the Home Hero's act resolution (`gui-component-architecture`
//! design D7, task 3.6): one case per act the Hero accepts, each asserting the
//! command the Hero's own controls and its heart send today, and the explicit
//! no-op of the acts it carries no control for.

use rstest::rstest;

use crate::bridge::frame::hero::{GuiHeroActionId, GuiHeroFactsFrame};
use crate::bridge::frame::library::{GuiArtShapeFrame, GuiHomeHeroFrame};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::GuiHeroHeart;

use super::*;

/// The Home Hero frame the tests address, over `heart`.
fn hero(heart: Option<GuiHeroHeart>) -> GuiHomeHeroFrame {
    GuiHomeHeroFrame {
        title: "Episode".to_owned(),
        parent: Some("Lighthouse".to_owned()),
        facts: GuiHeroFactsFrame {
            pills: Vec::new(),
            rows: Vec::new(),
        },
        overview: None,
        art_shape: GuiArtShapeFrame::Landscape,
        art: None,
        cast: Vec::new(),
        heart,
    }
}

/// The carried detail over `hero`, with the continue-watching row selected.
fn detail(hero: GuiHomeHeroFrame) -> GuiHomeDetail {
    GuiHomeDetail {
        selected: Some(GuiHomeRowIdFrame::Continue("it-1".to_owned())),
        hero: Some(hero),
    }
}

/// The Hero's Play and Enqueue run the selected row's commands.
#[rstest]
#[case::play(
    GuiHeroActionId::new("play"),
    GuiLibraryCommand::HomePlay {
        row: GuiHomeRowId::Continue("it-1".to_owned()),
    }
)]
#[case::enqueue(
    GuiHeroActionId::new("enqueue"),
    GuiLibraryCommand::HomeQueue {
        row: GuiHomeRowId::Continue("it-1".to_owned()),
    }
)]
fn a_hero_action_runs_the_selected_rows_command(
    #[case] id: GuiHeroActionId,
    #[case] expected: GuiLibraryCommand,
) {
    let command = resolve_hero(&detail(hero(None)), &GuiHeroAct::Action(id));

    assert_eq!(command, Some(expected));
}

/// An action id the Hero paints no control for runs nothing.
#[test]
fn an_unknown_hero_action_sends_no_command() {
    let command = resolve_hero(
        &detail(hero(None)),
        &GuiHeroAct::Action(GuiHeroActionId::new("shuffle")),
    );

    assert_eq!(command, None);
}

/// A detail carrying no Hero, and one carrying no selected row, paint no control,
/// so their action runs nothing.
#[rstest]
#[case::no_hero(GuiHomeDetail {
    selected: Some(GuiHomeRowIdFrame::Continue("it-1".to_owned())),
    hero: None,
})]
#[case::no_selection(GuiHomeDetail {
    selected: None,
    hero: Some(hero(None)),
})]
fn a_detail_with_no_hero_or_no_selection_sends_no_action(#[case] detail: GuiHomeDetail) {
    let command = resolve_hero(&detail, &GuiHeroAct::Action(GuiHeroActionId::new("play")));

    assert_eq!(command, None);
}

/// The heart's press carries the state the act names, and an item that supports
/// no favourite paints no heart, so its toggle runs nothing.
#[rstest]
#[case::favourite(true)]
#[case::unfavourite(false)]
fn the_heart_flips_the_items_favourite(#[case] favourite: bool) {
    let heart = GuiHeroHeart {
        item_id: "it-1".to_owned(),
        favourite: !favourite,
    };

    let command = resolve_hero(
        &detail(hero(Some(heart))),
        &GuiHeroAct::SetFavourite(favourite),
    );

    assert_eq!(
        command,
        Some(GuiLibraryCommand::SetFavourite {
            item_id: "it-1".to_owned(),
            favourite,
        })
    );
}

/// A Hero whose item supports no favourite carries no heart, so its toggle runs
/// nothing.
#[test]
fn a_hero_with_no_heart_sends_no_favourite() {
    let command = resolve_hero(&detail(hero(None)), &GuiHeroAct::SetFavourite(true));

    assert_eq!(command, None);
}

/// Home's Hero paints no body band, so a body act runs nothing.
#[test]
fn a_body_act_runs_nothing() {
    let command = resolve_hero(
        &detail(hero(None)),
        &GuiHeroAct::Body(GuiListAct::Activate(GuiRowKey::new("it-1"))),
    );

    assert_eq!(command, None);
}
