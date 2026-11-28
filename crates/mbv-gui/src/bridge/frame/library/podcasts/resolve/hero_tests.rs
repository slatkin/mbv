//! Tests of the Podcasts Hero's act resolution (`gui-component-architecture`
//! design D7, task 3.6): one case per act the Hero accepts, each asserting the
//! command the Hero's own controls send today, and the explicit no-op of the
//! acts it carries no control for.

use rstest::rstest;

use crate::bridge::frame::hero::{GuiHeroActionId, GuiHeroFactsFrame};
use crate::bridge::frame::library::{GuiArtShapeFrame, GuiPodcastsHeroFrame};
use crate::bridge::library::GuiLibraryCommand;

use super::*;

/// The Podcasts list the resolver tests address: library 6.
fn podcasts_list() -> GuiPodcastsList {
    GuiPodcastsList {
        lib_idx: 6,
        collections: crate::gui_core::GuiCollections::new(
            crate::gui_core::GuiCollectionTarget::Podcasts(6),
            &crate::gui_core::GuiCollectionSet::All,
            crate::gui_core::GuiCollectionNoun::Shows,
            std::iter::empty::<(&str, &str)>(),
        ),
        loading: false,
        failed: false,
        rows: Vec::new(),
        sort: None,
    }
}

/// The episode Hero frame the tests address.
fn hero() -> GuiPodcastsHeroFrame {
    GuiPodcastsHeroFrame {
        title: "Episode".to_owned(),
        parent: Some("The Show".to_owned()),
        facts: GuiHeroFactsFrame {
            pills: Vec::new(),
            rows: Vec::new(),
        },
        overview: None,
        art_shape: GuiArtShapeFrame::Square,
        art: None,
    }
}

/// The carried detail over `hero`, with `ep-1` selected.
fn detail(hero: GuiPodcastsHeroFrame) -> GuiPodcastsDetail {
    GuiPodcastsDetail {
        selected: Some("ep-1".to_owned()),
        hero: Some(hero),
    }
}

/// The Hero's Play and Enqueue run the selected episode's commands.
#[rstest]
#[case::play(
    GuiHeroActionId::new("play"),
    GuiLibraryCommand::PodcastsPlay {
        lib_idx: 6,
        item_id: "ep-1".to_owned(),
    }
)]
#[case::enqueue(
    GuiHeroActionId::new("enqueue"),
    GuiLibraryCommand::PodcastsQueue {
        lib_idx: 6,
        item_id: "ep-1".to_owned(),
    }
)]
fn a_hero_action_runs_the_selected_episodes_command(
    #[case] id: GuiHeroActionId,
    #[case] expected: GuiLibraryCommand,
) {
    let command = resolve_hero(&podcasts_list(), &detail(hero()), &GuiHeroAct::Action(id));

    assert_eq!(command, Some(expected));
}

/// An action id the Hero paints no control for runs nothing.
#[test]
fn an_unknown_hero_action_sends_no_command() {
    let command = resolve_hero(
        &podcasts_list(),
        &detail(hero()),
        &GuiHeroAct::Action(GuiHeroActionId::new("shuffle")),
    );

    assert_eq!(command, None);
}

/// A detail carrying no Hero, and one carrying no selected episode, paint no
/// control, so their action runs nothing.
#[rstest]
#[case::no_hero(GuiPodcastsDetail {
    selected: Some("ep-1".to_owned()),
    hero: None,
})]
#[case::no_selection(GuiPodcastsDetail {
    selected: None,
    hero: Some(hero()),
})]
fn a_detail_with_no_hero_or_no_selection_sends_no_action(#[case] detail: GuiPodcastsDetail) {
    let command = resolve_hero(
        &podcasts_list(),
        &detail,
        &GuiHeroAct::Action(GuiHeroActionId::new("play")),
    );

    assert_eq!(command, None);
}

/// The episode Hero paints no favourite heart, so the toggle runs nothing.
#[rstest]
#[case::favourite(true)]
#[case::unfavourite(false)]
fn the_episode_hero_paints_no_heart(#[case] favourite: bool) {
    let command = resolve_hero(
        &podcasts_list(),
        &detail(hero()),
        &GuiHeroAct::SetFavourite(favourite),
    );

    assert_eq!(command, None);
}

/// Podcasts' Hero paints no body band, so a body act runs nothing.
#[test]
fn a_body_act_runs_nothing() {
    let command = resolve_hero(
        &podcasts_list(),
        &detail(hero()),
        &GuiHeroAct::Body(GuiListAct::Activate(GuiRowKey::new("ep-1"))),
    );

    assert_eq!(command, None);
}
