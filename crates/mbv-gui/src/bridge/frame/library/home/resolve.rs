//! The Home destination's list acts, resolved to the commands the destination
//! runs today (design D7 of `gui-component-architecture`, task 3.3). The window
//! sends a `GuiListAct` keyed by the list and the row's stable identity, and
//! this module maps it to the command the window's own press, key, hover, and
//! header paths send today, so no destination behaviour moves into the window.
//!
//! A row is named by the key the projection mints with `home_row_key`, never by
//! `GuiHomeRowId::rows_in_view_id` — the two encodings differ (`home-continue:`
//! against `continue:`), and the second is the row-art report's alone. A
//! heading, the spacer between two sections, and a key a repaint no longer
//! carries name no item row, so every row act on them runs nothing.
//!
//! The acts the window runs itself resolve to `None`: Home carries no open
//! control, no rename draft, and no dropdown. The rows-in-view report is LIST
//! BASE's (design D3) — the base reports the painted rows' neutral keys, and
//! this module translates them to the ids the core's row-art fetch matches, in
//! Home's own encoding, so one act carries both.
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6): its Play and Enqueue run
//! the selected row's commands, its heart flips the item's favourite, and it
//! paints no body band.

use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::bridge::library::{GuiHomeRowId, GuiLibraryCommand, GuiRowArtScopeFrame};
use crate::gui_core::GuiLibraryMenuRow;

use super::neutral::{HERO_ENQUEUE, HERO_PLAY};
use super::{
    GuiHomeDetail, GuiHomeItemRowFrame, GuiHomeList, GuiHomeRowFrame, GuiHomeRowIdFrame,
    GuiHomeRowKindFrame, home_row_key,
};

/// The command a Home list act runs today (design D7, task 3.3).
///
/// `None` while the act runs no core command: the act names no item row (a
/// section heading, the spacer, or a key a repaint no longer holds), the row
/// offers no such control (Shuffle outside a collection row), or Home does not
/// accept the act at all (`Toggle`, `Rename`, `Choose`, and `Reorder`).
#[must_use]
pub fn resolve(list: &GuiHomeList, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Press(key) => press(list, key),
        GuiListAct::Activate(key) => activate(list, key),
        GuiListAct::Menu(key) => menu(list, key),
        GuiListAct::RowAction(key, action) => row_action(list, key, *action),
        GuiListAct::Header(act) => header(*act),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(list, keys)),
        // The list is flat: no open parent paints, so the open-parent report
        // names none.
        // Home carries no open control, no rename draft, no dropdown, and no
        // reorder.
        GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Choose(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::Reorder(..) => None,
    }
}

/// The rows in view the list paints (design D3): the core's row-art scope for
/// Home, with each painted item row's own rows-in-view id — the encoding the
/// row-art fetch matches, which differs from the row key the act carries. A
/// heading, the spacer, and a row a repaint no longer holds name no item row, so
/// they carry no fetch.
fn rows_in_view(list: &GuiHomeList, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| item_row(list, key))
        .map(|item| item.id.rows_in_view_id())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScopeFrame::Home,
        ids,
    }
}

/// A press selects the row (design D12): the Hero shows the picked row.
fn press(list: &GuiHomeList, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|item| GuiLibraryCommand::HomeSelect { row: row_id(item) })
}

/// A double-click plays the row (design D12): the play path the row's own
/// `on_play` runs.
fn activate(list: &GuiHomeList, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|item| GuiLibraryCommand::HomePlay { row: row_id(item) })
}

