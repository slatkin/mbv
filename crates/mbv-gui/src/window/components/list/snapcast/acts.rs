//! SNAPCAST LIST's row acts (`add-snapcast-service` task 7.7, spec
//! `gui-snapcast-screen` *Groups and Snapclients are renamed in place* and
//! *Snapclients move between groups*): the two acts the base's neutral acts
//! become on this screen.
//!
//! A double-click on a group row or a Snapclient row opens that row's rename
//! draft, and the key that starts a rename (task 7.8) opens the same draft. A
//! drag drop onto a group row moves the dragged Snapclient — every marked one
//! while the dragged row is marked — into that group. Both resolve against the
//! frame by the row's stable key, so neither addresses a row position, and both
//! are pure, so a test names the command a gesture sends without a layout.

use mbv_client_core::SnapcastMoveTarget;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::snapcast::{GuiSnapcastClientFrame, GuiSnapcastFrame};
use crate::bridge::intent::GuiRowAnchor;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::list_states::RenameDraft;

/// The rename draft a double-click on `key` opens, `None` on a row that keeps
/// no name of its own: a group row and a Snapclient row, connected or offline,
/// open their name for edit, and the streams, the heading, and the Offline
/// section's header open none.
pub(crate) fn rename_start(frame: &GuiSnapcastFrame, key: &GuiRowKey) -> Option<RenameDraft> {
    let name = frame
        .groups
        .iter()
        .find(|group| &group.key == key)
        .map(|group| group.name.clone())
        .or_else(|| client(frame, key).map(|(client, _)| client.name.clone()))?;
    Some(RenameDraft {
        key: key.clone(),
        draft: name,
    })
}

/// The move a drag drop sends, `None` while the drop moves nothing: the dragged
/// row must be a connected Snapclient, the row it lands on must belong to a
/// group — a group row, or a Snapclient row under its group — and a Snapclient
/// dropped on its own group alone moves nothing.
///
/// A marked dragged row takes every marked Snapclient with it, as the row menu's
/// move does.
pub(super) fn drag_move(
    frame: &GuiSnapcastFrame,
    dragged: &GuiRowKey,
    anchor: &GuiRowAnchor,
    marked: &[String],
) -> Option<GuiSnapcastCommand> {
    let (client, group_id) = connected_client(frame, dragged)?;
    let target = drop_group(frame, anchor)?;
    let ids = if marked.iter().any(|marked| marked == &client.id) {
        marked.to_vec()
    } else {
        vec![client.id.clone()]
    };
    if ids.len() == 1 && group_id == target {
        return None;
    }
    Some(GuiSnapcastCommand::MoveClients {
        ids,
        target: SnapcastMoveTarget::Group(target),
    })
}

/// One Snapclient row's frame row and the group it sits in, connected or
/// offline, `None` on a row that is no Snapclient.
fn client<'a>(
    frame: &'a GuiSnapcastFrame,
    key: &GuiRowKey,
) -> Option<(&'a GuiSnapcastClientFrame, String)> {
    frame
        .groups
        .iter()
        .find_map(|group| {
            group
                .clients
                .iter()
                .find(|client| &client.key == key)
                .map(|client| (client, group.id.clone()))
        })
        .or_else(|| {
            frame
                .offline
                .clients
                .iter()
                .find(|client| &client.key == key)
                .map(|client| (client, client.group_id.clone()))
        })
}

/// One connected Snapclient row's frame row and the group it sits in, `None` on
/// every other row: an offline Snapclient moves nowhere.
fn connected_client<'a>(
    frame: &'a GuiSnapcastFrame,
    key: &GuiRowKey,
) -> Option<(&'a GuiSnapcastClientFrame, String)> {
    frame.groups.iter().find_map(|group| {
        group
            .clients
            .iter()
            .find(|client| &client.key == key)
            .map(|client| (client, group.id.clone()))
    })
}

/// The group a drop on `anchor` moves into: the group row it lands on, or the
/// group of the connected Snapclient row it lands on. A drop on any other row
/// moves nothing, including the Offline section's rows: an offline Snapclient
/// names a stale group, so a drop there moves nothing.
fn drop_group(frame: &GuiSnapcastFrame, anchor: &GuiRowAnchor) -> Option<String> {
    let key = match anchor {
        GuiRowAnchor::Before(key) | GuiRowAnchor::After(key) => key,
    };
    frame
        .groups
        .iter()
        .find(|group| &group.key == key)
        .map(|group| group.id.clone())
        .or_else(|| connected_client(frame, key).map(|(_, group_id)| group_id))
}
