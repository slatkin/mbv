//! The Movies grouped tree's list and Hero acts (change
//! `movies-grouped-tree-view` design D4, D6): a band's open stores the
//! open section, a movie row's press/activate/menu/hover acts name the movie
//! its branch-scoped key carries, the view-mode switch resolves to the
//! `MoviesSetViewMode` command, and every band or spacer act is a no-op.

use super::super::super::GuiLibraryCommand;
use super::super::emby_projection::neutral::COLLECTIONS_CHOICE_ID;
use super::super::emby_projection::resolve::{hero_action, row_act};
use super::super::emby_projection::{GuiHeroHeart, emby_item, hero_item};
use super::keys::{GuiMoviesViewMode, VIEW_MODE_CHOICE_ID, movies_item_id};
use super::{GuiMoviesSection, band_item_ids};
use super::{picked_item, tree};
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::gui_library::command::{GuiGroup, group_verb};
use crate::gui_core::{GuiCore, GuiLibraryMenuRow, GuiRowArtScope, GuiRowVerb};
use mbv_ui_msg::QueueInsertAt;

/// The command a Movies grouped tree list act runs (design D4, D6).
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    if let GuiListAct::OpenCollection(key) = act {
        core.gui.movies_open.report(lib_idx, key.as_ref());
        return None;
    }
    match act {
        GuiListAct::Press(key) => {
            let item_id = movies_item_id(key.as_str())?.to_owned();
            core.gui.emby_libs.entry(lib_idx).or_default().picked_band =
                Some(key.as_str().to_owned());
            Some(row_act(lib_idx, GuiRowVerb::Select, item_id))
        }
        GuiListAct::Activate(key) => {
            let item_id = movies_item_id(key.as_str())?;
            Some(row_act(lib_idx, GuiRowVerb::Play, item_id.to_owned()))
        }
        GuiListAct::Menu(key) => {
            let item_id = movies_item_id(key.as_str())?;
            Some(GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Emby(
                item_id.to_owned(),
            )))
        }
        GuiListAct::RowAction(key, action)
            if GuiMoviesSection::from_row_id(key.as_str()).is_some() =>
        {
            let section = GuiMoviesSection::from_row_id(key.as_str())?;
            Some(GuiLibraryCommand::Group {
                group: GuiGroup::Movies {
                    lib_idx,
                    ids: band_item_ids(&core.app, &core.gui, lib_idx, section),
                },
                verb: group_verb(*action)?,
            })
        }
        GuiListAct::RowAction(key, action) => {
            let item_id = movies_item_id(key.as_str())?;
            row_action(lib_idx, item_id, *action)
        }
        GuiListAct::Header(act) => header(*act),
        GuiListAct::Choose(id, key) => choose(core, lib_idx, id, key),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(keys)),
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::Layout(_)
        | GuiListAct::Search(_)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::Drop(..) => None,
    }
}

/// The command a movie row's hover control runs (design D4, D6).
fn row_action(lib_idx: usize, item_id: &str, action: GuiRowActionId) -> Option<GuiLibraryCommand> {
    match action {
        GuiRowActionId::Play => Some(row_act(lib_idx, GuiRowVerb::Play, item_id.to_owned())),
        GuiRowActionId::Enqueue => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            item_id.to_owned(),
        )),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D4): Refresh reloads the catalog in place; the
/// grouped tree paints no sort control.
fn header(act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
        GuiListHeaderAct::Sort(_) => None,
    }
}

/// The header's dropdown and view-switch presses (design D3, D4): the member
/// selector toggles its member or selects All, and the view switch selects a
/// view mode.
fn choose(
    core: &GuiCore,
    lib_idx: usize,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    match id.as_str() {
        COLLECTIONS_CHOICE_ID => tree(&core.app, &core.gui, lib_idx)
            .collections
            .as_ref()
            .map(|collections| collections.pressed(key.as_str())),
        VIEW_MODE_CHOICE_ID => set_view_mode_command(lib_idx, key),
        _ => None,
    }
}

/// The command the header's view switch runs in either mode (design D3): a
/// `Choose` on the switch's id names the mode its option key carries. Any other
/// choice, or an unknown key, runs nothing.
pub(in crate::gui_core::gui_library) fn view_mode_command(
    lib_idx: usize,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    if id.as_str() != VIEW_MODE_CHOICE_ID {
        return None;
    }
    set_view_mode_command(lib_idx, key)
}

/// The command the view switch's option `key` runs, `None` for an unknown key.
fn set_view_mode_command(lib_idx: usize, key: &GuiChoiceKey) -> Option<GuiLibraryCommand> {
    GuiMoviesViewMode::from_key(key.as_str())
        .map(|mode| GuiLibraryCommand::MoviesSetViewMode { lib_idx, mode })
}

/// The rows in view the tree paints (design D6): the rows' bare movie ids,
/// which the Emby row-art scope resolves unchanged.
fn rows_in_view(keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| movies_item_id(key.as_str()).map(str::to_owned))
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Emby,
        ids,
    }
}

/// The command a Movies grouped tree Hero act runs (design D6).
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let picked = picked_item(&core.app, &core.gui, lib_idx)?;
    let item_id = picked.as_str();
    let item = emby_item(&core.app, &core.gui, lib_idx, item_id)?;
    if !hero_item(&core.app, lib_idx, &item) {
        return None;
    }
    match act {
        GuiHeroAct::Action(id) => hero_action(lib_idx, item_id, id),
        GuiHeroAct::SetFavourite(favourite) => {
            GuiHeroHeart::of_item(&item).map(|heart| GuiLibraryCommand::SetFavourite {
                item_id: heart.item_id,
                favourite: *favourite,
            })
        }
        GuiHeroAct::Title | GuiHeroAct::MenuEntry(_) | GuiHeroAct::Body(..) => None,
    }
}
