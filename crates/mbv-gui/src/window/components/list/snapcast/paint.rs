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

use mbv_client_core::StreamControlCommand;

use crate::art::{GuiArtRef, art_url, card_path};
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastGroupFrame, GuiSnapcastOfflineFrame, GuiSnapcastStreamFrame,
};
use crate::window::components::art_image::ArtImage;
use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint};
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::list::host::{row_fill, row_host_style};
use crate::window::components::list::role_name;
use crate::window::components::list::row::{LevelRow, RowFill};
use crate::window::components::snapcast::last_seen::NEVER_SEEN;
use crate::window::components::snapcast::{
    SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, cancel_rename, commit_rename,
    press_snapcast_row, stream_control_label, volume_pct_at,
};
use crate::window::input::{f32_from_f64, slider_key_step};
use crate::window::list_states::RenameDraft;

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

/// One screen row: a group's row, one of its Snapclients, a stream, or the
/// Offline section's header.
pub(super) fn snapcast_row(paint: &LevelRow<'_, SnapcastCells>) -> Element {
    match &paint.row.extra.data {
        SnapcastRowData::Group(group) => group_row(paint, group),
        SnapcastRowData::Client {
            client,
            offline,
            last_seen,
        } => client_row(paint, client, *offline, last_seen.as_deref()),
        SnapcastRowData::Stream(stream) => stream_row(paint, stream),
        SnapcastRowData::Offline { offline, open } => offline_header(paint, offline, *open),
        // A heading paints through the base's own heading, never this painter.
        SnapcastRowData::Heading => rsx! {},
    }
}

