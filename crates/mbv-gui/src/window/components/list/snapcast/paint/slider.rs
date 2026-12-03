//! SNAPCAST LIST's volume slider (Snapcast fidelity pass 2026-12-02): the
//! mockup's 20 px hit area over a 4 px track, its green fill, its 14 px green
//! thumb, and the percent beside it.
//!
//! The slider is the level's own primitive: the window has no reusable slider
//! outside the player's scrubber, so the level paints the track, the fill, and
//! the thumb, maps a press and a drag's moves over the track's fixed width, and
//! starts no drag of its own beyond the moves the pointer reports over it. No
//! layout is read, so a test presses the map directly.

use dioxus_native::prelude::dioxus_html::input_data::MouseButton;
use dioxus_native::prelude::*;

use crate::window::components::snapcast::{
    SnapcastControls, SnapcastPress, SnapcastTarget, press_snapcast_row,
};
use crate::window::input::{slider_key_step, slider_value_at};

/// The value cell's width, in logical pixels: the percent beside the track, so
/// every row's track starts at the same offset.
pub(super) const VALUE_WIDTH_PX: f32 = 30.0;

/// The track's height and corner radius, in logical pixels.
const TRACK_PX: f32 = 4.0;
const TRACK_RADIUS_PX: f32 = 2.0;

/// The thumb's diameter, in logical pixels: the mockup's round green thumb.
const THUMB_PX: f32 = 14.0;

/// A row's volume: the track, its fill, its thumb, and the press and the drag's
/// moves over it that send the volume they name. A muted speaker paints its
/// slider at half strength.
pub(super) fn volume_slider(
    controls: &SnapcastControls,
    target: &SnapcastTarget,
    volume: Option<i64>,
    label: &str,
    muted: bool,
) -> Element {
    let value = volume.unwrap_or_default().clamp(0, 100);
    let track = *controls.track.read();
    let press_controls = controls.clone();
    let press_target = target.clone();
    let drag_controls = controls.clone();
    let drag_target = target.clone();
    let key_controls = controls.clone();
    let key_target = target.clone();
    let opacity = if muted { "; opacity: 0.5;" } else { "" };
    let thumb = thumb_centre_px(value, track);
    rsx! {
        div {
            role: "slider",
            tabindex: 0,
            class: "row-hover-face relative flex-none",
            style: "width: {track}px; flex: none; height: 20px; cursor: pointer;{opacity}",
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
                let percent = slider_value_at(event.data.element_coordinates().x, track, 0, 100);
                press_snapcast_row(&press_controls, &press_target, SnapcastPress::Volume(percent));
            },
            onpointermove: move |event: PointerEvent| {
                if !event.data.held_buttons().contains(MouseButton::Primary) {
                    return;
                }
                event.stop_propagation();
                let percent = slider_value_at(event.data.element_coordinates().x, track, 0, 100);
                press_snapcast_row(&drag_controls, &drag_target, SnapcastPress::Volume(percent));
            },
            span {
                class: "absolute",
                style: "left: 0; right: 0; top: 50%; height: {TRACK_PX}px; transform: translateY(-50%); border-radius: {TRACK_RADIUS_PX}px; background: var(--canvas-library-control);",
            }
            // The fill's right edge rides the thumb's centre, so a full
            // slider's fill and thumb agree: the thumb clamps inside
            // `track - THUMB_PX`, and the raw percent would run the fill
            // past it.
            span {
                class: "absolute",
                style: "left: 0; width: {thumb}px; top: 50%; height: {TRACK_PX}px; transform: translateY(-50%); border-radius: {TRACK_RADIUS_PX}px; background: var(--canvas-accent);",
            }
            span {
                class: "absolute",
                style: "left: {thumb}px; top: 50%; width: {THUMB_PX}px; height: {THUMB_PX}px; transform: translate(-50%, -50%); border-radius: 50%; background: var(--canvas-accent);",
                "data-snapcast-slider-thumb": "{value}",
            }
        }
    }
}

/// The thumb's centre along a `track`-wide track, in logical pixels: the
/// percent of the travel the thumb may cover, held inside the track's two
/// ends.
fn thumb_centre_px(percent: i64, track: f32) -> f32 {
    let percent = f32::from(i16::try_from(percent).unwrap_or_default());
    let travel = (track - THUMB_PX).max(0.0);
    THUMB_PX / 2.0 + travel * percent / 100.0
}

/// A row's volume value: the percent beside its track, or a dash while no
/// connected Snapclient reports one. `tone` is the value's colour token.
pub(super) fn volume_value(volume: Option<i64>, tone: &str) -> Element {
    let text = volume.map_or_else(|| "—".to_owned(), |percent| percent.to_string());
    rsx! {
        span {
            class: "flex-none text-right font-mono tabular-nums",
            style: "width: {VALUE_WIDTH_PX}px; font-size: 12px; color: {tone};",
            "data-snapcast-volume-value": "{text}",
            "{text}"
        }
    }
}
