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
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::intent::GuiRowAnchor;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::list_states::RenameDraft;

/// The rename draft a double-click on `key` opens, `None` on a row that keeps
/// no name of its own: a group row and a Snapclient row open their name for
/// edit, and the streams and the heading open none.
pub(crate) fn rename_start(frame: &GuiSnapcastFrame, key: &GuiRowKey) -> Option<RenameDraft> {
    let name = frame
        .group(key)
        .map(|group| group.name.clone())
        .or_else(|| frame.client(key).map(|(client, _)| client.name.clone()))?;
    Some(RenameDraft {
        key: key.clone(),
        draft: name,
    })
}

/// The move a drag drop sends, `None` while the drop moves nothing: the dragged
/// row must be a connected Snapclient, the row it lands on must belong to a
/// group — a group row, or a Snapclient row under its group — and a drop whose
/// Snapclients all already sit in that group moves nothing.
///
/// A marked dragged row takes every marked Snapclient with it, as the row menu's
/// move does.
pub(super) fn drag_move(
    frame: &GuiSnapcastFrame,
    dragged: &GuiRowKey,
    anchor: &GuiRowAnchor,
    marked: &[String],
) -> Option<GuiSnapcastCommand> {
    let (client, _) = frame.client(dragged)?;
    let target = drop_group(frame, anchor)?;
    let ids = if marked.iter().any(|marked| marked == &client.id) {
        marked.to_vec()
    } else {
        vec![client.id.clone()]
    };
    // Every Snapclient already in the target group: the command would only
    // repaint the same grouping.
    let already_there = frame.group_by_id(&target).is_some_and(|group| {
        ids.iter()
            .all(|id| group.clients.iter().any(|client| &client.id == id))
    });
    if already_there {
        return None;
    }
    Some(GuiSnapcastCommand::MoveClients {
        ids,
        target: SnapcastMoveTarget::Group(target),
    })
}

/// The group a drop on `anchor` moves into: the group row it lands on, or the
/// group of the Snapclient row it lands on. A drop on any other row, and a drop
/// below every row, moves nothing.
fn drop_group(frame: &GuiSnapcastFrame, anchor: &GuiRowAnchor) -> Option<String> {
    let key = match anchor {
        GuiRowAnchor::Before(key) | GuiRowAnchor::After(key) | GuiRowAnchor::Onto(key) => key,
        GuiRowAnchor::End => return None,
    };
    frame
        .group(key)
        .map(|group| group.id.clone())
        .or_else(|| frame.client(key).map(|(_, group)| group.id.clone()))
}
