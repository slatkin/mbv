//! The Playlists screen's list acts, resolved to the commands the screen runs
//! today (design D7 of `gui-component-architecture`, task 3.5). The window
//! sends a `GuiListAct` keyed by the list and the row's stable identity, and
//! this module maps it to the `GuiPlaylistsCommand` the window's own press,
//! key, hover, and header paths send today, so no screen behaviour moves into
//! the window.
//!
//! A playlist row is named by its stable Emby id and an item row by the item's
//! own id, so a press, a play, a queue, a delete, and a rename address the row
//! that paint showed. A key a repaint no longer carries names no row, so every
//! row act on it runs nothing. A key that names a playlist row resolves as the
//! playlist, before the open playlist's items are searched: the two id spaces
//! are distinct Services ids, and the playlist row is the parent the item rows
//! hang under.
//!
//! The acts the window runs itself resolve to `None`: the pick a `Press` sets,
//! the row menu a `Menu` opens and the position it paints at, and the screen's
//! own `Toggle` and `Close` are the screen's window state (design D11). The
//! list is a tree of playlists, so it paints no sort control and no dropdown,
//! and the rows-in-view report belongs to LIST BASE (design D3).

use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};
use mbv_ui_msg::MusicTreeAction;

use super::neutral::rename_field_playlist;
use super::{
    GuiPlaylistItemProjection, GuiPlaylistRowProjection, GuiPlaylistsCommand,
    GuiPlaylistsProjection,
};

/// One row of the Playlists tree that a list act addresses.
enum PlaylistRow<'a> {
    /// A saved playlist row, which the tree opens to its items.
    Playlist(&'a GuiPlaylistRowProjection),
    /// One item of the open playlist, with the playlist it belongs to.
    Item {
        playlist: &'a str,
        item: &'a GuiPlaylistItemProjection,
    },
}

