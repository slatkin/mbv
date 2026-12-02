//! SNAPCAST LIST's row painter (`add-snapcast-service` task 7.5; Snapcast
//! fidelity pass 2026-12-02): the screen's own look, named through
//! [`RowExtra::paint_row`](crate::window::components::list::RowExtra), so a
//! group's name, stream choice, mute, and volume, and a Snapclient's name,
//! this machine's mark, mute, and volume stay the level's own, while the row's
//! mechanics — the fills, the hover, the press, and the pointer marker the
//! shell paints on the row's `li` — stay the base's.
//!
//! Each group's head and its speaker rows paint one card ([`CardPlace`]): the
//! head rounds the card's top and carries its left rail, the last row rounds
//! its bottom, and every row but the first carries the hairline above it. The
//! stream rows share one card the same way.
//!
//! Every control reports through [`press_snapcast_row`], the one press path the
//! screen's tests press too, so a painted control and a test cannot disagree
//! about the command a control sends. The volume slider is its own module
//! ([`slider`]) because the window has no reusable slider outside the player's
//! scrubber.
//!
//! No colour, size, or radius is named outside a token or a part constant.

mod slider;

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
use crate::window::components::list::role_name;
use crate::window::components::list::row::{LevelRow, RowFill};
use crate::window::components::snapcast::last_seen::NEVER_SEEN;
use crate::window::components::snapcast::{
    SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, cancel_rename, commit_rename,
    press_snapcast_row, stream_control_label,
};
use crate::window::icons::{ChevronDown, Volume2, VolumeX};
use crate::window::input::f32_from_f64;
use crate::window::list_states::RenameDraft;

use slider::{volume_slider, volume_value};

use super::card::{
    CARD_FILL, CardPlace, PICKED_HEAD_FILL, PICKED_HEAD_RAIL, PICKED_ROW_FILL, RESTING_HEAD_RAIL,
};
use super::source::{SnapcastCells, SnapcastRowData};

