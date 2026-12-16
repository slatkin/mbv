//! The Audiobooks destination's list acts, resolved to the commands the
//! destination runs today (design D7 of `gui-component-architecture`, task
//! 3.4). The window sends a `GuiListAct` keyed by the list and the row's
//! stable identity, and this module maps it to the command the window's own
//! press, key, hover, and header paths send today, so no destination behaviour
//! moves into the window.
//!
//! A book row is named by the book's stable `library_item_id`, which the
//! projection mints as the row key, so a press, a play, a queue, and a menu
//! address the book that paint showed. A letter heading and a key a repaint no
//! longer carries name no book, so every row act on them runs nothing.
//!
//! The acts the window runs itself resolve to `None`: the list is flat, so it
//! carries no open control, no rename draft, and no tree control, it paints no
//! collection selector and no view dropdown, and the rows-in-view report
//! belongs to LIST BASE (design D3). A book is no collection, so its row offers
//! Play and Enqueue alone and a Shuffle act runs nothing.
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6). That boundary matters
//! here: the Hero's Chapters body rows resolve `AbsPlayChapter`, a command this
//! list's vocabulary does not carry, so they cannot resolve as list acts at
//! all.

use super::super::GuiLibraryCommand;
use super::super::list_layout::{GuiLayoutList, layout_command};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::{
    GuiAudiobooksHero, GuiAudiobooksProjection, GuiAudiobooksRow, GuiCore, GuiLibraryMenuRow,
    GuiRowDestination, GuiRowVerb,
};
use mbv_ui_msg::QueueInsertAt;

use super::neutral::{HERO_ENQUEUE, HERO_PLAY};

/// The command an Audiobooks list act runs today (design D7, task 3.4).
///
/// `None` while the act runs no core command: the act names no book row (a
/// letter heading, or a key a repaint no longer holds), the row offers no such
/// control (Shuffle on a book), or Audiobooks does not accept the act at all
/// (`Toggle`, `Rename`, `Choose`, and `RowsInView`).
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_audiobooks_projection(lib_idx);
    match act {
        GuiListAct::Press(key) => press(lib_idx, &projection, key),
        GuiListAct::Activate(key) => activate(lib_idx, &projection, key),
        GuiListAct::Menu(key) => menu(&projection, key),
        GuiListAct::RowAction(key, action) => row_action(lib_idx, &projection, key, *action),
        GuiListAct::Header(act) => header(&projection, *act),
        GuiListAct::Layout(layout) => layout_command(GuiLayoutList::Audiobooks(lib_idx), *layout),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&projection, keys)),
        // The list is flat: no open parent paints, so the open-parent report
        // names none.
        // The list is flat, so it carries no open control and no rename draft,
        // it paints no dropdown, and its rows never reorder.
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Choose(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::Reorder(..)
        | GuiListAct::RowChoice(..)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The rows in view the list paints (design D3): the Audiobooks scope's report,
/// with each painted book's own id — the book's stable `library_item_id`, which
/// the row-art fetch matches and which is also the row key. A letter heading,
/// and a book a repaint no longer carries, name no row, so they carry no fetch.
fn rows_in_view(list: &GuiAudiobooksProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| item_row(list, key))
        .map(|row| row.id.clone())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Audiobooks,
        ids,
    }
}

/// A press selects the book (design D12): the Hero shows the picked book.
/// The row act the destination's own paths send (design D12): `id` is the
/// row's stable Service identity.
fn row_act(lib_idx: usize, verb: GuiRowVerb, id: String) -> GuiLibraryCommand {
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Abs { lib_idx },
        verb,
        id,
    }
}

fn press(
    lib_idx: usize,
    list: &GuiAudiobooksProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(lib_idx, GuiRowVerb::Select, row.id.clone()))
}

/// A double-click plays the book (design D12): the Owner replaces the queue
/// with the book at its saved position.
fn activate(
    lib_idx: usize,
    list: &GuiAudiobooksProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(lib_idx, GuiRowVerb::Play, row.id.clone()))
}

/// The context menu's press names the row's item (design D8, D15): the core
/// builds the row's entries, and the window keeps the position it paints the
/// menu at.
fn menu(list: &GuiAudiobooksProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Audiobookshelf(row.id.clone()),
    })
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run. A book is no collection, so its
/// hover offers no Shuffle and the act runs nothing.
fn row_action(
    lib_idx: usize,
    list: &GuiAudiobooksProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = item_row(list, key)?;
    match action {
        GuiRowActionId::Play => Some(row_act(lib_idx, GuiRowVerb::Play, row.id.clone())),
        GuiRowActionId::Enqueue => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            row.id.clone(),
        )),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Sort sets the book list's sort through the