/// A named row's text: one line, cut with an ellipsis when the column is
/// narrow. The name is the row's press and double-click target, so a press on
/// it picks the row, and a double-click starts its rename. While the rename
/// draft names the row, the name cell is FIELD BASE's input instead.
fn name_cell(paint: &LevelRow<'_, SnapcastCells>, name: &str, style: &str) -> Element {
    if let Some(draft) = open_rename(paint) {
        return rename_field(paint, name, &draft);
    }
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

/// The rename draft that names this row, `None` while the row's name is not
/// being edited.
fn open_rename(paint: &LevelRow<'_, SnapcastCells>) -> Option<RenameDraft> {
    paint
        .row
        .extra
        .controls
        .rename
        .read()
        .clone()
        .filter(|draft| draft.key == paint.row.key)
}

/// The row's name while the user edits it: the field the row's name cell paints
/// in place of the name. Enter sends the typed name and Esc cancels it with no
/// request.
fn rename_field(paint: &LevelRow<'_, SnapcastCells>, name: &str, draft: &RenameDraft) -> Element {
    let controls = &paint.row.extra.controls;
    let target = match &paint.row.extra.data {
        SnapcastRowData::Group(group) => SnapcastTarget::Group(group.id.clone()),
        SnapcastRowData::Client { client, .. } => SnapcastTarget::Client(client.id.clone()),
        SnapcastRowData::Stream(_) | SnapcastRowData::Heading | SnapcastRowData::Offline { .. } => {
            return rsx! {};
        }
    };
    let key = paint.row.key.clone();
    let mut input_draft = controls.rename;
    let on_input = Callback::new(move |text: String| {
        input_draft.set(Some(RenameDraft {
            key: key.clone(),
            draft: text,
        }));
    });
    let commit_controls = controls.clone();
    let on_commit = Callback::new(move |()| {
        commit_rename(&commit_controls, &target);
    });
    let cancel_controls = controls.clone();
    let on_cancel = Callback::new(move |()| cancel_rename(&cancel_controls));
    rsx! {
        div {
            class: "flex min-w-0",
            style: "flex: 1; --field-flex: 1 1 auto; --field-min-width: 0;",
            "data-snapcast-rename": "{draft.draft}",
            Field {
                value: draft.draft.clone(),
                look: FieldLook::Search,
                aria_label: format!("Rename {name}"),
                open: Some(true),
                on_input,
                on_commit: Some(on_commit),
                on_cancel: Some(on_cancel),
            }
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
/// accent edge, and the nested indent of a Snapclient row. A stream row and
/// the Offline header are top-level lines with no accent edge.
fn row_style(paint: &LevelRow<'_, SnapcastCells>, kind: RowKind) -> String {
    let nested = kind == RowKind::Client;
    let fill = row_fill(paint.state, nested);
    let edge = if kind == RowKind::Group {
        "border-left: 2px solid var(--canvas-accent);"
    } else {
        "border-left: 2px solid transparent;"
    };
    let padding = if nested {
        "padding: 0 12px 0 24px;"
    } else {
        "padding: 0 12px;"
    };
    format!(
        "display: flex; align-items: center; gap: 12px; {padding} {edge} background: var(--row-fill); {}",
        row_host_style(&fill, 0.0)
    )
}

/// The kinds of row box the screen paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowKind {
    /// A group's row, marked by the accent edge.
    Group,
    /// A Snapclient's row, indented under its group.
    Client,
    /// A stream's row, or the Offline section's header.
    Line,
}

/// A group's row: its name, its stream choice, its mute, its volume slider, and
/// its volume.
fn group_row(paint: &LevelRow<'_, SnapcastCells>, group: &GuiSnapcastGroupFrame) -> Element {
    let controls = &paint.row.extra.controls;
    let target = SnapcastTarget::Group(group.id.clone());
    let volume = group.volume;
    let fill = row_style(paint, RowKind::Group);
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

/// A Snapclient's row: its name, the Offline row's last-seen time, this
/// machine's mark, its mute, its volume slider, and its volume. A
/// disconnected Snapclient offers no volume or mute: the server holds no live
/// one for it, and its row is offline by its section rather than by whether
/// the server reported the instant it was last seen.
fn client_row(
    paint: &LevelRow<'_, SnapcastCells>,
    client: &GuiSnapcastClientFrame,
    offline: bool,
    last_seen: Option<&str>,
) -> Element {
    let fill = row_style(paint, RowKind::Client);
    let attrs = row_attrs(paint.row.role, &client.id, client.muted);
    let context = paint.handlers.context;
    if offline {
        return rsx! {
            div {
                class: "row-hover-host row-hover-row",
                style: "{fill}",
                oncontextmenu: move |event: MouseEvent| context.call(event),
                ..attrs,
                {name_cell(paint, &client.name, "flex-1; font-size: 13px; color: var(--canvas-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;")}
                {last_seen_cell(last_seen.unwrap_or(NEVER_SEEN))}
            }
        };
    }
    let controls = &paint.row.extra.controls;
    let target = SnapcastTarget::Client(client.id.clone());
    let volume = client.volume_percent;
    let marked = paint.state.fill == RowFill::Marked;
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{fill}",
            oncontextmenu: move |event: MouseEvent| context.call(event),
            ..attrs,
            if marked {
                {marked_square()}
            }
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

/// A disconnected Snapclient's last-seen time: the mockup's mono line at the
/// row's trailing edge.
fn last_seen_cell(label: &str) -> Element {
    rsx! {
        span {
            class: "flex-none font-mono",
            style: "font-size: 12px; color: var(--canvas-accent);",
            "data-snapcast-last-seen": "{label}",
            "{label}"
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

/// A marked Snapclient row's mark: the mockup's small square before the row's
/// name.
fn marked_square() -> Element {
    rsx! {
        span {
            class: "flex-none",
            style: "width: 10px; height: 10px; border-radius: 2px; background: var(--canvas-accent);",
            "data-snapcast-marked": "",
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
                    selected: 0,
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
    let drag_target = target.clone();
    let key_controls = controls.clone();
    let key_target = target;
    rsx! {
        div {
            role: "slider",
            tabindex: 0,
            class: "row-hover-face relative flex-none",
            style: "width: {VOLUME_TRACK_PX}px; height: 16px; cursor: pointer;",
            "aria-label": "{label}",
            "aria-valuemin": "0",
            "aria-valuemax": "100",
            "aria-valuenow": "{value}",
            "data-snapcast-volume": "{value}",
            // A focused slider takes the arrow keys as a native range control
            // does (task 7.8): one step per press, inside the range.
            onkeydown: move |event: KeyboardEvent| {
                let Some(step) = slider_key_step(&event.key().to_string()) else {
                    return;
                };
                event.stop_propagation();
                let percent = value.saturating_add(step).clamp(0, 100);
                press_snapcast_row(&key_controls, &key_target, SnapcastPress::Volume(percent));
            },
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

/// The stream art box's size, in logical pixels: the mockup's square thumb.
const STREAM_ART_PX: f32 = 40.0;

/// A stream's row: its art when the Snapserver reports one, its name and
/// status, the metadata's title, artist, and album, and the play controls its
/// properties allow. A stream with no metadata shows its name and status only.
fn stream_row(paint: &LevelRow<'_, SnapcastCells>, stream: &GuiSnapcastStreamFrame) -> Element {
    let controls = &paint.row.extra.controls;
    let fill = row_style(paint, RowKind::Line);
    let attrs = stream_attrs(stream);
    let context = paint.handlers.context;
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{fill}",
            oncontextmenu: move |event: MouseEvent| context.call(event),
            ..attrs,
            {stream_art(stream)}
            div {
                class: "flex-none flex flex-col",
                style: "width: 150px; gap: 2px;",
                {name_cell(paint, &stream.id, "font-size: 13px; color: var(--canvas-heading); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;")}
                {stream_status(stream)}
            }
            div {
                class: "flex min-w-0 flex-1 flex-col",
                style: "gap: 2px;",
                {stream_metadata(stream)}
            }
            {stream_controls(controls, stream)}
        }
    }
}

/// A stream row's own hooks: the base's role marker and the stream's id.
fn stream_attrs(stream: &GuiSnapcastStreamFrame) -> Vec<Attribute> {
    vec![
        Attribute::new(
            "data-list-row",
            role_name(crate::bridge::frame::list::GuiRowRole::Root),
            None,
            false,
        ),
        Attribute::new("data-snapcast-stream-id", &stream.id, None, false),
    ]
}

/// A stream's status line: the Snapserver's own word, `None` while it reports
/// none.
fn stream_status(stream: &GuiSnapcastStreamFrame) -> Element {
    match &stream.status {
        Some(status) => rsx! {
            span {
                class: "font-mono",
                style: "font-size: 11px; color: var(--canvas-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                "data-snapcast-stream-status": "{status}",
                "{status}"
            }
        },
        None => rsx! {},
    }
}

/// A stream's reported metadata: the title, then the artist and the album. A
/// stream whose metadata is empty shows no line, as the mockup's idle stream
/// does.
fn stream_metadata(stream: &GuiSnapcastStreamFrame) -> Element {
    rsx! {
        if let Some(title) = stream.title.clone() {
            span {
                style: "overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                "data-snapcast-stream-title": "{title}",
                "{title}"
            }
        }
        if let Some(artist) = stream.artist.clone() {
            span {
                style: "font-size: 12px; color: var(--canvas-partial); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                "data-snapcast-stream-artist": "{artist}",
                "{artist}"
            }
        }
        if let Some(album) = stream.album.clone() {
            span {
                style: "font-size: 12px; color: var(--canvas-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                "data-snapcast-stream-album": "{album}",
                "{album}"
            }
        }
    }
}

/// A stream's art: the image the Snapserver reports, fetched under its
/// `snapcast:` cache key, or the empty well a stream with no art paints.
fn stream_art(stream: &GuiSnapcastStreamFrame) -> Element {
    let box_style =
        format!("width: {STREAM_ART_PX}px; height: {STREAM_ART_PX}px; border-radius: 4px;");
    match stream.art_url.as_deref() {
        Some(url) => {
            let key = mbv_images::snapcast_art_cache_key(url);
            let art = GuiArtRef::Image {
                src: art_url(&card_path(&key)),
            };
            rsx! {
                span {
                    class: "relative flex flex-none items-center justify-center overflow-hidden",
                    style: "{box_style}",
                    "data-snapcast-stream-art": "image",
                    ArtImage {
                        art: Some(art),
                        alt: String::new(),
                        class: "h-full w-full object-cover".to_owned(),
                        style: String::new(),
                    }
                }
            }
        }
        None => rsx! {
            span {
                class: "flex-none",
                style: "{box_style} background: var(--canvas-library-panel);",
                "data-snapcast-stream-art": "none",
            }
        },
    }
}

/// The play controls a stream allows, in paint order. A stream whose
/// properties allow none paints no control.
fn stream_controls(controls: &SnapcastControls, stream: &GuiSnapcastStreamFrame) -> Element {
    rsx! {
        div {
            class: "flex flex-none items-center",
            style: "gap: 4px;",
            for command in stream.controls.iter().copied() {
                {stream_control_button(controls, &stream.id, command)}
            }
        }
    }
}

/// One play control: its glyph, and the press that sends it to the stream.
fn stream_control_button(
    controls: &SnapcastControls,
    stream_id: &str,
    command: StreamControlCommand,
) -> Element {
    let pressed_controls = controls.clone();
    let target = SnapcastTarget::Stream(stream_id.to_owned());
    let label = stream_control_label(command);
    let glyph = stream_control_glyph(command);
    rsx! {
        button {
            "type": "button",
            class: "row-hover-face flex-none",
            style: "display: flex; align-items: center; justify-content: center; width: 28px; height: 28px; padding: 0; border: 1px solid var(--canvas-border); border-radius: 4px; background: none; color: var(--canvas-text); cursor: pointer;",
            "aria-label": "{label}",
            "data-snapcast-stream-control": "{label}",
            onclick: move |event: MouseEvent| {
                event.stop_propagation();
                press_snapcast_row(
                    &pressed_controls,
                    &target,
                    SnapcastPress::StreamControl(command),
                );
            },
            {glyph.paint(GlyphPaint { size: 14, stroke: 1.8 }, "")}
        }
    }
}

/// The glyph a stream control paints.
fn stream_control_glyph(command: StreamControlCommand) -> ControlGlyph {
    match command {
        StreamControlCommand::Play => ControlGlyph::Play,
        StreamControlCommand::Pause => ControlGlyph::Pause,
        StreamControlCommand::Next => ControlGlyph::SkipForward,
        StreamControlCommand::Previous => ControlGlyph::SkipBack,
    }
}

/// The Offline section's header: its chevron, its label, its count, and the
/// names of the disconnected Snapclients while it is closed. A press on the
/// header opens it, and one while it is open closes it.
fn offline_header(
    paint: &LevelRow<'_, SnapcastCells>,
    offline: &GuiSnapcastOfflineFrame,
    open: bool,
) -> Element {
    let fill = row_style(paint, RowKind::Line);
    let attrs = offline_attrs(offline.count, open);
    let chevron = if open {
        ControlGlyph::ChevronUp
    } else {
        ControlGlyph::ChevronDown
    };
    let count = offline.count;
    let names = offline
        .clients
        .iter()
        .map(|client| client.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let mut offline_open = paint.row.extra.controls.offline_open;
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{fill}",
            onclick: move |event: MouseEvent| {
                event.stop_propagation();
                let next = !*offline_open.peek();
                offline_open.set(next);
            },
            ..attrs,
            span {
                class: "flex-none",
                style: "display: flex; align-items: center; color: var(--canvas-muted);",
                {chevron.paint(GlyphPaint { size: 14, stroke: 2.0 }, "")}
            }
            span {
                class: "font-mono",
                style: "font-size: 12px; letter-spacing: 0.12em; color: var(--canvas-muted);",
                "data-snapcast-offline-label": "",
                "OFFLINE"
            }
            span {
                class: "font-mono",
                style: "font-size: 12px; color: var(--canvas-partial);",
                "{count}"
            }
            if !open && !names.is_empty() {
                span {
                    class: "min-w-0",
                    style: "font-size: 12px; color: var(--canvas-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                    "data-snapcast-offline-names": "{names}",
                    "{names}"
                }
            }
        }
    }
}

/// The Offline header's own hooks: the base's role marker, the section's
/// count, and its open state.
fn offline_attrs(count: usize, open: bool) -> Vec<Attribute> {
    vec![
        Attribute::new(
            "data-list-row",
            role_name(crate::bridge::frame::list::GuiRowRole::Leaf),
            None,
            false,
        ),
        Attribute::new(
            "data-snapcast-offline-count",
            count.to_string(),
            None,
            false,
        ),
        Attribute::new("data-snapcast-offline-open", open.to_string(), None, false),
    ]
}
