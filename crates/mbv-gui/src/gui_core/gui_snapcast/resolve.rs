//! The Snapcast screen's list acts, resolved to the screen's commands
//! (`add-snapcast-service` design D8). The window sends a `GuiListAct` keyed by
//! the row's stable key, and this module maps it to the `GuiSnapcastCommand`
//! the row runs. The screen's rows are on the LIST base, so the pick, the
//! row menus, the rename draft's text, the Offline section's open state, and
//! the rows-in-view report stay the window's own; a slider, a mute control, and
//! the top bar's toggle send their command directly.
//!
//! A row is named by the key the frame minted, so a press, a rename, and a
//! delete address the row that paint showed. A key the frame no longer holds
//! names no row, and every act on it runs nothing.

use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::frame::snapcast::{GuiSnapcastClientFrame, GuiSnapcastFrame};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};

use super::GuiSnapcastCommand;

/// The command a Snapcast list act runs (`add-snapcast-service` design D8).
///
/// `None` while the act runs no core command: the window owns that half of the
/// act (the pick a press sets, the row menu a menu press opens, the rename
/// draft's open state, the Offline section's open state), the act names no row
/// the carried frame holds, the row offers no such control, or the act belongs
/// to a list header the screen does not paint.
pub(crate) fn resolve(frame: &GuiSnapcastFrame, act: &GuiListAct) -> Option<GuiSnapcastCommand> {
    match act {
        GuiListAct::Rename(key, name) => rename(frame, key, name),
        GuiListAct::RowAction(key, action) => row_action(frame, key, *action),
        // The press picks the row, the double-click and the Enter open the
        // row's menu, and the menu press opens that menu at the pointer. The
        // open control is the Offline section's header, whose open state is the
        // window's own. Snapcast rows never reorder, the screen paints no list
        // header dropdown, and the rows-in-view reports belong to LIST BASE.
        GuiListAct::Press(..)
        | GuiListAct::Activate(..)
        | GuiListAct::Menu(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::Choose(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenRowsInView(_) => None,
        GuiListAct::Header(act) => header(*act),
    }
}

/// The rename draft's commit: a group row renames the group, and a Snapclient
/// row renames the Snapclient wherever the frame holds it (in a group or in the
/// Offline section). A stream row cannot be renamed, and a key the frame no
/// longer holds names no row.
fn rename(frame: &GuiSnapcastFrame, key: &GuiRowKey, name: &str) -> Option<GuiSnapcastCommand> {
    if let Some(group) = frame.groups.iter().find(|group| group.key == *key) {
        return Some(GuiSnapcastCommand::RenameGroup {
            group_id: group.id.clone(),
            name: name.to_owned(),
        });
    }
    client_rows(frame)
        .find(|client| client.key == *key)
        .map(|client| GuiSnapcastCommand::RenameClient {
            id: client.id.clone(),
            name: name.to_owned(),
        })
}

/// A row action's press: Delete removes an offline Snapclient through its
/// confirmation, and only the Offline section's rows hold it (a connected
/// Snapclient cannot leave the server). The other three actions belong to
/// destinations whose rows carry queue work the Snapcast screen has none of.
fn row_action(
    frame: &GuiSnapcastFrame,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiSnapcastCommand> {
    match action {
        GuiRowActionId::Delete => frame
            .offline
            .clients
            .iter()
            .find(|client| client.key == *key)
            .map(|client| GuiSnapcastCommand::DeleteClient {
                id: client.id.clone(),
            }),
        GuiRowActionId::Play | GuiRowActionId::Enqueue | GuiRowActionId::Shuffle => None,
    }
}

/// The list header's presses: the screen paints no list header, so no act
/// names a control it holds.
fn header(act: GuiListHeaderAct) -> Option<GuiSnapcastCommand> {
    match act {
        GuiListHeaderAct::Sort(_)
        | GuiListHeaderAct::Refresh
        | GuiListHeaderAct::ExpandAll
        | GuiListHeaderAct::CollapseAll => None,
    }
}

/// Every Snapclient row the frame holds, the connected ones under their groups
/// and the disconnected ones in the Offline section.
fn client_rows(frame: &GuiSnapcastFrame) -> impl Iterator<Item = &GuiSnapcastClientFrame> {
    frame
        .groups
        .iter()
        .flat_map(|group| group.clients.iter())
        .chain(frame.offline.clients.iter())
}