/// The context menu's press names the row's own Home identity (design D8,
/// D15): the core builds the row's entries, and the window keeps the position
/// it paints the menu at.
fn menu(list: &GuiHomeList, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|item| GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Home(menu_row_id(item)),
    })
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run, and Shuffle runs the row's own
/// menu entry — which only a `Collection` row's menu carries.
fn row_action(
    list: &GuiHomeList,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let item = item_row(list, key)?;
    match action {
        GuiRowActionId::Play => Some(GuiLibraryCommand::HomePlay { row: row_id(item) }),
        GuiRowActionId::Enqueue => Some(GuiLibraryCommand::HomeQueue { row: row_id(item) }),
        GuiRowActionId::Shuffle => {
            (item.kind == GuiHomeRowKindFrame::Collection).then(|| GuiLibraryCommand::Shuffle {
                row: GuiLibraryMenuRow::Home(menu_row_id(item)),
            })
        }
        // Home offers no delete control on a row.
        GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Refresh reloads Home in place, and Home
/// carries no sort control and no tree control, so those acts run nothing.
fn header(act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
        GuiListHeaderAct::Sort(_) | GuiListHeaderAct::ExpandAll | GuiListHeaderAct::CollapseAll => {
            None
        }
    }
}

/// The row's stable Home identity, the one its select, play, and queue
/// commands carry.
fn row_id(item: &GuiHomeItemRowFrame) -> GuiHomeRowId {
    GuiHomeRowId::from(&item.id)
}

/// The row's stable Home identity, the one the row menu's command carries: the
/// core's own type, as the window's `home_menu_row` builds it.
fn menu_row_id(item: &GuiHomeItemRowFrame) -> crate::gui_core::GuiHomeRowId {
    match &item.id {
        GuiHomeRowIdFrame::Continue(item_id) => {
            crate::gui_core::GuiHomeRowId::Continue(item_id.clone())
        }
        GuiHomeRowIdFrame::Recent(content_id) => {
            crate::gui_core::GuiHomeRowId::Recent(content_id.clone())
        }
    }
}

/// The item row a key names in the carried list (design D6): the key encoding
/// the projection mints, matched through the same function. A heading, the
/// spacer, and a row a repaint no longer carries name no row.
fn item_row<'a>(list: &'a GuiHomeList, key: &GuiRowKey) -> Option<&'a GuiHomeItemRowFrame> {
    list.rows.iter().find_map(|row| match row {
        GuiHomeRowFrame::Item(item) if home_row_key(&item.id) == key.as_str() => Some(item),
        GuiHomeRowFrame::Heading { .. } | GuiHomeRowFrame::Spacer | GuiHomeRowFrame::Item(_) => {
            None
        }
    })
}

/// The command a Home Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the action names no control the
/// Hero paints, the carried detail holds no Hero or no selected row (the Hero's
/// controls paint only while both do), the act is the favourite toggle and the
/// item supports no favourite, or the act is a body act, which Home's Hero — a
/// Hero with no body band — never sends.
#[must_use]
pub fn resolve_hero(detail: &GuiHomeDetail, act: &GuiHeroAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiHeroAct::Action(id) => hero_action(detail, id),
        GuiHeroAct::SetFavourite(favourite) => set_favourite(detail, *favourite),
        // Home's Hero paints no More actions control and no body band, so
        // neither act reaches a control.
        GuiHeroAct::MenuEntry(_) | GuiHeroAct::Body(_) => None,
    }
}

/// The Hero's action row (design D12): Play and Enqueue run the selected row's
/// commands, the ones the row's own keys run.
fn hero_action(detail: &GuiHomeDetail, id: &GuiHeroActionId) -> Option<GuiLibraryCommand> {
    let row = selected_row(detail)?;
    match id.as_str() {
        HERO_PLAY => Some(GuiLibraryCommand::HomePlay { row }),
        HERO_ENQUEUE => Some(GuiLibraryCommand::HomeQueue { row }),
        _ => None,
    }
}

/// The selected row the Hero's controls name: the row the frame painted, only
/// while the frame also carries a Hero.
fn selected_row(detail: &GuiHomeDetail) -> Option<GuiHomeRowId> {
    detail.hero.as_ref()?;
    detail.selected.as_ref().map(GuiHomeRowId::from)
}

/// The favourite heart (emby-favourites design D10): the write carries the state
/// the act names, and an item that supports no favourite paints no heart, so no
/// press sends one.
fn set_favourite(detail: &GuiHomeDetail, favourite: bool) -> Option<GuiLibraryCommand> {
    let heart = detail.hero.as_ref()?.heart.as_ref()?;
    Some(GuiLibraryCommand::SetFavourite {
        item_id: heart.item_id.clone(),
        favourite,
    })
}
