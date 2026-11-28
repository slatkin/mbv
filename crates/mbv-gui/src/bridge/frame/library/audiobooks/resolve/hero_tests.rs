//! Tests of the Audiobooks Hero's act resolution (`gui-component-architecture`
//! design D7, task 3.6): one case per act the Hero accepts, each asserting the
//! command the Hero's own controls and its chapter body send today, and the
//! explicit no-op of the acts it carries no control for.

use rstest::rstest;

use crate::bridge::frame::hero::{GuiHeroActionId, GuiHeroFactsFrame};
use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiAudiobooksChapterRowFrame, GuiAudiobooksHeroFrame,
    GuiAudiobooksWorkspaceFrame,
};
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::GuiListHeaderAct;
use crate::bridge::library::GuiLibraryCommand;

use super::*;

/// The Audiobooks list the resolver tests address: library 5.
fn audiobooks_list() -> GuiAudiobooksList {
    GuiAudiobooksList {
        lib_idx: 5,
        loading: false,
        failed: false,
        rows: Vec::new(),
        sort: None,
    }
}

/// One chapter row's frame over `chapter`.
fn chapter(chapter: usize) -> GuiAudiobooksChapterRowFrame {
    GuiAudiobooksChapterRowFrame {
        chapter,
        title: format!("Chapter {chapter}"),
        duration: "10:00".to_owned(),
        start_ticks: 0,
        end_ticks: 0,
    }
}

/// The book Hero frame the tests address, over `workspace`.
fn hero(workspace: Option<GuiAudiobooksWorkspaceFrame>) -> GuiAudiobooksHeroFrame {
    GuiAudiobooksHeroFrame {
        title: "The Book".to_owned(),
        facts: GuiHeroFactsFrame {
            pills: Vec::new(),
            rows: Vec::new(),
        },
        overview: None,
        art_shape: GuiArtShapeFrame::Portrait,
        art: None,
        workspace,
    }
}

/// The carried detail over `hero`, with `book-1` selected.
fn detail(hero: GuiAudiobooksHeroFrame) -> GuiAudiobooksDetail {
    GuiAudiobooksDetail {
        workspace_loading: false,
        selected: Some("book-1".to_owned()),
        playing_book_id: None,
        hero: Some(hero),
    }
}

/// The book detail whose Hero carries one chapter.
fn chapter_detail() -> GuiAudiobooksDetail {
    detail(hero(Some(GuiAudiobooksWorkspaceFrame {
        rows: vec![chapter(1)],
    })))
}

/// The Hero's Play and Enqueue run the selected book's commands.
#[rstest]
#[case::play(
    GuiHeroActionId::new("play"),
    GuiLibraryCommand::AbsPlay {
        lib_idx: 5,
        item_id: "book-1".to_owned(),
    }
)]
#[case::enqueue(
    GuiHeroActionId::new("enqueue"),
    GuiLibraryCommand::AbsQueue {
        lib_idx: 5,
        item_id: "book-1".to_owned(),
    }
)]
fn a_hero_action_runs_the_selected_books_command(
    #[case] id: GuiHeroActionId,
    #[case] expected: GuiLibraryCommand,
) {
    let command = resolve_hero(
        &audiobooks_list(),
        &chapter_detail(),
        &GuiHeroAct::Action(id),
    );

    assert_eq!(command, Some(expected));
}

/// An action id the Hero paints no control for runs nothing.
#[test]
fn an_unknown_hero_action_sends_no_command() {
    let command = resolve_hero(
        &audiobooks_list(),
        &chapter_detail(),
        &GuiHeroAct::Action(GuiHeroActionId::new("shuffle")),
    );

    assert_eq!(command, None);
}

/// A detail carrying no Hero, and one carrying no selected book, paint no
/// control, so their action runs nothing.
#[rstest]
#[case::no_hero(GuiAudiobooksDetail {
    workspace_loading: false,
    selected: Some("book-1".to_owned()),
    playing_book_id: None,
    hero: None,
})]
#[case::no_selection(GuiAudiobooksDetail {
    workspace_loading: false,
    selected: None,
    playing_book_id: None,
    hero: Some(hero(None)),
})]
fn a_detail_with_no_hero_or_no_selection_sends_no_action(#[case] detail: GuiAudiobooksDetail) {
    let command = resolve_hero(
        &audiobooks_list(),
        &detail,
        &GuiHeroAct::Action(GuiHeroActionId::new("play")),
    );

    assert_eq!(command, None);
}

/// The book Hero paints no favourite heart, so the toggle runs nothing.
#[rstest]
#[case::favourite(true)]
#[case::unfavourite(false)]
fn the_book_hero_paints_no_heart(#[case] favourite: bool) {
    let command = resolve_hero(
        &audiobooks_list(),
        &chapter_detail(),
        &GuiHeroAct::SetFavourite(favourite),
    );

    assert_eq!(command, None);
}

/// The body's double-click plays the chapter the row names, and a key the
/// carried workspace no longer holds names no chapter.
#[rstest]
#[case::chapter(
    GuiRowKey::new("1"),
    Some(GuiLibraryCommand::AbsPlayChapter {
        lib_idx: 5,
        book_id: "book-1".to_owned(),
        chapter: 1,
    })
)]
#[case::stale_key(GuiRowKey::new("9"), None)]
#[case::not_a_number(GuiRowKey::new("gone"), None)]
fn a_body_activate_plays_the_chapter(
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve_hero(
        &audiobooks_list(),
        &chapter_detail(),
        &GuiHeroAct::Body(GuiListAct::Activate(key)),
    );

    assert_eq!(command, expected);
}

/// A body hover control plays the chapter on Play, and a chapter has no Add
/// path, so Enqueue, Shuffle, and Delete run nothing.
#[rstest]
#[case::play(
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::AbsPlayChapter {
        lib_idx: 5,
        book_id: "book-1".to_owned(),
        chapter: 1,
    })
)]
#[case::enqueue(GuiRowActionId::Enqueue, None)]
#[case::shuffle(GuiRowActionId::Shuffle, None)]
#[case::delete(GuiRowActionId::Delete, None)]
fn a_body_row_action_runs_the_chapters_control(
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve_hero(
        &audiobooks_list(),
        &chapter_detail(),
        &GuiHeroAct::Body(GuiListAct::RowAction(GuiRowKey::new("1"), action)),
    );

    assert_eq!(command, expected);
}

/// The acts the chapter body carries no control for run nothing: a press
/// selects nothing, the body paints no row menu, no header control, no open
/// control, no dropdown, and no rename draft, and its rows-in-view report
/// belongs to LIST BASE.
#[rstest]
#[case::press(GuiListAct::Press(GuiRowKey::new("1")))]
#[case::menu(GuiListAct::Menu(GuiRowKey::new("1")))]
#[case::header_refresh(GuiListAct::Header(GuiListHeaderAct::Refresh))]
#[case::toggle(GuiListAct::Toggle(GuiRowKey::new("1"), true))]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("1"), "New".to_owned()))]
#[case::choose(GuiListAct::Choose(GuiChoiceId::new("view"), GuiChoiceKey::new("all")))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("1")]))]
fn a_body_act_the_workspace_carries_no_control_for_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve_hero(
        &audiobooks_list(),
        &chapter_detail(),
        &GuiHeroAct::Body(act),
    );

    assert_eq!(command, None);
}
