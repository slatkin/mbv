//! The Snapcast screen's window-local keys (`add-snapcast-service` design D8,
//! task 7.8; spec `gui-snapcast-screen` *Every screen action is reachable from
//! the keyboard*): the keys the screen answers over its own rows, routed by the
//! window before the Library steps and the core. They are not rebindable — no
//! keybind action carries them — and they act only while the screen's frame
//! section is present.
//!
//! One picked row covers the group rows, the Snapclient rows, the stream rows,
//! the offline Snapclient rows, and the Offline section's header. Up and Down
//! move the pick; `m` toggles the picked group's or Snapclient's mute; `s`
//! opens the picked group's stream pick, the same card the row's stream control
//! opens, so the key path shows each stream's status and radio mark; `F2`
//! starts an inline rename; the mark key (Space, the row-local multi-select key
//! the Library list's rows take) marks or unmarks a Snapclient; Enter opens the
//! picked row's menu, opens or closes the Offline section over its header, or —
//! while Snapcast is Not configured — runs the screen's setup action. Esc
//! closes the stream pick or the row menu, or cancels the rename. Volume and
//! latency have no key of their own: Tab reaches their sliders as a native
//! range control, so `Tab` is left to the DOM.
//!
//! Every press here goes through the one press path the painted controls use
//! ([`press_snapcast_row`]), so a key and a pointer send the same command, and
//! every row is addressed by its stable key, never by a position.

use mbv_core::service_runtime::ServiceState;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastGroupFrame,
};
use crate::bridge::keys::DomKey;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::components::list::{menu_row_keys, rename_start, snapcast_list_id};
use crate::window::input::{KeyOutcome, bare};
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;

use super::controls::{
    RowMenu, SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, cancel_rename,
    commit_rename, press_snapcast_row,
};

/// The row the pick names, resolved against the frame: a row the pick may
/// cover and the keys may act on.
enum Picked<'a> {
    /// One group row.
    Group(&'a GuiSnapcastGroupFrame),
    /// One Snapclient row, under its group or in the Offline section.
    Client {
        client: &'a GuiSnapcastClientFrame,
        offline: bool,
    },
    /// One stream row.
    Stream,
    /// The Offline section's header.
    OfflineHeader,
}

/// Route one key over the Snapcast screen (design D8). `None` while the screen
/// answers nothing, so the key reaches the core as any other key does.
#[must_use]
pub(crate) fn route_snapcast_key(
    key: &DomKey,
    frame: &GuiSnapcastFrame,
    controls: &SnapcastControls,
    lists: &ListStates,
    anchor: MenuAnchor,
) -> Option<KeyOutcome> {
    // An open rename owns the keyboard: Enter sends the typed name, Esc
    // cancels it, and every other key is the field's (the `Text` answer lets
    // the focused field type it and keeps the core's keybinds off it).
    if controls.rename.peek().is_some() {
        return Some(match key.key.as_str() {
            "Escape" if bare(key) => {
                cancel_rename(controls);
                KeyOutcome::Handled
            }
            "Enter" if bare(key) => {
                commit_open_rename(frame, controls);
                KeyOutcome::Handled
            }
            _ => KeyOutcome::Text,
        });
    }
    // An open row menu owns the keyboard: Esc closes it, and every other key is
    // its latency value field's. A key the menu does not answer must not reach
    // the screen's pick or the core's keybinds under the open card.
    if controls.row_menu.peek().is_some() {
        if key.key == "Escape" && bare(key) {
            close_row_menu(controls, anchor);
        }
        return Some(if key.key == "Escape" && bare(key) {
            KeyOutcome::Handled
        } else {
            KeyOutcome::Text
        });
    }
    // The setup action (spec *The keyboard runs the setup action*): while
    // Snapcast is Not configured the only action the screen has is its setup
    // route. The other not-Ready states show a fact and offer nothing.
    if frame.state != ServiceState::Ready {
        if frame.state == ServiceState::NotConfigured && key.key == "Enter" && bare(key) {
            controls.command.call(GuiSnapcastCommand::OpenSetup);
            return Some(KeyOutcome::Handled);
        }
        return tab_key(key);
    }
    // An open stream pick owns the keyboard: Up and Down move its cursor,
    // Enter picks the stream it rests on, and Esc closes it. Every other key is
    // the DOM's, so the screen's pick does not move under the open card.
    let open_picker = controls.picker.peek().clone();
    if let Some(open) = open_picker {
        return Some(stream_picker_key(key, frame, controls, &open));
    }
    // Tab reaches the screen's sliders as a native range control does: the
    // forwarder must not prevent its default, or the focus move never runs.
    if let Some(outcome) = tab_key(key) {
        return Some(outcome);
    }
    if !bare(key) {
        return None;
    }
    let id = snapcast_list_id();
    let picked = lists.state(&id).selected;
    let offline_open = *controls.offline_open.peek();
    if let Some(step) = list_pick_move(key) {
        let keys = pick_keys(frame, offline_open);
        return move_pick(lists, &id, &keys, picked.as_ref(), step).then_some(KeyOutcome::Handled);
    }
    let picked_key = picked?;
    let row = picked_row(frame, &picked_key, offline_open)?;
    let acted = match key.key.as_str() {
        "m" => mute_picked(controls, &row),
        "s" => stream_picked(frame, controls, &row),
        "F2" => start_rename(frame, controls, &picked_key),
        // The row-local multi-select key the Library list's rows take.
        " " => mark_picked(controls, &row),
        "Enter" => enter_picked(frame, controls, &row, &picked_key),
        _ => false,
    };
    acted.then_some(KeyOutcome::Handled)
}