/// One screen row: a group's head, one of its Snapclients, a stream, the
/// Offline section's header, or one of the base's own rows.
pub(super) fn snapcast_row(paint: &LevelRow<'_, SnapcastCells>) -> Element {
    match &paint.row.extra.data {
        SnapcastRowData::Group {
            group,
            place,
            picked,
            stream_playing,
        } => group_row(paint, group, *place, *picked, *stream_playing),
        SnapcastRowData::Client {
            client,
            offline,
            last_seen,
            place,
        } => client_row(paint, client, *offline, last_seen.as_deref(), *place),
        SnapcastRowData::Stream { stream, place } => stream_row(paint, stream, *place),
        SnapcastRowData::Offline { offline, open } => offline_header(paint, offline, *open),
        // A heading and a gap paint through the base's own boxes, never this
        // painter.
        SnapcastRowData::Heading | SnapcastRowData::Gap => rsx! {},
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
        SnapcastRowData::Group { group, .. } => SnapcastTarget::Group(group.id.clone()),
        SnapcastRowData::Client { client, .. } => SnapcastTarget::Client(client.id.clone()),
        SnapcastRowData::Stream { .. }
        | SnapcastRowData::Heading
        | SnapcastRowData::Gap
        | SnapcastRowData::Offline { .. } => {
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

/// One card row's box: the card's fill and edges as its place names them, and
/// the row's own layout.
fn card_box(place: CardPlace, fill: &str, layout: &str) -> String {
    format!(
        "{layout} box-sizing: border-box; height: 100%; {}",
        place.box_style(fill)
    )
}

/// The card's own hook: the row's place in it, which the painted structure
/// reads.
fn card_place(place: CardPlace) -> Attribute {
    Attribute::new("data-snapcast-card", place.name(), None, false)
}

/// A group's head row: its name, its stream choice, its mute, its volume
/// slider, and its volume. The row that holds the pick paints the raised fill
/// and the accent rail, as the mockup's picked group does.
fn group_row(
    paint: &LevelRow<'_, SnapcastCells>,
    group: &GuiSnapcastGroupFrame,
    place: CardPlace,
    picked: bool,
    stream_playing: bool,
) -> Element {
    let controls = &paint.row.extra.controls;
    let target = SnapcastTarget::Group(group.id.clone());
    let fill = if picked { PICKED_HEAD_FILL } else { CARD_FILL };
    let rail = if picked {
        PICKED_HEAD_RAIL
    } else {
        RESTING_HEAD_RAIL
    };
    let layout = format!(
        "display: flex; align-items: center; gap: 14px; padding: 10px 14px; border-left: 3px solid {rail};"
    );
    let style = card_box(place, fill, &layout);
    let mut attrs = row_attrs(paint.row.role, &group.id, group.muted);
    attrs.push(card_place(place));
    if picked {
        attrs.push(Attribute::new(
            "data-snapcast-group-picked",
            "",
            None,
            false,
        ));
    }
    let name_style = "width: 150px; flex: none; font-family: var(--font-mono); font-size: 13px; font-weight: 700; letter-spacing: 0.12em; text-transform: uppercase; color: var(--canvas-heading); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;";
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{style}",
            ..attrs,
            {name_cell(paint, &group.name, name_style)}
            {stream_control(controls, group, stream_playing)}
            div { class: "flex-1" }
            {mute_control(controls, &target, group.muted, MuteKind::Group)}
            {volume_slider(controls, &target, group.volume, "Group volume", false)}
            {volume_value(group.volume, "var(--canvas-partial)")}
        }
    }
}

/// A Snapclient's row: its name, the Offline row's last-seen time, this
/// machine's mark, its latency, its mute, its volume slider, and its volume. A
/// disconnected Snapclient offers no volume or mute: the server holds no live
/// one for it, and its row is offline by its section rather than by whether
/// the server reported the instant it was last seen.
fn client_row(
    paint: &LevelRow<'_, SnapcastCells>,
    client: &GuiSnapcastClientFrame,
    offline: bool,
    last_seen: Option<&str>,
    place: Option<CardPlace>,
) -> Element {
    let context = paint.handlers.context;
    let mut attrs = row_attrs(paint.row.role, &client.id, client.muted);
    if offline {
        let style = "display: flex; align-items: center; gap: 12px; padding: 0 12px 0 24px; height: 100%; background: var(--canvas-library-panel);";
        return rsx! {
            div {
                class: "row-hover-host row-hover-row",
                style: "{style}",
                oncontextmenu: move |event: MouseEvent| context.call(event),
                ..attrs,
                {name_cell(paint, &client.name, "flex: 1; font-size: 13px; color: var(--canvas-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;")}
                {last_seen_cell(last_seen.unwrap_or(NEVER_SEEN))}
            }
        };
    }
    let place = place.unwrap_or(CardPlace::Only);
    let fill = match paint.state.fill {
        RowFill::Selected => PICKED_ROW_FILL,
        RowFill::Marked => "var(--canvas-library-raise)",
        RowFill::Rest | RowFill::Active | RowFill::Striped => CARD_FILL,
    };
    let layout = "display: flex; align-items: center; gap: 14px; padding: 0 14px 0 34px;";
    let style = card_box(place, fill, layout);
    attrs.push(card_place(place));
    let controls = &paint.row.extra.controls;
    let target = SnapcastTarget::Client(client.id.clone());
    let marked = paint.state.fill == RowFill::Marked;
    let picked = paint.state.fill == RowFill::Selected;
    let name_tone = if client.muted {
        "var(--canvas-muted)"
    } else if picked {
        "var(--canvas-heading)"
    } else {
        "var(--canvas-text)"
    };
    let name_weight = if picked { 500 } else { 400 };
    let name_style = format!(
        "width: 180px; flex: none; font-size: 13px; font-weight: {name_weight}; color: {name_tone}; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;"
    );
    let latency = client.latency_ms.unwrap_or_default();
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{style}",
            oncontextmenu: move |event: MouseEvent| context.call(event),
            ..attrs,
            if marked {
                {marked_square()}
            }
            {name_cell(paint, &client.name, &name_style)}
            if client.this_machine {
                {this_machine_mark()}
            }
            div { class: "flex-1" }
            span {
                class: "flex-none font-mono",
                style: "font-size: 11px; color: var(--canvas-faint);",
                "data-snapcast-latency": "{latency}",
                "+{latency} ms"
            }
            {mute_control(controls, &target, client.muted, MuteKind::Speaker)}
            {volume_slider(controls, &target, client.volume_percent, "Speaker volume", client.muted)}
            {volume_value(client.volume_percent, "var(--canvas-muted)")}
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
/// paints, with the mockup's monitor glyph.
fn this_machine_mark() -> Element {
    rsx! {
        span {
            class: "flex flex-none items-center",
            style: "gap: 6px; font-family: var(--font-mono); font-size: 11px; padding: 2px 8px; border-radius: 10px; border: 1px solid var(--canvas-source); color: var(--canvas-source);",
            "data-snapcast-this-machine": "",
            {ControlGlyph::Monitor.paint(GlyphPaint { size: 11, stroke: 2.0 }, "")}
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

/// A group's stream choice: a button that names the stream it plays — with the
/// dot that says whether it plays — and opens the pick of the Snapserver's
/// streams. Its press opens the pick at the pointer, and the screen paints the
/// pick there.
fn stream_control(
    controls: &SnapcastControls,
    group: &GuiSnapcastGroupFrame,
    playing: bool,
) -> Element {
    let mut picker = controls.picker;
    let group_id = group.id.clone();
    let stream = group.stream_id.clone().unwrap_or_default();
    let dot = if playing {
        "var(--canvas-accent)"
    } else {
        "var(--canvas-faint)"
    };
    rsx! {
        button {
            "type": "button",
            class: "row-hover-face flex-none",
            style: "display: flex; align-items: center; gap: 8px; height: 28px; padding: 0 10px; border: 1px solid var(--canvas-library-control); border-radius: 6px; background: var(--canvas-library-raise); font-size: 13px; cursor: pointer;",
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
            span {
                class: "flex-none",
                style: "width: 7px; height: 7px; border-radius: 50%; background: {dot};",
                "data-snapcast-stream-dot": if playing { "playing" } else { "idle" },
            }
            span { "{stream}" }
            span {
                class: "flex-none",
                style: "display: flex; align-items: center; color: var(--canvas-muted);",
                ChevronDown { size: 12, stroke_width: 2.0 }
            }
        }
    }
}

/// Which row a mute control acts on: its glyph's size and its accessible name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MuteKind {
    /// A group's mute: the 18 px glyph.
    Group,
    /// A speaker's mute: the 16 px glyph.
    Speaker,
}

impl MuteKind {
    /// The glyph's box, in CSS pixels.
    fn glyph_size(self) -> u16 {
        match self {
            Self::Group => 18,
            Self::Speaker => 16,
        }
    }

    /// The noun the control's accessible name ends with.
    fn noun(self) -> &'static str {
        match self {
            Self::Group => "group",
            Self::Speaker => "speaker",
        }
    }
}

/// A row's mute control: the speaker glyph, or the speaker-with-X glyph in red
/// while the row is muted.
fn mute_control(
    controls: &SnapcastControls,
    target: &SnapcastTarget,
    muted: bool,
    kind: MuteKind,
) -> Element {
    let pressed_controls = controls.clone();
    let pressed_target = target.clone();
    let action = if muted { "Unmute" } else { "Mute" };
    let name = format!("{action} {}", kind.noun());
    let tone = if muted {
        "var(--canvas-destructive)"
    } else {
        "var(--canvas-muted)"
    };
    let size = kind.glyph_size();
    rsx! {
        button {
            "type": "button",
            class: "row-hover-face flex-none",
            style: "display: flex; align-items: center; justify-content: center; width: 32px; height: 32px; padding: 0; border: 0; border-radius: 6px; background: transparent; color: {tone}; cursor: pointer;",
            "aria-pressed": muted.to_string(),
            "aria-label": "{name}",
            "data-snapcast-mute": "",
            onclick: move |event: MouseEvent| {
                event.stop_propagation();
                press_snapcast_row(&pressed_controls, &pressed_target, SnapcastPress::Mute);
            },
            if muted {
                VolumeX { size, stroke_width: 1.8 }
            } else {
                Volume2 { size, stroke_width: 1.8 }
            }
        }
    }
}

/// The stream art box's size, in logical pixels: the mockup's square thumb.
const STREAM_ART_PX: f32 = 40.0;

/// A stream's row: its art when the Snapserver reports one, its name and
/// status, the metadata's title, artist, and album, and the play controls its
/// properties allow. A stream with no metadata shows its name and status only
/// (spec `gui-snapcast-screen` *A stream has no metadata*).
fn stream_row(
    paint: &LevelRow<'_, SnapcastCells>,
    stream: &GuiSnapcastStreamFrame,
    place: CardPlace,
) -> Element {
    let controls = &paint.row.extra.controls;
    let layout = "display: flex; align-items: center; gap: 14px; padding: 0 14px;";
    let style = card_box(place, CARD_FILL, layout);
    let mut attrs = stream_attrs(stream);
    attrs.push(card_place(place));
    let context = paint.handlers.context;
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{style}",
            oncontextmenu: move |event: MouseEvent| context.call(event),
            ..attrs,
            {stream_art(stream)}
            div {
                class: "flex-none flex flex-col",
                style: "width: 150px; gap: 2px;",
                {name_cell(paint, &stream.id, "font-size: 13px; font-weight: 500; color: var(--canvas-heading); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;")}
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

/// A stream's status line: the Snapserver's own word in green while the stream
/// plays and in the dimmer tone while it does not, `None` while the server
/// reports none.
fn stream_status(stream: &GuiSnapcastStreamFrame) -> Element {
    let tone = if stream.status.as_deref() == Some("playing") {
        "var(--canvas-accent)"
    } else {
        "var(--canvas-faint)"
    };
    match &stream.status {
        Some(status) => rsx! {
            span {
                class: "font-mono",
                style: "font-size: 11px; color: {tone}; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                "data-snapcast-stream-status": "{status}",
                "{status}"
            }
        },
        None => rsx! {},
    }
}

/// A stream's reported metadata: the title, then the artist and the album. A
/// stream whose metadata is empty shows no line, as the spec's "no metadata"
/// case reads.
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
                style: "font-size: 12px; color: var(--canvas-type-secondary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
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
/// `snapcast:` cache key, or the plain raised well a stream with no art paints.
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
                style: "{box_style} background: var(--canvas-library-raise);",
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

/// One play control: its glyph, and the press that sends it to the stream. The
/// play and pause control is the mockup's filled green circle in a dark glyph;
/// every other control is a raised square button.
fn stream_control_button(
    controls: &SnapcastControls,
    stream_id: &str,
    command: StreamControlCommand,
) -> Element {
    let pressed_controls = controls.clone();
    let target = SnapcastTarget::Stream(stream_id.to_owned());
    let label = stream_control_label(command);
    let glyph = stream_control_glyph(command);
    let (fill, radius, ink) = if matches!(
        command,
        StreamControlCommand::Play | StreamControlCommand::Pause
    ) {
        ("var(--canvas-accent)", "50%", "var(--canvas-ink)")
    } else {
        ("var(--canvas-library-raise)", "6px", "var(--canvas-text)")
    };
    rsx! {
        button {
            "type": "button",
            class: "row-hover-face flex-none",
            style: "display: flex; align-items: center; justify-content: center; width: 34px; height: 34px; padding: 0; border: 0; border-radius: {radius}; background: {fill}; color: {ink}; cursor: pointer;",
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
    let style = if open {
        "display: flex; align-items: center; gap: 12px; padding: 0 12px; height: 100%; background: var(--canvas-library-column);"
    } else {
        "display: flex; align-items: center; gap: 10px; padding: 0 14px; height: 100%; box-sizing: border-box; border: 1px dashed var(--canvas-border); border-radius: 8px; background: transparent;"
    };
    let attrs = offline_attrs(offline.count, open);
    let chevron = if open {
        ControlGlyph::ChevronDown
    } else {
        ControlGlyph::ChevronStepRight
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
        button {
            "type": "button",
            class: "row-hover-host row-hover-row",
            style: "{style} font: inherit; text-align: left; cursor: pointer;",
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
                    style: "font-size: 12px; color: var(--canvas-faint); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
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
