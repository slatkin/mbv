//! The Home destination's list acts, resolved to the commands the destination
//! runs today (design D7 of `gui-component-architecture`, task 3.3). The window
//! sends a `GuiListAct` keyed by the list and the row's stable identity, and
//! this module maps it to the command the window's own press, key, hover, and
//! header paths send today, so no destination behaviour moves into the window.
//!
//! A row is named by the key the projection mints with
//! `GuiHomeRowId::row_key`, never by `rows_in_view_id` — the two encodings
//! differ (`home-continue:` against `continue:`), and the second is the
//! row-art report's alone. A heading, the spacer between two sections, and a
//! key a repaint no longer carries name no item row, so every row act on them
//! runs nothing.
//!
//! The acts the window runs itself resolve to `None`: Home carries no open
//! control, no rename draft, no dropdown, and no reorder.
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6): its Play and Enqueue run
//! the selected row's commands, its linked title opens the selected row's
//! place in its library, its heart flips the item's favourite, and it paints
//! no body band.

use super::super::GuiLibraryCommand;
use super::super::list_layout::{GuiLayoutList, layout_command};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::GuiRowVerb;
use crate::gui_core::{
    GuiCore, GuiHomeItemRow, GuiHomeProjection, GuiHomeRow, GuiHomeRowId, GuiHomeRowKind,
    GuiLibraryMenuRow,
};
use mbv_ui_msg::QueueInsertAt;

use super::neutral::{HERO_ENQUEUE, HERO_PLAY};

/// The command a Home list act runs today (design D7, task 3.3).
///
/// `None` while the act runs no core command: the act names no item row (a
/// section heading, the spacer, or a key a repaint no longer holds), the row
/// offers no such control (Shuffle outside a collection row), or Home does not
/// accept the act at all (`Toggle`, `Rename`, `Choose`, and `Reorder`).
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_home_projection();
    match act {
        GuiListAct::Press(key) => press(&projection, key),
        GuiListAct::Activate(key) => activate(&projection, key),
        GuiListAct::Menu(key) => menu(&projection, key),
        GuiListAct::RowAction(key, action) => row_action(&projection, key, *action),
        GuiListAct::Header(act) => header(*act),
        GuiListAct::Layout(layout) => layout_command(GuiLayoutList::Home, *layout),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&projection, keys)),
        // Home carries no open control, no rename draft, no dropdown, and no
        // reorder.
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Search(_)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Choose(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::Reorder(..)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The rows in view the list paints (design D3): the core's row-art scope for
/// Home, with each painted item row's own rows-in-view id — the encoding the
/// row-art fetch matches, which differs from the row key the act carries.
fn rows_in_view(projection: &GuiHomeProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| item_row(projection, key))
        .map(|item| item.id.rows_in_view_id())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Home,
        ids,
    }
}

/// A press selects the row (design D12): the Hero shows the picked row.
fn press(projection: &GuiHomeProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(projection, key).map(|item| GuiLibraryCommand::HomeRow {
        verb: GuiRowVerb::Select,
        row: item.id.clone(),
    })
}

/// A double-click plays the row (design D12): the play path the row's own
/// `on_play` runs.
fn activate(projection: &GuiHomeProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(projection, key).map(|item| GuiLibraryCommand::HomeRow {
        verb: GuiRowVerb::Play,
        row: item.id.clone(),
    })
}

