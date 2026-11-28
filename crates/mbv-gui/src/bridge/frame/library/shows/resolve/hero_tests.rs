//! Tests of the Shows Hero's act resolution (`gui-component-architecture`
//! design D7, task 3.6): one case per act the Hero accepts, each asserting the
//! command the Hero's own controls, its heart, and its episode body send today,
//! and the explicit no-op of the acts it carries no control for.

use rstest::rstest;

use crate::bridge::frame::hero::{GuiHeroActionId, GuiHeroFactsFrame};
use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiShowsHeroFrame, GuiShowsSeasonPillFrame, GuiShowsWorkspaceFrame,
};
use crate::bridge::frame::list::{
    GuiChoiceId, GuiChoiceKey, GuiHomeRowStateFrame, GuiRowActionId, GuiRowKey,
};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::{GuiHeroHeart, GuiListSort};

use super::*;

/// The Shows list the resolver tests address: library 2, the All view.
fn shows_list() -> GuiShowsList {
    GuiShowsList {
        lib_idx: 2,
        view: GuiLibraryView::All,
        loading: false,
        series: Vec::new(),
        upcoming_failed: false,
        rows: Vec::new(),
        sort: None,
        favourites: None,
    }
}

/// One episode row's frame over `id`.
fn episode(id: &str) -> GuiShowsEpisodeRowFrame {
    GuiShowsEpisodeRowFrame {
        episode_id: id.to_owned(),
        number: 1,
        name: id.to_owned(),
        duration: "45:00".to_owned(),
        state: GuiHomeRowStateFrame::Ordinary,
    }
}

/// The series Hero's episode Workspace: one season, selected, holding one
/// episode.
fn workspace() -> GuiShowsWorkspaceFrame {
    GuiShowsWorkspaceFrame {
        seasons: vec![GuiShowsSeasonPillFrame {
            season_id: "sea-1".to_owned(),
            name: "Season 1".to_owned(),
            selected: true,
        }],
        selected_season: Some("sea-1".to_owned()),
        episodes: vec![episode("ep-1")],
    }
}

/// One Hero frame over `workspace` and `heart`.
fn hero(
    workspace: Option<GuiShowsWorkspaceFrame>,
    heart: Option<GuiHeroHeart>,
) -> GuiShowsHeroFrame {
    GuiShowsHeroFrame {
        title: "Season 1".to_owned(),
        parent: Some("Lighthouse".to_owned()),
        facts: GuiHeroFactsFrame {
            pills: Vec::new(),
            rows: Vec::new(),
        },
        overview: None,
        art_shape: GuiArtShapeFrame::Landscape,
        art: None,
        workspace,
        heart,
    }
}

/// The carried detail over `hero`, with the series selected.
fn detail(hero: GuiShowsHeroFrame) -> GuiShowsDetail {
    GuiShowsDetail {
        workspace_loading: false,
        selected: Some("ser-1".to_owned()),
        hero: Some(hero),
        playing_episode_id: None,
    }
}

/// The series detail the body tests address.
fn series_detail() -> GuiShowsDetail {
    detail(hero(Some(workspace()), None))
}

/// The Hero's Play and Enqueue act on the selected season while the series Hero
/// paints its body, and on the selected row on an episode Hero.
#[rstest]
#[case::play_season(
    GuiHeroActionId::new("play"),
    GuiLibraryCommand::ShowsPlay {
        lib_idx: 2,
        item_id: "sea-1".to_owned(),
    }
)]
#[case::enqueue_season(
    GuiHeroActionId::new("enqueue"),
    GuiLibraryCommand::ShowsQueue {
        lib_idx: 2,
        item_id: "sea-1".to_owned(),
    }
)]
fn a_series_hero_action_runs_the_seasons_command(
    #[case] id: GuiHeroActionId,
    #[case] expected: GuiLibraryCommand,
) {
    let command = resolve_hero(&shows_list(), &series_detail(), &GuiHeroAct::Action(id));

    assert_eq!(command, Some(expected));
}

/// An episode Hero's Play acts on the selected episode.
#[test]
fn an_episode_hero_action_runs_the_rows_command() {
    let detail = detail(hero(None, None));

    let command = resolve_hero(
        &shows_list(),
        &detail,
        &GuiHeroAct::Action(GuiHeroActionId::new("play")),
    );

    assert_eq!(
        command,
        Some(GuiLibraryCommand::ShowsPlay {
            lib_idx: 2,
            item_id: "ser-1".to_owned(),
        })
    );
}

/// An action id the Hero paints no control for runs nothing.
#[test]
fn an_unknown_hero_action_sends_no_command() {
    let command = resolve_hero(
        &shows_list(),
        &series_detail(),
        &GuiHeroAct::Action(GuiHeroActionId::new("shuffle")),
    );

    assert_eq!(command, None);
}

