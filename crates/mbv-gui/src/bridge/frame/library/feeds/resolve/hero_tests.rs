//! Tests of the Feeds Hero's act resolution (`gui-component-architecture`
//! design D7, task 3.6): one case per act the Hero accepts, each asserting the
//! command the Hero's own controls and its entry body send today, and the
//! explicit no-op of the acts it carries no control for.

use rstest::rstest;

use crate::bridge::frame::hero::{GuiHeroActionId, GuiHeroFactsFrame};
use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiFeedsHeroFrame, GuiRowArtFrame, GuiRowMediaKindFrame,
};
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiHomeRowStateFrame, GuiRowActionId};
use crate::bridge::intent::GuiListHeaderAct;
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::{GuiCollectionNoun, GuiCollectionSet, GuiCollectionTarget, GuiCollections};

use super::*;

/// The Feeds list the resolver tests address: All, holding one entry.
fn feeds_list() -> GuiFeedsList {
    GuiFeedsList {
        collections: GuiCollections::new(
            GuiCollectionTarget::Feeds,
            &GuiCollectionSet::All,
            GuiCollectionNoun::Subscriptions,
            std::iter::empty::<(&str, &str)>(),
        ),
        loading: false,
        failed: false,
        platform: None,
        rows: vec![GuiEntryRowFrame {
            id: "url:1/guid-1".to_owned(),
            title: "Entry".to_owned(),
            subtitle: Some("Feed".to_owned()),
            date: None,
            sort_letter: None,
            state: GuiHomeRowStateFrame::Ordinary,
            art: GuiRowArtFrame::NoSource,
            media: GuiRowMediaKindFrame::Audio,
        }],
        sort: None,
    }
}

/// The entry Hero frame the tests address.
fn hero() -> GuiFeedsHeroFrame {
    GuiFeedsHeroFrame {
        title: "Entry".to_owned(),
        parent: Some("Feed".to_owned()),
        facts: GuiHeroFactsFrame {
            pills: Vec::new(),
            rows: Vec::new(),
        },
        art_shape: GuiArtShapeFrame::Landscape,
    }
}

/// The carried detail over `hero`, with the entry selected.
fn detail(hero: GuiFeedsHeroFrame) -> GuiFeedsDetail {
    GuiFeedsDetail {
        selected: Some("url:1/guid-1".to_owned()),
        hero: Some(hero),
        playing_entry_id: None,
    }
}

/// The Hero's Play and Enqueue run the selected entry's commands.
#[rstest]
#[case::play(
    GuiHeroActionId::new("play"),
    GuiLibraryCommand::FeedsPlay {
        item_id: "url:1/guid-1".to_owned(),
    }
)]
#[case::enqueue(
    GuiHeroActionId::new("enqueue"),
    GuiLibraryCommand::FeedsQueue {
        item_id: "url:1/guid-1".to_owned(),
    }
)]
fn a_hero_action_runs_the_selected_entries_command(
    #[case] id: GuiHeroActionId,
    #[case] expected: GuiLibraryCommand,
) {
    let command = resolve_hero(&feeds_list(), &detail(hero()), &GuiHeroAct::Action(id));

    assert_eq!(command, Some(expected));
}

/// An action id the Hero paints no control for runs nothing.
#[test]
fn an_unknown_hero_action_sends_no_command() {
    let command = resolve_hero(
        &feeds_list(),
        &detail(hero()),
        &GuiHeroAct::Action(GuiHeroActionId::new("shuffle")),
    );

    assert_eq!(command, None);
}

/// A detail carrying no Hero, and one carrying no selected entry, paint no
/// control, so their action runs nothing.
#[rstest]
#[case::no_hero(GuiFeedsDetail {
    selected: Some("url:1/guid-1".to_owned()),
    hero: None,
    playing_entry_id: None,
})]
#[case::no_selection(GuiFeedsDetail {
    selected: None,
    hero: Some(hero()),
    playing_entry_id: None,
})]
fn a_detail_with_no_hero_or_no_selection_sends_no_action(#[case] detail: GuiFeedsDetail) {
    let command = resolve_hero(
        &feeds_list(),
        &detail,
        &GuiHeroAct::Action(GuiHeroActionId::new("play")),
    );

    assert_eq!(command, None);
}

/// The entry Hero paints no favourite heart, so the toggle runs nothing.
#[rstest]
#[case::favourite(true)]
#[case::unfavourite(false)]
fn the_entry_hero_paints_no_heart(#[case] favourite: bool) {
    let command = resolve_hero(
        &feeds_list(),
        &detail(hero()),
        &GuiHeroAct::SetFavourite(favourite),
    );

    assert_eq!(command, None);
}

/// The body's press selects the entry the Hero shows, and a key the carried list
/// no longer holds names no entry.
#[rstest]
#[case::entry(
    GuiRowKey::new("url:1/guid-1"),
    Some(GuiLibraryCommand::FeedsSelect {
        row: "url:1/guid-1".to_owned(),
    })
)]
#[case::stale_key(GuiRowKey::new("gone"), None)]
fn a_body_press_selects_the_entry(
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve_hero(
        &feeds_list(),
        &detail(hero()),
        &GuiHeroAct::Body(GuiListAct::Press(key)),
    );

    assert_eq!(command, expected);
}

/// The body's double-click plays the entry it names.
#[test]
fn a_body_activate_plays_the_entry() {
    let command = resolve_hero(
        &feeds_list(),
        &detail(hero()),
        &GuiHeroAct::Body(GuiListAct::Activate(GuiRowKey::new("url:1/guid-1"))),
    );

    assert_eq!(
        command,
        Some(GuiLibraryCommand::FeedsPlay {
            item_id: "url:1/guid-1".to_owned(),
        })
    );
}

/// A body hover control runs the entry's own commands: Play plays it, Enqueue
/// appends it, and an entry is no collection, so it offers no Shuffle and no
/// Delete.
#[rstest]
#[case::play(
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::FeedsPlay {
        item_id: "url:1/guid-1".to_owned(),
    })
)]
#[case::enqueue(
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::FeedsQueue {
        item_id: "url:1/guid-1".to_owned(),
    })
)]
#[case::shuffle(GuiRowActionId::Shuffle, None)]
#[case::delete(GuiRowActionId::Delete, None)]
fn a_body_row_action_runs_the_entries_control(
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve_hero(
        &feeds_list(),
        &detail(hero()),
        &GuiHeroAct::Body(GuiListAct::RowAction(
            GuiRowKey::new("url:1/guid-1"),
            action,
        )),
    );

    assert_eq!(command, expected);
}

/// The acts the entry body carries no control for run nothing: the body paints
/// no row menu, no header control, no open control, no dropdown, and no rename
/// draft, and its rows-in-view report belongs to LIST BASE.
#[rstest]
#[case::menu(GuiListAct::Menu(GuiRowKey::new("url:1/guid-1")))]
#[case::header_refresh(GuiListAct::Header(GuiListHeaderAct::Refresh))]
#[case::toggle(GuiListAct::Toggle(GuiRowKey::new("url:1/guid-1"), true))]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("url:1/guid-1"), "New".to_owned()))]
#[case::choose(GuiListAct::Choose(GuiChoiceId::new("collections"), GuiChoiceKey::new("")))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("url:1/guid-1")]))]
fn a_body_act_the_workspace_carries_no_control_for_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve_hero(&feeds_list(), &detail(hero()), &GuiHeroAct::Body(act));

    assert_eq!(command, None);
}