/// The command a Playlists list act runs today (design D7, task 3.5).
///
/// `None` while the act runs no core command: the window owns that half of the
/// act (the pick a `Press` sets, the row menu a `Menu` opens and its position),
/// the act names no row the carried frame holds, the row offers no such control
/// (Shuffle and Delete on an item row, whose hover offers Play and Enqueue
/// alone), the header carries no control the act names, or the screen does not
/// accept the act at all (`Choose`, and `RowsInView`, whose report LIST BASE
/// owns).
pub(super) fn resolve(
    frame: &GuiPlaylistsProjection,
    act: &GuiListAct,
) -> Option<GuiPlaylistsCommand> {
    match act {
        GuiListAct::Activate(key) => activate(frame, key),
        GuiListAct::Toggle(key, open) => toggle(frame, key, *open),
        GuiListAct::Rename(key, name) => rename(frame, key, name),
        GuiListAct::RowAction(key, action) => row_action(frame, key, *action),
        GuiListAct::Header(act) => header(*act),
        // The press picks the row and the menu press opens the row's menu at
        // the pointer: both are the screen's window state (design D11). The
        // screen paints no dropdown and no List layout, its rows never reorder,
        // and the rows-in-view report belongs to LIST BASE (design D3).
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Press(..)
        | GuiListAct::Menu(..)
        | GuiListAct::Layout(_)
        | GuiListAct::Choose(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::RowChoice(..)
        // The screen is no source of a cross-list drop.
        | GuiListAct::Drop(..) => None,
    }
}

/// A double-click runs the row's activate path: a playlist row opens while it
/// is closed and closes the one the core holds open, and an item row plays
/// through the open playlist's own item action.
fn activate(frame: &GuiPlaylistsProjection, key: &GuiRowKey) -> Option<GuiPlaylistsCommand> {
    match row(frame, key)? {
        PlaylistRow::Playlist(playlist) => Some(open_or_collapse(frame, &playlist.id)),
        PlaylistRow::Item { playlist, item } => {
            Some(item_action(playlist, &item.id, MusicTreeAction::Play))
        }
    }
}

/// The open control's press carries the state the window wants: an open asks
/// the core to expand the playlist, and a close collapses the one it holds
/// open. An item row has no open control, so the act runs nothing.
fn toggle(
    frame: &GuiPlaylistsProjection,
    key: &GuiRowKey,
    open: bool,
) -> Option<GuiPlaylistsCommand> {
    let PlaylistRow::Playlist(playlist) = row(frame, key)? else {
        return None;
    };
    Some(if open {
        GuiPlaylistsCommand::Open {
            id: playlist.id.clone(),
        }
    } else {
        GuiPlaylistsCommand::Collapse
    })
}

/// The rename draft's commit: the draft paints in the `Field` row under its
/// playlist, so the act's key is that row's key and names the playlist the
/// draft belongs to. A key of any other shape, or one naming a playlist the
/// frame no longer holds, runs nothing.
fn rename(
    frame: &GuiPlaylistsProjection,
    key: &GuiRowKey,
    name: &str,
) -> Option<GuiPlaylistsCommand> {
    let id = rename_field_playlist(key)?;
    frame
        .playlists
        .iter()
        .any(|playlist| playlist.id == id)
        .then(|| GuiPlaylistsCommand::Rename {
            id: id.to_owned(),
            name: name.to_owned(),
        })
}

/// A row action's press (gui-row-hover-actions design D3, D4): a playlist row's
/// Play, Enqueue, Shuffle, and Delete run the whole-playlist commands the
/// screen's hero and menu run, and an item row's Play, Enqueue, and Shuffle run
/// the open playlist's item action — the item row's hover offers Play and
/// Enqueue alone, and the Hero's control set adds Shuffle, which shuffles the
/// open playlist's items. No item row offers Delete, so that act runs nothing.
fn row_action(
    frame: &GuiPlaylistsProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiPlaylistsCommand> {
    match row(frame, key)? {
        PlaylistRow::Playlist(playlist) => Some(playlist_command(playlist, action)),
        PlaylistRow::Item { playlist, item } => item_row_action(playlist, &item.id, action),
    }
}

/// The whole-playlist command a playlist row's hover control runs: Play,
/// Enqueue, and Shuffle run the screen's playlist action, and Delete raises the
/// screen's delete confirmation.
fn playlist_command(
    playlist: &GuiPlaylistRowProjection,
    action: GuiRowActionId,
) -> GuiPlaylistsCommand {
    let action = match action {
        GuiRowActionId::Play => MusicTreeAction::Play,
        GuiRowActionId::Enqueue => MusicTreeAction::Enqueue,
        GuiRowActionId::Shuffle => MusicTreeAction::Shuffle,
        GuiRowActionId::Delete => {
            return GuiPlaylistsCommand::Delete {
                id: playlist.id.clone(),
            };
        }
    };
    GuiPlaylistsCommand::Action {
        id: playlist.id.clone(),
        action,
    }
}

/// The item command an item row's row act runs: Play and Enqueue, and Shuffle,
/// which the Hero's control set offers on an item and which shuffles the open
/// playlist's items. No item row offers Delete.
fn item_row_action(
    playlist: &str,
    item_id: &str,
    action: GuiRowActionId,
) -> Option<GuiPlaylistsCommand> {
    let action = match action {
        GuiRowActionId::Play => MusicTreeAction::Play,
        GuiRowActionId::Enqueue => MusicTreeAction::Enqueue,
        GuiRowActionId::Shuffle => MusicTreeAction::Shuffle,
        GuiRowActionId::Delete => return None,
    };
    Some(item_action(playlist, item_id, action))
}

/// The open control's command for the playlist `id` names: `Open` while the
/// core holds another playlist open (or none), `Collapse` while it holds this
/// one.
fn open_or_collapse(frame: &GuiPlaylistsProjection, id: &str) -> GuiPlaylistsCommand {
    if frame.open.as_ref().is_some_and(|open| open.id == id) {
        GuiPlaylistsCommand::Collapse
    } else {
        GuiPlaylistsCommand::Open { id: id.to_owned() }
    }
}

/// One item's whole-row action, through the open playlist it belongs to.
fn item_action(playlist: &str, item_id: &str, action: MusicTreeAction) -> GuiPlaylistsCommand {
    GuiPlaylistsCommand::ItemAction {
        id: playlist.to_owned(),
        item_id: item_id.to_owned(),
        action,
    }
}

/// The header's presses: Refresh reloads the saved list in place — the screen's
/// header names no playlist, so the command's id is `None`. The list paints no
/// sort control, so that act runs nothing.
fn header(act: GuiListHeaderAct) -> Option<GuiPlaylistsCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiPlaylistsCommand::Refresh { id: None }),
        GuiListHeaderAct::Sort(_) => None,
    }
}

/// The row a key names in the carried frame: a playlist row first, then an item
/// of the open playlist. A key the frame does not hold — a row a repaint no
/// longer carries — names no row.
fn row<'a>(frame: &'a GuiPlaylistsProjection, key: &GuiRowKey) -> Option<PlaylistRow<'a>> {
    if let Some(playlist) = frame
        .playlists
        .iter()
        .find(|playlist| playlist.id == key.as_str())
    {
        return Some(PlaylistRow::Playlist(playlist));
    }
    let open = frame.open.as_ref()?;
    let item = open.items.iter().find(|item| item.id == key.as_str())?;
    Some(PlaylistRow::Item {
        playlist: &open.id,
        item,
    })
}