/// The Tab answer while the screen shows: the DOM's focus move must run, so the
/// key is the field's (`Text`) and the forwarder prevents no default. Every
/// other key passes.
fn tab_key(key: &DomKey) -> Option<KeyOutcome> {
    (key.key == "Tab" && bare(key)).then_some(KeyOutcome::Text)
}

/// The pick's step for one key: Down and Up move the pick by one row.
fn list_pick_move(key: &DomKey) -> Option<isize> {
    match key.key.as_str() {
        "ArrowDown" => Some(1),
        "ArrowUp" => Some(-1),
        _ => None,
    }
}

/// The rows the pick covers, in paint order (spec *The pick covers group rows,
/// Snapclient rows, stream rows, offline Snapclient rows, and the Offline
/// section's header*): each group over its connected Snapclients, the streams,
/// then the Offline section's header and, while the window opened it, its
/// disconnected Snapclients.
fn pick_keys(frame: &GuiSnapcastFrame, offline_open: bool) -> Vec<GuiRowKey> {
    let mut keys = Vec::new();
    for group in &frame.groups {
        keys.push(group.key.clone());
        keys.extend(group.clients.iter().map(|client| client.key.clone()));
    }
    keys.extend(frame.streams.iter().map(|stream| stream.key.clone()));
    if frame.offline.count > 0 {
        keys.push(frame.offline.key.clone());
        if offline_open {
            keys.extend(
                frame
                    .offline
                    .clients
                    .iter()
                    .map(|client| client.key.clone()),
            );
        }
    }
    keys
}

/// Move the pick one row through `keys`, and whether it moved. With no row
/// picked, Down takes the first row and Up the last; at either end the pick
/// stays on the end row.
fn move_pick(
    lists: &ListStates,
    id: &GuiListId,
    keys: &[GuiRowKey],
    picked: Option<&GuiRowKey>,
    step: isize,
) -> bool {
    if keys.is_empty() {
        return false;
    }
    let last = keys.len().saturating_sub(1);
    let index = match picked.and_then(|picked| keys.iter().position(|key| key == picked)) {
        Some(index) => index.saturating_add_signed(step).min(last),
        None if step > 0 => 0,
        None => last,
    };
    let Some(key) = keys.get(index) else {
        return false;
    };
    lists.select(id, Some(key.clone()));
    true
}

