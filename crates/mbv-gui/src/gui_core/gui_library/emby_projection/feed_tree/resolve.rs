//! The feed-view tree's list and Hero acts, resolved to the commands the
//! destination runs (change `homevideos-grouped-tree-view` design D4, D5). The
//! window sends a `GuiListAct` or a `GuiHeroAct` keyed by the list and the row's
//! branch-scoped key, and this module maps it to the write or the command, so no
//! destination behaviour moves into the window.
//!
//! A band's open is the destination's own write: it stores the group, clears
//! that group's terminal failure mark, and starts the group's lazy load, and the
//! `Incoming` band's switch stores the rolling window. Both write the state the
//! existing launch save reads after a user input, so neither needs a save call
//! of its own.
//!
//! A video row's press, double-click, menu, hover control, and Hero actions name
//! the video the row's key carries. A category band and the spacer name no
//! video, so every one of those acts on them resolves to nothing. The acts the
//! window or the core's own passes run — the tree's open state, the rename
//! draft, a reorder, the multi-selection, the two in-view reports, and a
//! cross-list drop — resolve to nothing here as well.

use super::super::super::GuiLibraryCommand;
use super::super::neutral::{HERO_ENQUEUE, HERO_PLAY};
use super::rows::window_choice;
use super::{GuiEmbyFeedTree, tree};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::emby_feed::{
    GuiEmbyFeedGroup, INCOMING_KEY, open_emby_feed_group,
};
use crate::gui_core::{GuiCore, GuiLibraryMenuRow, GuiRowArtScope, GuiRowDestination, GuiRowVerb};
use mbv_ui_msg::QueueInsertAt;

/// The command a feed-view tree list act runs (design D4, D5).
///
/// A band act resolves to the `App` write it makes and runs no further command:
/// the open stores the group and the switch stores the window. A video row's act
/// names the video its key carries; a category band, the spacer, and a key a
/// repaint no longer holds name no video.
pub(in crate::gui_core::gui_library::emby_projection) fn resolve(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        // A band's open is the destination's own write (design D5): the group
        // is stored, its failure mark cleared, and its lazy load started, and a
        // closed band closes every group. The window owns the tree's open set,
        // so the open it reports here is the whole of the act.
        GuiListAct::OpenCollection(key) => {
            let group = key
                .as_ref()
                .and_then(|key| GuiEmbyFeedGroup::from_key(key.as_str()));
            open_emby_feed_group(&mut core.app, &mut core.gui, lib_idx, group);
            return None;
        }
        // The `Incoming` band's switch stores the rolling window (design D3,
        // D4): the band paints the active one, so the write re-narrows the rows
        // the cached `All` list paints with no fetch. No other band paints a
        // switch, so an option on one names no window.
        GuiListAct::RowChoice(key, choice) => {
            if key.as_str() == INCOMING_KEY {
                choose_window(&mut core.gui, lib_idx, choice);
            }
            return None;
        }
        _ => {}
    }
    let painted = tree(&core.app, &core.gui, lib_idx);
    match act {
        GuiListAct::Press(key) => press(lib_idx, &painted, key),
        GuiListAct::Activate(key) => video(&painted, key, |item_id| {
            row_act(lib_idx, GuiRowVerb::Play, item_id.to_owned())
        }),
        GuiListAct::Menu(key) => video(&painted, key, |item_id| GuiLibraryCommand::RowMenu {
            row: GuiLibraryMenuRow::Emby(item_id.to_owned()),
        }),
        GuiListAct::RowAction(key, action) => row_action(lib_idx, &painted, key, *action),
        GuiListAct::Header(act) => header(*act),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&painted, keys)),
        // These acts run no core command: the two band acts are handled above,
        // the tree's header paints no dropdown, no List layout switch, and no
        // sort control, the open parent's children are the group's own list
        // (which the open report already loads), the rename draft, a reorder,
        // and the open control's own tree state are the window's (design D11),
        // and the multi-selection and a cross-list drop resolve in
        // `core_thread::intents`, ahead of every destination's resolver.
        GuiListAct::OpenCollection(..)
        | GuiListAct::RowChoice(..)
        | GuiListAct::Choose(..)
        | GuiListAct::Layout(_)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::SetMarks(..)
        | GuiListAct::Drop(..) => None,
    }
}

