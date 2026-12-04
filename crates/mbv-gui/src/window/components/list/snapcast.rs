//! SNAPCAST LIST (`add-snapcast-service` task 7.5): the Snapcast screen's list
//! level. It extends LIST BASE with the rows only the screen has — a group row
//! over its Snapclient rows — and names its own row painter: a group's name,
//! stream choice, mute, and volume, and a Snapclient's name, this machine's
//! mark, mute, and volume.
//!
//! The level reads the screen's own section frame rather than a neutral
//! [`GuiListFrame`](crate::bridge::frame::list::GuiListFrame), because a
//! Snapcast row's controls are the screen's: each one sends the row's
//! `GuiSnapcastCommand`, which no neutral list act carries. The rows ride the
//! base's viewport, fills, hover, and pointer markers all the same, and the
//! pick is the window's (`ListStates`, design D11 of the GUI client design), so
//! the level sends no act to the core.
//!
//! Selection and hover are task 7.5's; the row menu, the inline rename, the
//! marks, and the drag are task 7.7's; the window's local keys are task 7.8's.

mod acts;
mod card;
mod header;
mod heights;
mod menu;
mod paint;
mod rows;
mod source;
#[cfg(test)]
mod tests;
mod view;

/// The rename draft a key or a double-click opens on a group or a Snapclient
/// row (task 7.7), so the window's `F2` opens the act a press opens.
pub(crate) use acts::rename_start;
/// The keys of the rows that have a menu, for the window's Enter key
/// (`add-snapcast-service` task 7.8): the key opens the picked row's menu only
/// where a press could.
pub(crate) use menu::menu_row_keys;
pub(crate) use view::{SnapcastView, snapcast_list_id};
