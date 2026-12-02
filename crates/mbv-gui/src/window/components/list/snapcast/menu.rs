//! SNAPCAST LIST's row menu (`add-snapcast-service` task 7.7, design D6, D8;
//! `design-slider.md` S7): the card a Snapclient row or a stream row opens.
//!
//! A Snapclient's menu holds its latency — a slider from 0 to 500 ms with an
//! editable value, so a drag sends while the audio plays and a typed value is
//! sent on Enter — the groups the Snapclient can move to and a group of its
//! own, and, for an offline Snapclient only, Delete. A stream's menu holds the
//! play controls its properties allow, and a group row has no menu.
//!
//! The window owns the open menu (design D8): the view records the row and the
//! press's point, and this module paints the card there. Every press reports
//! through [`press_snapcast_row`], the one path the screen's tests press too,
//! and the card stops every press inside it, so the menu stays open while the
//! user adjusts the latency (design D6).

use dioxus_native::prelude::*;

use mbv_client_core::StreamControlCommand;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastStreamFrame,
};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuTone};
use crate::window::components::popup::menu::{Menu, MenuLook, MenuRange};
use crate::window::components::snapcast::{
    LATENCY_MAX_MS, LATENCY_MIN_MS, RowMenu, SnapcastControls, SnapcastPress, SnapcastTarget,
    commit_latency, latency_draft, latency_ms, latency_slider_ms, press_snapcast_row,
    stream_control_label,
};
use crate::window::sections::SectionRef;

/// The one action a row menu entry runs.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RowMenuAct {
    /// Move the Snapclient into a group.
    Move(String),
    /// Move the Snapclient into a group of its own.
    OwnGroup,
    /// Raise the removal confirmation.
    Delete,
    /// Send one play control to the stream.
    StreamControl(StreamControlCommand),
}

/// The row an open menu names, resolved against the frame: a connected
/// Snapclient, an offline one, or a stream with a control to offer.
enum RowMenuRow<'a> {
    /// A Snapclient row, and whether the server lists it as disconnected.
    Client {
        client: &'a GuiSnapcastClientFrame,
        offline: bool,
    },
    /// A stream row that allows at least one play control.
    Stream(&'a GuiSnapcastStreamFrame),
}

/// The row one key names, `None` for a row with no menu: a group row, the
/// Streams heading, the Offline header, or a stream that allows no control.
fn resolve<'a>(frame: &'a GuiSnapcastFrame, key: &GuiRowKey) -> Option<RowMenuRow<'a>> {
    if let Some(stream) = frame.streams.iter().find(|stream| &stream.key == key) {
        return (!stream.controls.is_empty()).then_some(RowMenuRow::Stream(stream));
    }
    for group in &frame.groups {
        if let Some(client) = group.clients.iter().find(|client| &client.key == key) {
            return Some(RowMenuRow::Client {
                client,
                offline: false,
            });
        }
    }
    frame
        .offline
        .clients
        .iter()
        .find(|client| &client.key == key)
        .map(|client| RowMenuRow::Client {
            client,
            offline: true,
        })
}

/// The keys of the rows that have a menu: every Snapclient row, connected or
/// offline, and each stream row that allows a control. The view opens the menu
/// on the base's `Menu` act only for one of these.
pub(crate) fn menu_row_keys(frame: &GuiSnapcastFrame) -> Vec<GuiRowKey> {
    let clients = frame
        .groups
        .iter()
        .flat_map(|group| &group.clients)
        .chain(&frame.offline.clients);
    let streams = frame
        .streams
        .iter()
        .filter(|stream| !stream.controls.is_empty());
    clients
        .map(|client| client.key.clone())
        .chain(streams.map(|stream| stream.key.clone()))
        .collect()
}

/// The open row menu: the card at the press's point, its entries, and, for a
/// connected Snapclient, its latency row.
pub(super) fn row_menu(
    frame: &SectionRef<GuiSnapcastFrame>,
    controls: &SnapcastControls,
    open: &RowMenu,
) -> Option<Element> {
    let row = resolve(frame, &open.key)?;
    let (label, entries, acts, range, target) = match row {
        RowMenuRow::Client { client, offline } => {
            let (label, entries, acts, range) = client_menu(frame, controls, client, offline);
            (
                label,
                entries,
                acts,
                range,
                SnapcastTarget::Client(client.id.clone()),
            )
        }
        RowMenuRow::Stream(stream) => {
            let (label, entries, acts, range) = stream_menu(stream);
            (
                label,
                entries,
                acts,
                range,
                SnapcastTarget::Stream(stream.id.clone()),
            )
        }
    };
    let select_controls = controls.clone();
    let mut close_menu = controls.row_menu;
    let mut draft = controls.latency_draft;
    let on_select = Callback::new(move |index: usize| {
        if let Some(act) = acts.get(index) {
            run_act(&select_controls, &target, act);
        }
        close_menu.set(None);
        draft.set(None);
    });
    let stop = Callback::new(|()| {});
    let placement = PopupPlacement {
        top: Some(format!("{}px", open.y)),
        left: Some(format!("{}px", open.x)),
        ..PopupPlacement::default()
    };
    Some(rsx! {
        div {
            class: "fixed",
            style: "left: 0; top: 0; width: 0; height: 0; z-index: 30;",
            onpointerdown: move |event: PointerEvent| event.stop_propagation(),
            Menu {
                look: MenuLook::RowActions,
                placement,
                entries,
                range,
                on_select: Some(on_select),
                on_press: Some(stop),
                label: Some(label),
            }
        }
    })
}

