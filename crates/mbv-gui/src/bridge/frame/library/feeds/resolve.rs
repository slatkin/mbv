//! The Feeds destination's list acts, resolved to the commands the destination
//! runs today (design D7 of `gui-component-architecture`, task 3.4). The window
//! sends a `GuiListAct` keyed by the list and the row's stable identity, and
//! this module maps it to the command the window's own press, key, hover, and
//! header paths send today, so no destination behaviour moves into the window.
//!
//! An entry row is named by the opaque identity the shared entry-list
//! projection mints as the row key — the `(subscription url, guid)` pair
//! encoded in one place, because two subscriptions can publish the same `guid`
//! — so a press, a play, a queue, and a menu address the entry that paint
//! showed. A letter heading and a key a repaint no longer carries name no
//! entry, so every row act on them runs nothing.
//!
//! The acts the window runs itself resolve to `None`: the list is flat, so it
//! carries no open control, no rename draft, and no tree control, and the
//! rows-in-view report belongs to LIST BASE (design D3). An entry is no
//! collection, so its row offers Play and Enqueue alone and a Shuffle act runs
//! nothing.
//!
//! The Hero's acts are task 3.6's, so this module resolves the destination's
//! own list only. The Hero's Entries body list paints the same entry rows under
//! the same keys, so its acts would resolve through these same functions — but
//! they arrive as Hero acts, which that task owns.

use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::GuiLibraryMenuRow;

use super::super::collections::GuiCollectionsFrame as _;
use super::super::entry_list::GuiEntryRowFrame;
use super::GuiFeedsList;
use super::neutral::COLLECTIONS_CHOICE_ID;

/// The command a Feeds list act runs today (design D7, task 3.4).
///
/// `None` while the act runs no core command: the act names no entry row (a
/// letter heading, or a key a repaint no longer holds), the row offers no such
/// control (Shuffle on an entry), the header carries no control the act names
/// (Expand all and Collapse all on a flat list), or the act names a choice id
/// the destination paints no dropdown for. Feeds does not accept `Toggle`,
/// `Rename`, or `RowsInView` at all.
#[must_use]
pub fn resolve(list: &GuiFeedsList, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Press(key) => press(list, key),
        GuiListAct::Activate(key) => activate(list, key),
        GuiListAct::Menu(key) => menu(list, key),
        GuiListAct::RowAction(key, action) => row_action(list, key, *action),
        GuiListAct::Header(act) => header(list, *act),
        GuiListAct::Choose(id, key) => choose(list, id, key),
        // The list is flat, so it carries no open control and no rename draft,
        // and the rows-in-view report belongs to LIST BASE (design D3).
        GuiListAct::Toggle(..) | GuiListAct::Rename(..) | GuiListAct::RowsInView(_) => None,
    }
}

/// A press selects the entry (design D12): the Hero shows the picked entry.
fn press(list: &GuiFeedsList, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| GuiLibraryCommand::FeedsSelect {
        row: row.id.clone(),
    })
}

/// A double-click plays the entry (design D12): the queue is replaced, as the
/// TUI's feeds play replaces it.
fn activate(list: &GuiFeedsList, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| GuiLibraryCommand::FeedsPlay {
        item_id: row.id.clone(),
    })
}

/// The context menu's press names the row's item (design D8, D15): the core
/// builds the row's entries, and the window keeps the position it paints the
/// menu at.
fn menu(list: &GuiFeedsList, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item(row.id.clone()),
    })
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run. An entry is no collection, so
/// its hover offers no Shuffle and the act runs nothing.
fn row_action(
    list: &GuiFeedsList,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = item_row(list, key)?;
    match action {
        GuiRowActionId::Play => Some(GuiLibraryCommand::FeedsPlay {
            item_id: row.id.clone(),
        }),
        GuiRowActionId::Enqueue => Some(GuiLibraryCommand::FeedsQueue {
            item_id: row.id.clone(),
        }),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Sort sets the entry list's sort through the
/// target its control carries, and Refresh reloads the destination in place —
/// the flat list names no album id. Expand all and Collapse all change only the
/// window's open nodes, which a flat list does not have.
fn header(list: &GuiFeedsList, act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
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
        GuiListHeaderAct::ExpandAll | GuiListHeaderAct::CollapseAll => None,
    }
}

/// A header dropdown's press (design D7): the subscription selector's All row
/// selects All and every other row toggles its subscription. A choice id the
/// destination paints no dropdown for runs nothing.
fn choose(list: &GuiFeedsList, id: &GuiChoiceId, key: &GuiChoiceKey) -> Option<GuiLibraryCommand> {
    (id.as_str() == COLLECTIONS_CHOICE_ID).then(|| list.collections.pressed(key.as_str()))
}

/// The entry row a key names in the carried list (design D6): the key is the
/// entry's opaque identity, which the shared entry-list projection mints as the
/// row key. A letter heading and an entry a repaint no longer carries name no
/// row.
fn item_row<'a>(list: &'a GuiFeedsList, key: &GuiRowKey) -> Option<&'a GuiEntryRowFrame> {
    list.rows.iter().find(|row| row.id == key.as_str())
}

#[cfg(test)]
mod tests;