/// A press picks the row (design D2, D5): the tree stores the pressed row's
/// branch-scoped key, so the Hero describes that video and the tree marks that
/// row. A category band and the spacer pick nothing.
fn press(lib_idx: usize, painted: &GuiEmbyFeedTree, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    video(painted, key, |_| {
        row_act(lib_idx, GuiRowVerb::Select, key.as_str().to_owned())
    })
}

/// The command a video row's act runs (design D2): the video its branch-scoped
/// key carries, and `None` while the key names no video row the tree paints — a
/// category band, the spacer, or a row a repaint no longer holds.
fn video(
    painted: &GuiEmbyFeedTree,
    key: &GuiRowKey,
    command: impl FnOnce(&str) -> GuiLibraryCommand,
) -> Option<GuiLibraryCommand> {
    let (_, item_id) = painted.videos.iter().find(|(row, _)| row == key.as_str())?;
    Some(command(item_id))
}

/// A hover control's press on a video row (gui-row-hover-actions design D3, D4;
/// design D2): Play and Enqueue run the commands the row's own keys run. A video
/// row offers neither Shuffle — it is no collection — nor a delete control.
fn row_action(
    lib_idx: usize,
    painted: &GuiEmbyFeedTree,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let verb = match action {
        GuiRowActionId::Play => GuiRowVerb::Play,
        GuiRowActionId::Enqueue => GuiRowVerb::Queue(QueueInsertAt::Tail),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => return None,
    };
    video(painted, key, |item_id| {
        row_act(lib_idx, verb, item_id.to_owned())
    })
}

/// The command a video row's verb sends (design D12): `id` is the row's key for
/// a select and its stable Service identity for a play or an add.
fn row_act(lib_idx: usize, verb: GuiRowVerb, id: String) -> GuiLibraryCommand {
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Emby { lib_idx },
        verb,
        id,
    }
}

/// The header's presses (design D2, D5): Refresh refetches the open group in
/// place — the tree names no album id and, like every tree list, paints no sort
/// control and no List layout switch.
fn header(act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
        GuiListHeaderAct::Sort(_) => None,
    }
}

/// The rows in view the tree paints (design D3): every painted video row's
/// stable Service id, which the row-art fetch matches. A band and the spacer
/// paint no thumb, so they carry no fetch.
fn rows_in_view(painted: &GuiEmbyFeedTree, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| {
            painted
                .videos
                .iter()
                .find(|(row, _)| row == key.as_str())
                .map(|(_, item_id)| item_id.clone())
        })
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Emby,
        ids,
    }
}

/// Store the rolling window the `Incoming` band's switch selected (design D3):
/// the band's window, and `7d` for an option key no band paints.
fn choose_window(gui: &mut GuiClientState, lib_idx: usize, choice: &GuiChoiceKey) {
    let window = window_choice(choice.as_str()).unwrap_or_default();
    gui.emby_feed_windows.insert(lib_idx, window);
}

/// The command a feed-view tree Hero act runs (design D2, D5).
///
/// `None` while the act runs no core command: no video is picked, the picked row
/// is no longer listed, the action names no control the Hero paints, the video
/// supports no favourite, or the act is the linked title, a More-actions entry,
/// or a body act, which this Hero — one with no body band and no place of its
/// own — never sends.
pub(in crate::gui_core::gui_library::emby_projection) fn resolve_hero(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let picked = tree(&core.app, &core.gui, lib_idx).picked?;
    let item = super::super::emby_item(&core.app, &core.gui, lib_idx, &picked)?;
    if !super::super::hero_item(&core.app, lib_idx, &item) {
        return None;
    }
    match act {
        GuiHeroAct::Action(id) => hero_action(lib_idx, &picked, id),
        GuiHeroAct::SetFavourite(favourite) => {
            super::super::GuiHeroHeart::of_item(&item).map(|heart| {
                GuiLibraryCommand::SetFavourite {
                    item_id: heart.item_id,
                    favourite: *favourite,
                }
            })
        }
        GuiHeroAct::Title | GuiHeroAct::MenuEntry(_) | GuiHeroAct::Body(_) => None,
    }
}

/// The Hero's action row (design D5): Play and Enqueue name the picked video's
/// own stable id.
fn hero_action(lib_idx: usize, item_id: &str, id: &GuiHeroActionId) -> Option<GuiLibraryCommand> {
    let verb = match id.as_str() {
        HERO_PLAY => GuiRowVerb::Play,
        HERO_ENQUEUE => GuiRowVerb::Queue(QueueInsertAt::Tail),
        _ => return None,
    };
    Some(row_act(lib_idx, verb, item_id.to_owned()))
}