/// The heart's press carries the state the act names, and an item that supports
/// no favourite paints no heart, so its toggle runs nothing.
#[rstest]
#[case::favourite(true)]
#[case::unfavourite(false)]
fn the_heart_flips_the_items_favourite(#[case] favourite: bool) {
    let heart = GuiHeroHeart {
        item_id: "ser-1".to_owned(),
        favourite: !favourite,
    };

    let command = resolve_hero(
        &shows_list(),
        &detail(hero(None, Some(heart))),
        &GuiHeroAct::SetFavourite(favourite),
    );

    assert_eq!(
        command,
        Some(GuiLibraryCommand::SetFavourite {
            item_id: "ser-1".to_owned(),
            favourite,
        })
    );
}

/// A Hero whose item supports no favourite carries no heart, so its toggle runs
/// nothing.
#[test]
fn a_hero_with_no_heart_sends_no_favourite() {
    let command = resolve_hero(
        &shows_list(),
        &series_detail(),
        &GuiHeroAct::SetFavourite(true),
    );

    assert_eq!(command, None);
}

/// The body's double-click plays the episode the row names, and a key the
/// carried workspace no longer holds names no episode.
#[rstest]
#[case::episode(
    GuiRowKey::new("ep-1"),
    Some(GuiLibraryCommand::ShowsPlay {
        lib_idx: 2,
        item_id: "ep-1".to_owned(),
    })
)]
#[case::stale_key(GuiRowKey::new("gone"), None)]
fn a_body_activate_plays_the_episode(
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve_hero(
        &shows_list(),
        &series_detail(),
        &GuiHeroAct::Body(GuiListAct::Activate(key)),
    );

    assert_eq!(command, expected);
}

/// A body hover control runs the episode's own commands: Play plays it, Enqueue
/// appends it, and an episode is no collection, so it offers no Shuffle and no
/// Delete.
#[rstest]
#[case::play(
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::ShowsPlay {
        lib_idx: 2,
        item_id: "ep-1".to_owned(),
    })
)]
#[case::enqueue(
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::ShowsQueue {
        lib_idx: 2,
        item_id: "ep-1".to_owned(),
    })
)]
#[case::shuffle(GuiRowActionId::Shuffle, None)]
#[case::delete(GuiRowActionId::Delete, None)]
fn a_body_row_action_runs_the_episodes_control(
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve_hero(
        &shows_list(),
        &series_detail(),
        &GuiHeroAct::Body(GuiListAct::RowAction(GuiRowKey::new("ep-1"), action)),
    );

    assert_eq!(command, expected);
}

/// The body's season dropdown sends the select-season command its entry names,
/// and a choice id the body paints no dropdown for or a key naming no season
/// runs nothing.
#[rstest]
#[case::season(
    GuiChoiceId::new("seasons"),
    GuiChoiceKey::new("sea-1"),
    Some(GuiLibraryCommand::ShowsSelectSeason {
        lib_idx: 2,
        season_id: "sea-1".to_owned(),
    })
)]
#[case::unknown_season(GuiChoiceId::new("seasons"), GuiChoiceKey::new("sea-9"), None)]
#[case::unknown_control(GuiChoiceId::new("view"), GuiChoiceKey::new("sea-1"), None)]
fn a_body_choice_runs_the_season_select(
    #[case] id: GuiChoiceId,
    #[case] key: GuiChoiceKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve_hero(
        &shows_list(),
        &series_detail(),
        &GuiHeroAct::Body(GuiListAct::Choose(id, key)),
    );

    assert_eq!(command, expected);
}

/// The acts the episode body carries no control for run nothing: a press
/// selects nothing, the body paints no row menu, no header control, no open
/// control, and no rename draft, and its rows-in-view report belongs to LIST
/// BASE.
#[rstest]
#[case::press(GuiListAct::Press(GuiRowKey::new("ep-1")))]
#[case::menu(GuiListAct::Menu(GuiRowKey::new("ep-1")))]
#[case::header_refresh(GuiListAct::Header(GuiListHeaderAct::Refresh))]
#[case::header_sort(GuiListAct::Header(GuiListHeaderAct::Sort(GuiListSort::Title)))]
#[case::toggle(GuiListAct::Toggle(GuiRowKey::new("ep-1"), true))]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("ep-1"), "New".to_owned()))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("ep-1")]))]
fn a_body_act_the_workspace_carries_no_control_for_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve_hero(&shows_list(), &series_detail(), &GuiHeroAct::Body(act));

    assert_eq!(command, None);
}