/// The picked row, resolved against the frame: `None` for a key no painted row
/// carries, and for an offline Snapclient row while the Offline section is
/// closed.
fn picked_row<'a>(
    frame: &'a GuiSnapcastFrame,
    key: &GuiRowKey,
    offline_open: bool,
) -> Option<Picked<'a>> {
    if let Some(group) = frame.groups.iter().find(|group| &group.key == key) {
        return Some(Picked::Group(group));
    }
    for group in &frame.groups {
        if let Some(client) = group.clients.iter().find(|client| &client.key == key) {
            return Some(Picked::Client {
                client,
                offline: false,
            });
        }
    }
    if frame.streams.iter().any(|stream| &stream.key == key) {
        return Some(Picked::Stream);
    }
    if frame.offline.count > 0 && &frame.offline.key == key {
        return Some(Picked::OfflineHeader);
    }
    if !offline_open {
        return None;
    }
    frame
        .offline
        .clients
        .iter()
        .find(|client| &client.key == key)
        .map(|client| Picked::Client {
            client,
            offline: true,
        })
}

/// `m`: flip the picked group's or connected Snapclient's mute. An offline
/// Snapclient has no mute of its own while it is disconnected, so the key
/// sends nothing there.
fn mute_picked(controls: &SnapcastControls, row: &Picked<'_>) -> bool {
    let target = match row {
        Picked::Group(group) => SnapcastTarget::Group(group.id.clone()),
        Picked::Client {
            client,
            offline: false,
        } => SnapcastTarget::Client(client.id.clone()),
        Picked::Client { offline: true, .. } | Picked::Stream | Picked::OfflineHeader => {
            return false;
        }
    };
    press_snapcast_row(controls, &target, SnapcastPress::Mute);
    true
}

/// `s`: open the picked group's stream pick at the window's origin, with its
/// cursor on the stream the group plays. The pick is the card the row's stream
/// control opens, so the key path shows each stream's status and radio mark. A
/// Snapclient row, a stream row, and the Offline header carry no stream, and a
/// Snapserver that lists no stream has none to pick.
fn stream_picked(frame: &GuiSnapcastFrame, controls: &SnapcastControls, row: &Picked<'_>) -> bool {
    let Picked::Group(group) = row else {
        return false;
    };
    if frame.streams.is_empty() {
        return false;
    }
    let selected = group
        .stream_id
        .as_deref()
        .and_then(|id| frame.streams.iter().position(|stream| stream.id == id))
        .unwrap_or(0);
    let mut picker = controls.picker;
    picker.set(Some(StreamPicker {
        group_id: group.id.clone(),
        x: 0.0,
        y: 0.0,
        selected,
    }));
    true
}

/// One key over the open stream pick: Esc closes it, Up and Down move its
/// cursor inside the Snapserver's streams, and Enter picks the stream it rests
/// on and closes the pick. Every other key stays the DOM's.
fn stream_picker_key(
    key: &DomKey,
    frame: &GuiSnapcastFrame,
    controls: &SnapcastControls,
    open: &StreamPicker,
) -> KeyOutcome {
    if key.key == "Escape" && bare(key) {
        close_stream_picker(controls);
        return KeyOutcome::Handled;
    }
    if !bare(key) {
        return KeyOutcome::Text;
    }
    match key.key.as_str() {
        "ArrowDown" => {
            move_stream_cursor(frame, controls, open, 1);
            KeyOutcome::Handled
        }
        "ArrowUp" => {
            move_stream_cursor(frame, controls, open, -1);
            KeyOutcome::Handled
        }
        "Enter" => {
            pick_stream(frame, controls, open);
            KeyOutcome::Handled
        }
        _ => KeyOutcome::Text,
    }
}

/// Move the open pick's cursor one stream, held inside the Snapserver's list.
fn move_stream_cursor(
    frame: &GuiSnapcastFrame,
    controls: &SnapcastControls,
    open: &StreamPicker,
    step: isize,
) {
    let last = frame.streams.len().saturating_sub(1);
    let selected = open.selected.saturating_add_signed(step).min(last);
    if selected == open.selected {
        return;
    }
    let mut picker = controls.picker;
    picker.set(Some(StreamPicker {
        selected,
        ..open.clone()
    }));
}

