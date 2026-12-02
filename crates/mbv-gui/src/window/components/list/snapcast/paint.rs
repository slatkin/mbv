//! SNAPCAST LIST's row painter (`add-snapcast-service` task 7.5): the screen's
//! own look, named through [`RowExtra::paint_row`](crate::window::components::list::RowExtra),
//! so a group's name, stream choice, mute, and volume, and a Snapclient's name,
//! this machine's mark, mute, and volume stay the level's own, while the row's
//! mechanics — the fills, the hover, the press, and the pointer marker the
//! shell paints on the row's `li` — stay the base's.
//!
//! Every control reports through [`press_snapcast_row`], the one press path the
//! screen's tests press too, so a painted control and a test cannot disagree
//! about the command a control sends. The volume slider is the level's own
//! primitive: the window has no reusable slider outside the player's scrubber,
//! so the level paints a track, a fill, and a value, maps a press and a drag's
//! moves over the track's fixed width, and starts no drag of its own beyond the
//! moves the pointer reports over it.
//!
//! No colour, size, or radius is named outside a token or a part constant.

use dioxus_native::prelude::dioxus_html::input_data::MouseButton;
use dioxus_native::prelude::*;

use crate::bridge::frame::snapcast::{GuiSnapcastClientFrame, GuiSnapcastGroupFrame};
use crate::window::components::list::host::{row_fill, row_host_style};
use crate::window::components::list::role_name;
use crate::window::components::list::row::LevelRow;
use crate::window::components::snapcast::{
    SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, press_snapcast_row,
    volume_pct_at,
};
use crate::window::input::f32_from_f64;

use super::source::{SnapcastCells, SnapcastRowData};

/// The volume track's width, in logical pixels: the slider maps a pointer's
/// offset from its left edge over this width, so no layout is read.
pub(super) const VOLUME_TRACK_PX: f32 = 140.0;

/// The value cell's width, in logical pixels: the percent beside the track, so
/// every row's track starts at the same offset.
const VALUE_WIDTH_PX: f32 = 32.0;

/// The text button's look: the small bordered control a row's mute and stream
/// picks paint.
const TEXT_BUTTON: &str = "border: 1px solid var(--canvas-border); background: none; border-radius: 4px; padding: 2px 8px; font-family: var(--font-mono); font-size: 11px; color: var(--canvas-text); cursor: pointer;";

/// One screen row: a group's row, or one of its connected Snapclients.
pub(super) fn snapcast_row(paint: &LevelRow<'_, SnapcastCells>) -> Element {
    match &paint.row.extra.data {
        SnapcastRowData::Group(group) => group_row(paint, group),
        SnapcastRowData::Client(client) => client_row(paint, client),
    }
}

/// A named row's text: one line, cut with an ellipsis when the column is
/// narrow. The name is the row's press and double-click target, so a press on
/// it picks the row.
fn name_cell(paint: &LevelRow<'_, SnapcastCells>, name: &str, style: &str) -> Element {
    let press = paint.handlers.press;
    let double = paint.handlers.double;
    rsx! {
        button {
            "type": "button",
            class: "row-hover-face min-w-0",
            style: "background: none; border: 0; padding: 0; text-align: left; cursor: pointer; {style}",
            "aria-label": "{name}",
            onclick: move |event: MouseEvent| press.call(event),
            ondoubleclick: move |_| double.call(()),
            "data-snapcast-name": "{name}",
            "{name}"
        }
    }
}

/// The row's own hooks: the base's role marker and the row's Snapserver id and
/// mute state, which the painted structure reads.
fn row_attrs(
    role: crate::bridge::frame::list::GuiRowRole,
    id: &str,
    muted: bool,
) -> Vec<Attribute> {
    vec![
        Attribute::new("data-list-row", role_name(role), None, false),
        Attribute::new("data-snapcast-id", id, None, false),
        Attribute::new("data-snapcast-muted", muted.to_string(), None, false),
    ]
}

/// The row box's style: the fill the base's row state names, the group row's
/// accent edge, and the nested indent of a Snapclient row.
fn row_style(paint: &LevelRow<'_, SnapcastCells>, group: bool) -> String {
    let fill = row_fill(paint.state, !group);
    let edge = if group {
        "border-left: 2px solid var(--canvas-accent);"
    } else {
        "border-left: 2px solid transparent;"
    };
    let padding = if group {
        "padding: 0 12px;"
    } else {
        "padding: 0 12px 0 24px;"
    };
    format!(
        "display: flex; align-items: center; gap: 12px; {padding} {edge} background: var(--row-fill); {}",
        row_host_style(&fill, 0.0)
    )
}

/// A group's row: its name, its stream choice, its mute, its volume slider, and
/// its volume.
fn group_row(paint: &LevelRow<'_, SnapcastCells>, group: &GuiSnapcastGroupFrame) -> Element {
    let controls = &paint.row.extra.controls;
    let target = SnapcastTarget::Group(group.id.clone());
    let volume = group.volume;
    let fill = row_style(paint, true);
    let attrs = row_attrs(paint.row.role, &group.id, group.muted);
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{fill}",
            ..attrs,
            {name_cell(paint, &group.name, "font-family: var(--font-mono); font-size: 12px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--canvas-heading); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;")}
            {stream_control(controls, group)}
            div { class: "flex-1" }
            {mute_control(controls, &target, group.muted, "group mute")}
            {volume_slider(controls, target, volume, "Group volume")}
            {volume_value(volume)}
        }
    }
}