/// The context menu's press names the row's own Home identity (design D8,
/// D15): the core builds the row's entries, and the window keeps the position
/// it paints the menu at.
fn menu(projection: &GuiHomeProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(projection, key)
        .map(|item| GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Home(item.id.clone())))
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run, and Shuffle runs the row's own
/// menu entry — which only a `Collection` row's menu carries.
fn row_action(
    projection: &GuiHomeProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let item = item_row(projection, key)?;
    match action {
        GuiRowActionId::Play => Some(GuiLibraryCommand::HomeRow {
            verb: GuiRowVerb::Play,
            row: item.id.clone(),
        }),
        GuiRowActionId::Enqueue => Some(GuiLibraryCommand::HomeRow {
            verb: GuiRowVerb::Queue(QueueInsertAt::Tail),
            row: item.id.clone(),
        }),
        GuiRowActionId::Shuffle => {
            (item.kind == GuiHomeRowKind::Collection).then(|| GuiLibraryCommand::Shuffle {
                row: GuiLibraryMenuRow::Home(item.id.clone()),
            })
        }
        // Home offers no delete control on a row.
        GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Refresh reloads Home in place, and Home
/// carries no sort control, so that act runs nothing.
fn header(act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
        GuiListHeaderAct::Sort(_) => None,
    }
}

/// The item row a key names in the projection (design D6): the key encoding
/// the projection mints, matched through the same function. A heading, the
/// spacer, and a row a repaint no longer carries name no row.
fn item_row<'a>(projection: &'a GuiHomeProjection, key: &GuiRowKey) -> Option<&'a GuiHomeItemRow> {
    projection.rows.iter().find_map(|row| match row {
        GuiHomeRow::Item(item) if item.id.row_key() == key.as_str() => Some(item),
        GuiHomeRow::Heading { .. } | GuiHomeRow::Spacer | GuiHomeRow::Item(_) => None,
    })
}

/// The command a Home Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the action names no control the
/// Hero paints, the projection holds no Hero or no selected row (the Hero's
/// controls paint only while both do), the act is the favourite toggle and the
/// item supports no favourite, the act is the title and the item has no
/// library place, or the act is a body act, which Home's Hero — a Hero with no
/// body band — never sends.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_home_projection();
    match act {
        GuiHeroAct::Action(id) => hero_action(&projection, id),
        GuiHeroAct::Title => library_target(&projection),
        GuiHeroAct::SetFavourite(favourite) => set_favourite(&projection, *favourite),
        // Home's Hero paints no More actions control and no body band, so
        // neither act reaches a control.
        GuiHeroAct::MenuEntry(_) | GuiHeroAct::Body(..) => None,
    }
}

/// The Hero title's press (user request 2026-11-29): open the selected item at
/// its place in its library, through the same item-navigation path the queue
/// menu's "Find in Library" entry runs. The target rides the projection the
/// frame painted, so the link and its act cannot disagree; a Hero with no
/// library place resolves nothing.
fn library_target(projection: &GuiHomeProjection) -> Option<GuiLibraryCommand> {
    let target = projection.hero.as_ref()?.library_target.as_ref()?;
    Some(GuiLibraryCommand::FindInLibrary(
        mbv_ui_model::context_menu::FindInLibraryRequest::Emby {
            item_id: target.item_id.clone(),
            item_type: target.item_type.clone(),
        },
    ))
}

/// The Hero's action row (design D12): Play and Enqueue run the selected row's
/// commands, the ones the row's own keys run.
fn hero_action(projection: &GuiHomeProjection, id: &GuiHeroActionId) -> Option<GuiLibraryCommand> {
    let row = selected_row(projection)?;
    match id.as_str() {
        HERO_PLAY => Some(GuiLibraryCommand::HomeRow {
            verb: GuiRowVerb::Play,
            row,
        }),
        HERO_ENQUEUE => Some(GuiLibraryCommand::HomeRow {
            verb: GuiRowVerb::Queue(QueueInsertAt::Tail),
            row,
        }),
        _ => None,
    }
}

/// The selected row the Hero's controls name: the row the projection painted,
/// only while the projection also carries a Hero.
fn selected_row(projection: &GuiHomeProjection) -> Option<GuiHomeRowId> {
    projection.hero.as_ref()?;
    projection.selected.clone()
}

/// The favourite heart (emby-favourites design D10): the write carries the state
/// the act names, and an item that supports no favourite paints no heart, so no
/// press sends one.
fn set_favourite(projection: &GuiHomeProjection, favourite: bool) -> Option<GuiLibraryCommand> {
    let heart = projection.hero.as_ref()?.heart.as_ref()?;
    Some(GuiLibraryCommand::SetFavourite {
        item_id: heart.item_id.clone(),
        favourite,
    })
}
