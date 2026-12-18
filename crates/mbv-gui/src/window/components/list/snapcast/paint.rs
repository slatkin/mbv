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
//! No colour, size, or radius is named outside a token, a role, or a part
//! constant.
//!
//! The type is the one scale (D1 of `gui-ui-refresh`): a group's name is a
//! card title, so it paints the semibold body role; a speaker's or a stream's
//! name is a row's name, so it paints a body role — the medium one while the
//! pick rests on the speaker, the plain one at rest; a latency and a volume are
//! numbers, so they keep the mono face at the small number role; a tag paints
//! the label role; and the metadata's artist and album are captions at the
//! small prose role. Every `Truncate` box measures the role it paints.

mod slider;

use dioxus_native::prelude::*;

use mbv_client_core::StreamControlCommand;

use crate::art::{GuiArtRef, art_url, card_path};
use crate::bridge::frame::list::GuiRowRole;
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastGroupFrame, GuiSnapcastStreamFrame,
};
use crate::window::components::art_image::ArtImage;
use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint};
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::list::role_name;
use crate::window::components::list::row::{LevelRow, RowFill, RowState};
use crate::window::components::snapcast::{
    SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, cancel_rename, commit_rename,
    press_snapcast_row, stream_control_label,
};
use crate::window::icons::{ChevronDown, Volume2, VolumeX};
use crate::window::input::f32_from_f64;
use crate::window::list_states::RenameDraft;
use crate::window::tokens::TypeRole;
use crate::window::truncate::{TextStyle, Truncate};

use slider::{volume_slider, volume_value};

use super::card::{
    CARD_FILL, CardPlace, PICKED_HEAD_FILL, PICKED_HEAD_RAIL, PICKED_ROW_FILL, RESTING_HEAD_RAIL,
};
use super::source::{SnapcastCells, SnapcastRowData};

/// One screen row: a group's head, one of its Snapclients, a stream, or one
/// of the base's own rows.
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
            place,
            group,
            stream_playing,
        } => client_row(paint, client, *place, group.as_ref(), *stream_playing),
        SnapcastRowData::Stream { stream, place } => stream_row(paint, stream, *place),
        // A heading and a gap paint through the base's own boxes, never this
        // painter.
        SnapcastRowData::Heading | SnapcastRowData::Gap => rsx! {},
    }
}