/// A Snapclient's menu: its latency and the groups it can move to while it is
/// connected, and Delete while it is offline (the mockups' `RowMenu` and
/// `States`).
fn client_menu(
    frame: &SectionRef<GuiSnapcastFrame>,
    controls: &SnapcastControls,
    client: &GuiSnapcastClientFrame,
    offline: bool,
) -> (String, Vec<MenuEntry>, Vec<RowMenuAct>, Option<MenuRange>) {
    if offline {
        return (
            client.name.clone(),
            vec![destructive_entry("Delete")],
            vec![RowMenuAct::Delete],
            None,
        );
    }
    let mut entries = Vec::new();
    let mut acts = Vec::new();
    for group in &frame.groups {
        if group.id == client.group_id {
            continue;
        }
        entries.push(plain_entry(&group.name));
        acts.push(RowMenuAct::Move(group.id.clone()));
    }
    entries.push(plain_entry("A group of its own"));
    acts.push(RowMenuAct::OwnGroup);
    let range = latency_range(controls, client);
    (client.name.clone(), entries, acts, Some(range))
}

/// The latency row: the Snapserver's value, or the value the window holds
/// while the user drags or types it.
fn latency_range(controls: &SnapcastControls, client: &GuiSnapcastClientFrame) -> MenuRange {
    let server = client.latency_ms.unwrap_or_default();
    let draft = controls.latency_draft.peek().clone();
    let held = draft.as_deref().and_then(latency_ms);
    let value = held.unwrap_or(server);
    let target = SnapcastTarget::Client(client.id.clone());
    let slide_controls = controls.clone();
    let slide_target = target.clone();
    let mut slide_draft = controls.latency_draft;
    let on_slide = Callback::new(move |ms: i64| {
        slide_draft.set(Some(ms.to_string()));
        press_snapcast_row(
            &slide_controls,
            &slide_target,
            SnapcastPress::SetLatency(ms),
        );
    });
    let mut input_draft = controls.latency_draft;
    let on_input = Callback::new(move |text: String| input_draft.set(Some(latency_draft(&text))));
    let commit_controls = controls.clone();
    let commit_target = target;
    let commit_draft = controls.latency_draft;
    let on_commit = Callback::new(move |()| {
        let text = commit_draft.peek().clone().unwrap_or_default();
        commit_latency(&commit_controls, &commit_target, &text);
    });
    let mut cancel_draft = controls.latency_draft;
    let on_cancel = Callback::new(move |()| cancel_draft.set(None));
    MenuRange {
        label: "Latency".to_owned(),
        value: latency_slider_ms(value),
        min: LATENCY_MIN_MS,
        max: LATENCY_MAX_MS,
        text: held.map_or_else(|| server.to_string(), |ms| ms.to_string()),
        unit: "ms".to_owned(),
        on_slide,
        on_input,
        on_commit: Some(on_commit),
        on_cancel: Some(on_cancel),
    }
}

/// A stream's menu: one entry per play control its properties allow, in paint
/// order.
fn stream_menu(
    stream: &GuiSnapcastStreamFrame,
) -> (String, Vec<MenuEntry>, Vec<RowMenuAct>, Option<MenuRange>) {
    let entries = stream
        .controls
        .iter()
        .map(|command| plain_entry(stream_control_label(*command)))
        .collect();
    let acts = stream
        .controls
        .iter()
        .map(|command| RowMenuAct::StreamControl(*command))
        .collect();
    (stream.id.clone(), entries, acts, None)
}

/// Run one entry's action on its row.
fn run_act(controls: &SnapcastControls, target: &SnapcastTarget, act: &RowMenuAct) {
    let press = match act {
        RowMenuAct::Move(group_id) => SnapcastPress::MoveTo(Some(group_id)),
        RowMenuAct::OwnGroup => SnapcastPress::MoveTo(None),
        RowMenuAct::Delete => SnapcastPress::Delete,
        RowMenuAct::StreamControl(command) => SnapcastPress::StreamControl(*command),
    };
    press_snapcast_row(controls, target, press);
}

/// An ordinary entry.
fn plain_entry(label: &str) -> MenuEntry {
    MenuEntry {
        label: label.to_owned(),
        ..MenuEntry::default()
    }
}

/// The destructive entry the menu paints under a divider.
fn destructive_entry(label: &str) -> MenuEntry {
    MenuEntry {
        label: label.to_owned(),
        tone: MenuTone::Destructive,
        ..MenuEntry::default()
    }
}