/// target its control carries, and Refresh reloads the catalog in place — the
/// flat list names no album id.
fn header(list: &GuiAudiobooksProjection, act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Sort(sort) => {
            list.sort.as_ref().map(|frame| GuiLibraryCommand::ListSort {
                target: frame.target,
                sort,
            })
        }
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
    }
}

/// The book row a key names in the carried list (design D6): the key is the
/// book's stable `library_item_id`, which the projection mints as the row key.
/// A letter heading and a book a repaint no longer carries name no row.
fn item_row<'a>(
    list: &'a GuiAudiobooksProjection,
    key: &GuiRowKey,
) -> Option<&'a GuiAudiobooksRow> {
    list.rows.iter().find(|row| row.id == key.as_str())
}

/// The command an Audiobooks Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the action names no control the
/// Hero paints, the carried detail holds no Hero or no selected book (the Hero's
/// controls paint only while both do), the body act names no chapter of the
/// carried workspace, the body offers no such control, or the act is the
/// favourite toggle, which the book Hero paints no heart for.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_audiobooks_projection(lib_idx);
    let hero = projection.hero.as_ref();
    match act {
        GuiHeroAct::Action(id) => hero_action(lib_idx, &projection, hero, id),
        // The book Hero is already at the book's place, so its title is no
        // link; it paints no More actions control and no favourite heart, so
        // neither press sends one.
        GuiHeroAct::Title | GuiHeroAct::MenuEntry(_) | GuiHeroAct::SetFavourite(_) => None,
        GuiHeroAct::Body(act) => body_act(lib_idx, &projection, hero, act),
    }
}

/// The Hero's action row (design D12): Play and Enqueue name the picked book's
/// own stable id.
fn hero_action(
    lib_idx: usize,
    list: &GuiAudiobooksProjection,
    hero: Option<&GuiAudiobooksHero>,
    id: &GuiHeroActionId,
) -> Option<GuiLibraryCommand> {
    let item_id = selected_row(list, hero)?;
    match id.as_str() {
        HERO_PLAY => Some(row_act(lib_idx, GuiRowVerb::Play, item_id)),
        HERO_ENQUEUE => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            item_id,
        )),
        _ => None,
    }
}

/// The selected book the Hero's controls name: the book the frame painted, only
/// while the frame also carries a Hero.
fn selected_row(
    list: &GuiAudiobooksProjection,
    hero: Option<&GuiAudiobooksHero>,
) -> Option<String> {
    hero?;
    list.selected.clone()
}

/// The Hero's body acts (design D5): the body is the book's chapter Workspace,
/// whose rows play the chapter they name. A press selects nothing — the
/// Workspace keeps no cursor — a chapter has no Add path, so it offers no
/// Enqueue, and the body paints no row menu, no header control, no open control,
/// and no rename draft.
fn body_act(
    lib_idx: usize,
    list: &GuiAudiobooksProjection,
    hero: Option<&GuiAudiobooksHero>,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Activate(key) => body_play(lib_idx, list, hero, key),
        GuiListAct::RowAction(key, action) => body_row_action(lib_idx, list, hero, key, *action),
        // The Workspace keeps no cursor, so a press changes nothing; it paints
        // no row menu and no header control, carries no open control and no
        // rename draft, offers no List layout, and its rows-in-view report
        // belongs to LIST BASE.
        GuiListAct::Press(..)
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        | GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Menu(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Header(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Choose(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::RowChoice(..)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The body's play: the chapter's own command, which the Workspace row's play
/// gesture sends today. A detail with no selected book names no book to play in,
/// so it runs nothing.
fn body_play(
    lib_idx: usize,
    list: &GuiAudiobooksProjection,
    hero: Option<&GuiAudiobooksHero>,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    let chapter = body_chapter(hero, key)?;
    let book_id = list.selected.clone()?;
    Some(GuiLibraryCommand::AbsPlayChapter {
        lib_idx,
        book_id,
        chapter,
    })
}

/// The body's hover controls: Play plays the chapter, and a chapter has no Add
/// path, so it offers no Enqueue, no Shuffle, and no Delete.
fn body_row_action(
    lib_idx: usize,
    list: &GuiAudiobooksProjection,
    hero: Option<&GuiAudiobooksHero>,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    match action {
        GuiRowActionId::Play => body_play(lib_idx, list, hero, key),
        GuiRowActionId::Enqueue | GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The chapter the Hero's body carries under `key` (design D5): the row's stable
/// Service discriminator, which the projection mints as the row key. A key the
/// carried workspace no longer holds names no chapter.
fn body_chapter(hero: Option<&GuiAudiobooksHero>, key: &GuiRowKey) -> Option<usize> {
    let workspace = hero?.workspace.as_ref()?;
    let chapter = key.as_str().parse::<usize>().ok()?;
    workspace
        .rows
        .iter()
        .any(|row| row.chapter == chapter)
        .then_some(chapter)
}