/// A named row's text: one line, cut with an ellipsis when the column is
/// narrow. The name is the row's press and double-click target, so a press on
/// it picks the row, and a double-click starts its rename. While the rename
/// draft names the row, the name cell is FIELD BASE's input instead.
///
/// The name paints through [`Truncate`], so the text the box cuts ends in `…`:
/// the button keeps the sizing and the type the class string names, and the
/// component measures and cuts the one line inside it.
fn name_cell(
    paint: &LevelRow<'_, SnapcastCells>,
    name: &str,
    css: &str,
    style: TextStyle,
) -> Element {
    if let Some(draft) = open_rename(paint) {
        return rename_field(paint, name, &draft);
    }
    let press = paint.handlers.press;
    let double = paint.handlers.double;
    rsx! {
        button {
            "type": "button",
            class: "row-hover-face min-w-0",
            style: "background: none; border: 0; padding: 0; text-align: left; cursor: pointer; {css}",
            "aria-label": "{name}",
            onclick: move |event: MouseEvent| press.call(event),
            ondoubleclick: move |_| double.call(()),
            "data-snapcast-name": "{name}",
            Truncate {
                text: name.to_owned(),
                style,
            }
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
        SnapcastRowData::Stream { .. } | SnapcastRowData::Heading | SnapcastRowData::Gap => {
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
fn row_attrs(role: GuiRowRole, id: &str, muted: bool) -> Vec<Attribute> {
    let mut attrs = role_attr(role);
    attrs.push(Attribute::new("data-snapcast-id", id, None, false));
    attrs.push(Attribute::new(
        "data-snapcast-muted",
        muted.to_string(),
        None,
        false,
    ));
    attrs
}

/// The base's row-role marker, which every level row paints, beside the
/// drag-session marks the row's state carries (gui-native-drag-and-drop
/// design D7): the carried mark while the armed drag carries the row, and
/// `data-drop-target` while an `Onto` drag hovers the row's group.
fn role_attr(role: GuiRowRole) -> Vec<Attribute> {
    vec![Attribute::new(
        "data-list-row",
        role_name(role),
        None,
        false,
    )]
}

/// The drag-session marks `state` gives the row's box (design D7).
fn drag_marks(state: RowState) -> Vec<Attribute> {
    let mut attrs = Vec::new();
    if state.carried {
        attrs.push(Attribute::new("data-list-carried", "", None, false));
    }
    if state.drop_target {
        attrs.push(Attribute::new("data-drop-target", "", None, false));
    }
    attrs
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
    attrs.extend(drag_marks(paint.state));
    if picked {
        attrs.push(Attribute::new(
            "data-snapcast-group-picked",
            "",
            None,
            false,
        ));
    }
    // The group's name is the card's title, so it paints the semibold body role
    // (D1 of `gui-ui-refresh`) and no longer the mono face: a name is never
    // mono on the scale, and the measure takes the same role.
    let name_role = TypeRole::BodyStrong;
    let name_style = format!(
        "flex: 1 1 auto; min-width: 0; {} color: var(--canvas-heading);",
        name_role.css()
    );
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{style}",
            ..attrs,
            {name_cell(
                paint,
                &group.name,
                &name_style,
                name_role.text_style(),
            )}
            {stream_control(controls, group, stream_playing)}
            div { class: "flex-none" }
            {mute_control(controls, &target, group.muted, MuteKind::Group)}
            {volume_slider(controls, &target, group.volume, "Group volume", false)}
            {volume_value(group.volume, "var(--canvas-partial)")}
        }
    }
}

/// A Snapclient's row: its name, this machine's mark, its latency, its mute,
/// its volume slider, and its volume. Its group's stream choice rides the row
/// when the group has no head of its own.
fn client_row(
    paint: &LevelRow<'_, SnapcastCells>,
    client: &GuiSnapcastClientFrame,
    place: Option<CardPlace>,
    group: Option<&GuiSnapcastGroupFrame>,
    stream_playing: bool,
) -> Element {
    let context = paint.handlers.context;
    let place = place.unwrap_or(CardPlace::Only);
    let mut attrs = row_attrs(paint.row.role, &client.id, client.muted);
    attrs.push(card_place(place));
    attrs.extend(drag_marks(paint.state));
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
    // A speaker's name is a row's name, so it paints a sans body role (D1 of
    // `gui-ui-refresh`): the medium body role while the pick rests on the row,
    // the plain body role at rest, and the measure takes the same role.
    let name_role = if picked {
        TypeRole::BodyMedium
    } else {
        TypeRole::Body
    };
    let name_style = format!(
        "flex: 1 1 auto; min-width: 0; {} color: {name_tone};",
        name_role.css()
    );
    // A Snapclient that reports no latency reads a dash, as the volume cell
    // beside it does — `unwrap_or_default` would read "+0 ms", a latency the
    // Snapserver never reported.
    let latency = match client.latency_ms {
        Some(ms) => format!("+{ms} ms"),
        None => "—".to_owned(),
    };
    let narrow = *controls.narrow.read();
    // The latency is a number with its unit, so it paints the small number role
    // (D1 of `gui-ui-refresh`), in the secondary grey (D3 of `gui-ui-refresh`),
    // which keeps 4.5:1 where `--canvas-faint` did not.
    let latency_style = format!("{} color: var(--ef-grey2);", TypeRole::SmallNumber.css());
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{style}",
            oncontextmenu: move |event: MouseEvent| context.call(event),
            ..attrs,
            if marked {
                {marked_square()}
            }
            {name_cell(
                paint,
                &client.name,
                &name_style,
                name_role.text_style(),
            )}
            if client.this_machine {
                {this_machine_mark()}
            }
            if let Some(group) = group {
                {stream_control(controls, group, stream_playing)}
            }
            div { class: "flex-none" }
            if !narrow {
                span {
                    class: "flex-none",
                    style: "{latency_style}",
                    "data-snapcast-latency": "{latency}",
                    "{latency}"
                }
            }
            {mute_control(controls, &target, client.muted, MuteKind::Speaker)}
            {volume_slider(controls, &target, client.volume_percent, "Speaker volume", client.muted)}
            {volume_value(client.volume_percent, "var(--canvas-muted)")}
        }
    }
}