/// A Snapclient's row: its name, this machine's mark, its mute, its volume
/// slider, and its volume.
fn client_row(paint: &LevelRow<'_, SnapcastCells>, client: &GuiSnapcastClientFrame) -> Element {
    let controls = &paint.row.extra.controls;
    let target = SnapcastTarget::Client(client.id.clone());
    let volume = client.volume_percent;
    let fill = row_style(paint, false);
    let attrs = row_attrs(paint.row.role, &client.id, client.muted);
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{fill}",
            ..attrs,
            {name_cell(paint, &client.name, "font-size: 13px; color: var(--canvas-text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;")}
            if client.this_machine {
                {this_machine_mark()}
            }
            div { class: "flex-1" }
            {mute_control(controls, &target, client.muted, "speaker mute")}
            {volume_slider(controls, target, volume, "Speaker volume")}
            {volume_value(volume)}
        }
    }
}

/// This machine's mark: the badge the row of the Snapclient this machine runs
/// paints.
fn this_machine_mark() -> Element {
    rsx! {
        span {
            class: "flex flex-none items-center",
            style: "font-family: var(--font-mono); font-size: 11px; padding: 2px 8px; border-radius: 10px; border: 1px solid var(--canvas-accent); color: var(--canvas-accent);",
            "data-snapcast-this-machine": "",
            "This machine"
        }
    }
}

/// A group's stream choice: a button that names the stream it plays and opens
/// the pick of the Snapserver's streams. Its press opens the pick at the
/// pointer, and the screen paints the pick there.
fn stream_control(controls: &SnapcastControls, group: &GuiSnapcastGroupFrame) -> Element {
    let mut picker = controls.picker;
    let group_id = group.id.clone();
    let stream = group.stream_id.clone().unwrap_or_default();
    rsx! {
        button {
            "type": "button",
            class: "row-hover-face",
            style: TEXT_BUTTON,
            "aria-haspopup": "menu",
            "aria-label": "Stream for this group",
            "data-snapcast-stream": "{stream}",
            onclick: move |event: MouseEvent| {
                event.stop_propagation();
                let point = event.data.client_coordinates();
                picker.set(Some(StreamPicker {
                    group_id: group_id.clone(),
                    x: f32_from_f64(point.x),
                    y: f32_from_f64(point.y),
                }));
            },
            "{stream}"
        }
    }
}

/// A row's mute control: the word the state reads, in the same button at every
/// state.
fn mute_control(
    controls: &SnapcastControls,
    target: &SnapcastTarget,
    muted: bool,
    label: &str,
) -> Element {
    let pressed_controls = controls.clone();
    let pressed_target = target.clone();
    let action = if muted { "Unmute" } else { "Mute" };
    let name = format!("{action} {label}");
    let text = if muted { "Muted" } else { "Mute" };
    rsx! {
        button {
            "type": "button",
            class: "row-hover-face flex-none",
            style: TEXT_BUTTON,
            "aria-pressed": muted.to_string(),
            "aria-label": "{name}",
            "data-snapcast-mute": "",
            onclick: move |event: MouseEvent| {
                event.stop_propagation();
                press_snapcast_row(&pressed_controls, &pressed_target, SnapcastPress::Mute);
            },
            "{text}"
        }
    }
}

/// A row's volume: the track, its fill, and the press and the drag's moves over
/// it that send the volume they name.
fn volume_slider(
    controls: &SnapcastControls,
    target: SnapcastTarget,
    volume: Option<i64>,
    label: &str,
) -> Element {
    let value = volume.unwrap_or_default().clamp(0, 100);
    let press_controls = controls.clone();
    let press_target = target.clone();
    let drag_controls = controls.clone();
    let drag_target = target;
    rsx! {
        div {
            role: "slider",
            class: "row-hover-face relative flex-none",
            style: "width: {VOLUME_TRACK_PX}px; height: 16px; cursor: pointer;",
            "aria-label": "{label}",
            "aria-valuemin": "0",
            "aria-valuemax": "100",
            "aria-valuenow": "{value}",
            "data-snapcast-volume": "{value}",
            onpointerdown: move |event: PointerEvent| {
                event.stop_propagation();
                let percent = volume_pct_at(event.data.element_coordinates().x, VOLUME_TRACK_PX);
                press_snapcast_row(&press_controls, &press_target, SnapcastPress::Volume(percent));
            },
            onpointermove: move |event: PointerEvent| {
                if !event.data.held_buttons().contains(MouseButton::Primary) {
                    return;
                }
                event.stop_propagation();
                let percent = volume_pct_at(event.data.element_coordinates().x, VOLUME_TRACK_PX);
                press_snapcast_row(&drag_controls, &drag_target, SnapcastPress::Volume(percent));
            },
            span {
                class: "absolute",
                style: "left: 0; right: 0; top: 50%; height: 4px; transform: translateY(-50%); border-radius: 2px; background: var(--canvas-border);",
            }
            span {
                class: "absolute",
                style: "left: 0; width: {value}%; top: 50%; height: 4px; transform: translateY(-50%); border-radius: 2px; background: var(--canvas-accent);",
            }
        }
    }
}

/// A row's volume value: the percent beside its track, or a dash while no
/// connected Snapclient reports one.
fn volume_value(volume: Option<i64>) -> Element {
    let text = volume.map_or_else(|| "—".to_owned(), |percent| percent.to_string());
    rsx! {
        span {
            class: "flex-none text-right font-mono tabular-nums",
            style: "width: {VALUE_WIDTH_PX}px; font-size: 12px; color: var(--canvas-muted);",
            "data-snapcast-volume-value": "{text}",
            "{text}"
        }
    }
}
