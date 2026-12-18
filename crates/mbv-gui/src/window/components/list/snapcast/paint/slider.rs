//! SNAPCAST LIST's volume slider (Snapcast fidelity pass 2026-12-02): the
//! mockup's 20 px hit area over a 4 px track, its green fill, its 14 px green
//! thumb, and the percent beside it.
//!
//! The slider is the level's own primitive: the window has no reusable slider
//! outside the player's scrubber, so the level paints the track, the fill, and
//! the thumb, maps a press and a drag's moves over the track's fixed width, and
//! starts no drag of its own beyond the moves the pointer reports over it. No
//! layout is read, so a test presses the map directly.

use dioxus_native::prelude::*;

use crate::window::components::snapcast::{
    SnapcastControls, SnapcastPress, SnapcastTarget, press_snapcast_row,
};
use crate::window::input::{capture_pointer, primary_pointer, slider_key_step, slider_value_at};
use crate::window::tokens::TypeRole;

/// The value cell's width, in logical pixels: the percent beside the track, so
/// every row's track starts at the same offset.
pub(super) const VALUE_WIDTH_PX: f32 = 30.0;

/// The track's height and corner radius, in logical pixels.
const TRACK_PX: f32 = 4.0;
const TRACK_RADIUS_PX: f32 = 2.0;

/// The thumb's diameter, in logical pixels: the mockup's round green thumb.
const THUMB_PX: f32 = 14.0;

/// A row's volume: the track, its fill, its thumb, and the press and the
/// captured drag's moves over it that send the volume they name. A muted
/// speaker paints its slider at half strength.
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
    // The drag the press arms (design D4): the press captures the pointer on
    // this slider, so a drag's moves reach it wherever the pointer goes — a
    // move over a neighbouring row used to drive that row's slider instead,
    // because the move fired on whichever slider sat under the cursor while
    // the primary button was held (PR 1091 review, 2026-12-03). The armed
    // fact gates the moves too, so a capture that failed still moves only
    // the slider the press landed on; the release and a capture the system
    // takes away clear it.
    let mut drag_armed = use_signal(|| false);
    let mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let opacity = if muted { "; opacity: 0.5;" } else { "" };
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
            onmounted: move |event: Event<MountedData>| {
                let mut mounted = mounted;
                mounted.set(Some(event));
            },
            onpointerdown: move |event: PointerEvent| {
                if !primary_pointer(&event) {
                    return;
                }
                event.stop_propagation();
                drag_armed.set(true);
                capture_pointer(mounted, event.pointer_id());
                let percent = slider_value_at(event.data.element_coordinates().x, track, 0, 100);
                press_snapcast_row(&press_controls, &press_target, SnapcastPress::Volume(percent));
            },
            onpointermove: move |event: PointerEvent| {
                if !*drag_armed.peek() {
                    return;
                }
                event.stop_propagation();
                let percent = slider_value_at(event.data.element_coordinates().x, track, 0, 100);
                press_snapcast_row(&drag_controls, &drag_target, SnapcastPress::Volume(percent));
            },
            onpointerup: move |_: PointerEvent| drag_armed.set(false),
            onlostpointercapture: move |_: PointerEvent| drag_armed.set(false),
            span {
                class: "absolute",
                style: "left: 0; right: 0; top: 50%; height: {TRACK_PX}px; transform: translateY(-50%); border-radius: {TRACK_RADIUS_PX}px; background: var(--canvas-library-control);",
            }
            // The fill's right edge and the thumb's centre sit at the value's
            // percent of the track — the same fraction `slider_value_at` reads
            // a pointer at, so the thumb paints exactly where a press reports
            // the value it shows.
            span {
                class: "absolute",
                style: "left: 0; width: {value}%; top: 50%; height: {TRACK_PX}px; transform: translateY(-50%); border-radius: {TRACK_RADIUS_PX}px; background: var(--canvas-accent);",
            }
            span {
                class: "absolute",
                style: "left: {value}%; top: 50%; width: {THUMB_PX}px; height: {THUMB_PX}px; transform: translate(-50%, -50%); border-radius: 50%; background: var(--canvas-accent);",
                "data-snapcast-slider-thumb": "{value}",
            }
        }
    }
}

/// A row's volume value: the percent beside its track, or a dash while no
/// connected Snapclient reports one. `tone` is the value's colour token. The
/// percent is a number, so its cell paints the small number role (D1 of
/// `gui-ui-refresh`) and keeps the mono face.
pub(super) fn volume_value(volume: Option<i64>, tone: &str) -> Element {
    let text = volume.map_or_else(|| "—".to_owned(), |percent| percent.to_string());
    let style = format!(
        "width: {VALUE_WIDTH_PX}px; {} color: {tone};",
        TypeRole::SmallNumber.css()
    );
    rsx! {
        span {
            class: "flex-none text-right tabular-nums",
            style: "{style}",
            "data-snapcast-volume-value": "{text}",
            "{text}"
        }
    }
}