/// This machine's mark: the badge the row of the Snapclient this machine runs
/// paints, with the mockup's monitor glyph. It is a tag, so it paints the label
/// role (D1 of `gui-ui-refresh`).
fn this_machine_mark() -> Element {
    let label = TypeRole::Label.css();
    rsx! {
        span {
            class: "flex flex-none items-center",
            style: "gap: 6px; {label} padding: 2px 8px; border-radius: 10px; border: 1px solid var(--canvas-source); color: var(--canvas-source);",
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
            style: "display: flex; align-items: center; gap: 8px; height: var(--dropdown-height); padding: var(--dropdown-padding); border: var(--dropdown-border); border-radius: var(--dropdown-radius); background: var(--dropdown-fill); color: var(--dropdown-ink); font-size: var(--dropdown-font-size); font-weight: var(--dropdown-font-weight); cursor: pointer;",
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
            // The control is an icon-only toggle, so its tooltip is the short
            // action label a press performs now (design D5 of `gui-tooltips`),
            // while its accessible name names the row it acts on.
            "data-tooltip": "{action}",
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
    // The stream's id is the row's name, so it paints the medium body role (D1
    // of `gui-ui-refresh`) and the measure takes the same role.
    let name_role = TypeRole::BodyMedium;
    let name_style = format!("{} color: var(--canvas-heading);", name_role.css());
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
                {name_cell(
                    paint,
                    &stream.id,
                    &name_style,
                    name_role.text_style(),
                )}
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
    let mut attrs = role_attr(GuiRowRole::Root);
    attrs.push(Attribute::new(
        "data-snapcast-stream-id",
        &stream.id,
        None,
        false,
    ));
    attrs
}

/// A stream's status line: the Snapserver's own word in green while the stream
/// plays and in the secondary grey while it does not, `None` while the server
/// reports none.
fn stream_status(stream: &GuiSnapcastStreamFrame) -> Element {
    let tone = if stream.status.as_deref() == Some("playing") {
        "var(--canvas-accent)"
    } else {
        "var(--ef-grey2)"
    };
    match &stream.status {
        Some(status) => rsx! {
            Truncate {
                text: status.clone(),
                css: format!("{} color: {tone};", TypeRole::SmallProse.css()),
                style: TypeRole::SmallProse.text_style(),
                attrs: vec![Attribute::new(
                    "data-snapcast-stream-status",
                    status.clone(),
                    None,
                    false,
                )],
            }
        },
        None => rsx! {},
    }
}

/// A stream's reported metadata: the title, then the artist and the album. A
/// stream whose metadata is empty shows no line, as the spec's "no metadata"
/// case reads.
///
/// Each line paints through [`Truncate`], so a line the metadata column cuts
/// ends in `…`. The title is a name, so it paints the semibold body role; the
/// artist and the album are captions, so they paint the small prose role (D1 of
/// `gui-ui-refresh`). Each measure takes the role its line paints.
fn stream_metadata(stream: &GuiSnapcastStreamFrame) -> Element {
    let title_role = TypeRole::BodyStrong;
    let caption_role = TypeRole::SmallProse;
    rsx! {
        if let Some(title) = stream.title.as_deref() {
            Truncate {
                text: title.to_owned(),
                css: title_role.css().to_owned(),
                style: title_role.text_style(),
                attrs: vec![Attribute::new(
                    "data-snapcast-stream-title",
                    title,
                    None,
                    false,
                )],
            }
        }
        if let Some(artist) = stream.artist.as_deref() {
            Truncate {
                text: artist.to_owned(),
                css: format!(
                    "{} color: var(--canvas-type-secondary);",
                    caption_role.css()
                ),
                style: caption_role.text_style(),
                attrs: vec![Attribute::new(
                    "data-snapcast-stream-artist",
                    artist,
                    None,
                    false,
                )],
            }
        }
        if let Some(album) = stream.album.as_deref() {
            Truncate {
                text: album.to_owned(),
                css: format!("{} color: var(--canvas-muted);", caption_role.css()),
                style: caption_role.text_style(),
                attrs: vec![Attribute::new(
                    "data-snapcast-stream-album",
                    album,
                    None,
                    false,
                )],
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
    let tooltip = stream_control_tooltip(command);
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
            "data-tooltip": "{tooltip}",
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

/// The stream control's short tooltip (design D5 of `gui-tooltips`): the action
/// the press performs, in the tooltip's capitalised form. The menu's entries
/// keep [`stream_control_label`]'s lower-case run.
fn stream_control_tooltip(command: StreamControlCommand) -> &'static str {
    match command {
        StreamControlCommand::Play => "Play",
        StreamControlCommand::Pause => "Pause",
        StreamControlCommand::Next => "Next",
        StreamControlCommand::Previous => "Previous",
    }
}