/// Enter over the open pick: send the group's new stream and close the pick. A
/// stream the Snapserver no longer lists sends nothing.
fn pick_stream(frame: &GuiSnapcastFrame, controls: &SnapcastControls, open: &StreamPicker) {
    if let Some(stream) = frame.streams.get(open.selected) {
        let target = SnapcastTarget::Group(open.group_id.clone());
        press_snapcast_row(controls, &target, SnapcastPress::Stream(&stream.id));
    }
    close_stream_picker(controls);
}

/// Close the open stream pick.
fn close_stream_picker(controls: &SnapcastControls) {
    let mut picker = controls.picker;
    picker.set(None);
}

/// `F2`: open the picked group's or Snapclient's inline rename draft. A stream
/// row and the Offline header keep no name of their own, so the key sends
/// nothing there.
fn start_rename(frame: &GuiSnapcastFrame, controls: &SnapcastControls, key: &GuiRowKey) -> bool {
    let Some(draft) = rename_start(frame, key) else {
        return false;
    };
    let mut rename = controls.rename;
    rename.set(Some(draft));
    true
}

/// Enter over the open rename: send the typed name and close the draft. The
/// draft's row decides the target, so the name goes to the row the draft names.
fn commit_open_rename(frame: &GuiSnapcastFrame, controls: &SnapcastControls) {
    let Some(draft) = controls.rename.peek().clone() else {
        return;
    };
    let Some(target) = rename_target(frame, &draft.key) else {
        cancel_rename(controls);
        return;
    };
    let _ = commit_rename(controls, &target);
}

/// The target a rename draft names: its group or Snapclient row.
fn rename_target(frame: &GuiSnapcastFrame, key: &GuiRowKey) -> Option<SnapcastTarget> {
    match picked_row(frame, key, true)? {
        Picked::Group(group) => Some(SnapcastTarget::Group(group.id.clone())),
        Picked::Client { client, .. } => Some(SnapcastTarget::Client(client.id.clone())),
        Picked::Stream | Picked::OfflineHeader => None,
    }
}

/// Space, the row-local multi-select key: mark the picked Snapclient, or unmark
/// it while it is marked. The set is the window's (`SnapcastControls::marked`),
/// in mark order, so a move or a drag takes every marked Snapclient.
fn mark_picked(controls: &SnapcastControls, row: &Picked<'_>) -> bool {
    let Picked::Client { client, .. } = row else {
        return false;
    };
    let mut marked = controls.marked;
    let mut held = marked.peek().clone();
    match held.iter().position(|id| id == &client.id) {
        Some(index) => {
            held.remove(index);
        }
        None => held.push(client.id.clone()),
    }
    marked.set(held);
    true
}

/// Enter: open the picked row's menu, or open or close the Offline section over
/// its header. A group row carries no menu (its stream and mute have their own
/// controls), so Enter over one sends nothing.
fn enter_picked(
    frame: &GuiSnapcastFrame,
    controls: &SnapcastControls,
    row: &Picked<'_>,
    key: &GuiRowKey,
) -> bool {
    if matches!(row, Picked::OfflineHeader) {
        let mut open = controls.offline_open;
        let next = !*open.peek();
        open.set(next);
        return true;
    }
    if !menu_row_keys(frame).contains(key) {
        return false;
    }
    open_row_menu(controls, key);
    true
}

/// Open the picked row's menu at the window's origin: a key carries no pointer
/// point, so the card hangs at the window's top-left corner.
fn open_row_menu(controls: &SnapcastControls, key: &GuiRowKey) {
    let mut menu = controls.row_menu;
    menu.set(Some(RowMenu {
        key: key.clone(),
        x: 0.0,
        y: 0.0,
    }));
    let mut draft = controls.latency_draft;
    draft.set(None);
}

/// Close the open row menu, its latency draft, and the pointer anchor a press
/// opened it at, so a later paint turns nothing up.
fn close_row_menu(controls: &SnapcastControls, anchor: MenuAnchor) {
    let mut menu = controls.row_menu;
    menu.set(None);
    let mut draft = controls.latency_draft;
    draft.set(None);
    anchor.close();
}
