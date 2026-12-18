//! MENU's range row (`add-snapcast-service` design D6, D14, `design-slider.md`
//! S1, S7): a label, its value, a slider that fills the card, and the range's
//! ends, painted above the entries.
//!
//! The row is data, like [`MenuFilter`](super::MenuFilter): the label, the
//! value, the range, the value's text, the unit, and the callbacks. MENU still
//! takes no `Element` (design D2 of `gui-component-architecture`), and the
//! row's press and drag report through the consumer's slide callback, which
//! maps a pointer over the track to a value. The mapping is pure, so a test
//! needs no layout to press it.
//!
//! The row names no colour of its own: the track reads the control token, the
//! fill and the thumb read the partial token, and the sizes are part constants
//! beside the mockup's own.

use dioxus_native::prelude::*;

use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::input::{
    capture_pointer, f32_from_f64, primary_pointer, slider_key_step, slider_value_at,
};
use crate::window::tokens::TypeRole;

/// The track's width before the first measure, in logical pixels: the chooser
/// card's least width (260) less its own padding and the row's, which is where
/// the track lands on the first frame. The painted track fills the row, so
/// every press maps over the width the window measured, and this value only
/// answers a press that arrives before that measure.
const TRACK_PX: f32 = 232.0;

/// The track's thickness, in logical pixels.
const TRACK_HEIGHT_PX: f32 = 4.0;

/// The thumb's width and height, in logical pixels.
const THUMB_PX: f32 = 12.0;

/// The value field's slot, in logical pixels, beside the label.
const VALUE_WIDTH_PX: f32 = 64.0;

/// The paint of one of the range's numbers — its value, its unit, and the
/// range's ends: `layout`'s declarations, then the small number role (D1 of
/// `gui-ui-refresh`) in `ink`.
fn number_style(layout: &str, ink: &str) -> String {
    format!("{layout}{} color: {ink};", TypeRole::SmallNumber.css())
}

/// The range row's data and the callbacks its slider and value report.
#[derive(Clone, PartialEq)]
pub struct MenuRange {
    /// The row's label, before the value.
    pub label: String,
    /// The value the slider paints: a value past the range paints at its end.
    pub value: i64,
    /// The range's least value.
    pub min: i64,
    /// The range's greatest value.
    pub max: i64,
    /// The editable value's text.
    pub text: String,
    /// The unit painted after the value.
    pub unit: String,
    /// A slider press or drag: the value the pointer names.
    pub on_slide: Callback<i64>,
    /// A keystroke in the value field: the new text. `None` paints the value as
    /// plain text, for a row whose slider is its one control (the Speaker
    /// control's volume, `local-audio-output` design D8).
    pub on_input: Option<Callback<String>>,
    /// A bare Enter in the value field.
    pub on_commit: Option<Callback<()>>,
    /// A bare Esc in the value field.
    pub on_cancel: Option<Callback<()>>,
}

impl std::fmt::Debug for MenuRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuRange")
            .field("label", &self.label)
            .field("value", &self.value)
            .field("min", &self.min)
            .field("max", &self.max)
            .field("text", &self.text)
            .field("unit", &self.unit)
            .finish_non_exhaustive()
    }
}

/// Where a value sits on the range, in percent: a value past either end sits
/// at that end.
fn percent(value: i64, min: i64, max: i64) -> i64 {
    let span = max.saturating_sub(min);
    if span == 0 {
        return 0;
    }
    value
        .clamp(min, max)
        .saturating_sub(min)
        .saturating_mul(100)
        / span
}

/// The row: the label and its editable value, then the slider, then the
/// range's ends.
pub(super) fn paint_range(range: &MenuRange) -> Element {
    let min = range.min;
    let max = range.max;
    let label = range.label.clone();
    let value_text = range.text.clone();
    let unit = range.unit.clone();
    // The value's hook, the value text itself, as the rename field's hook
    // carries its draft: a test reads the painted value through it.
    let value_attr = Attribute::new("data-menu-range-value", value_text.clone(), None, false);
    let max_label = format!("{max} {unit}");
    let value_label = format!("{} in {unit}", range.label);
    // The value the label line carries: the editable field the consumer asked
    // for through `on_input`, or plain text for a row whose slider is its one
    // control. Both carry `data-menu-range-value`, so a test reads the value
    // once whatever the row's consumer chose.
    let value = match range.on_input {
        Some(on_input) => rsx! {
            div {
                style: "width: {VALUE_WIDTH_PX}px; display: flex; flex: none;",
                Field {
                    value: value_text.clone(),
                    look: FieldLook::Filter,
                    aria_label: value_label,
                    on_input,
                    on_commit: range.on_commit,
                    on_cancel: range.on_cancel,
                    input_attrs: vec![value_attr],
                }
            }
            span {
                style: number_style("", "var(--canvas-muted)"),
                "data-menu-range-unit": "",
                "{unit}"
            }
        },
        None => rsx! {
            span {
                style: number_style("flex: none; ", "var(--canvas-ink)"),
                "data-menu-range-value": "{value_text}",
                "{value_text}"
            }
            span {
                style: number_style("", "var(--canvas-muted)"),
                "data-menu-range-unit": "",
                "{unit}"
            }
        },
    };
    rsx! {
        div {
            "data-menu-range": "{label}",
            style: "display: flex; flex-direction: column; gap: 6px; padding: 6px 10px 8px;",
            div {
                style: "display: flex; align-items: center; gap: 10px;",
                span { style: "flex: 1;", "{label}" }
                {value}
            }
            {range_slider(range)}
            div {
                style: number_style("display: flex; justify-content: space-between; ", "var(--canvas-ordinal)"),
                span { "{min}" }
                span { "{max_label}" }
            }
        }
    }
}

/// The row's slider: the track, its fill and thumb, the arrow-key steps, and
/// the press and the captured drag that report through `on_slide`. The track
/// fills the card, so a press maps over the width the window measured.
fn range_slider(range: &MenuRange) -> Element {
    let value = range.value;
    let min = range.min;
    let max = range.max;
    let percent = percent(value, min, max);
    let slide = range.on_slide;
    let mut track_width = use_signal(|| TRACK_PX);
    let slide_at = move |event: PointerEvent| {
        let width = *track_width.peek();
        let value = slider_value_at(event.data.element_coordinates().x, width, min, max);
        slide.call(value);
    };
    // The drag the press arms (design D4), as the volume slider's press does
    // (`paint/slider.rs`): the press captures the pointer on this slider, so a
    // drag's moves reach it wherever the pointer goes, and the armed fact
    // gates the moves, so a capture that failed still moves only the slider
    // the press landed on (PR 1091 review, 2026-12-03).
    let mut drag_armed = use_signal(|| false);
    let mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let slider_label = format!("{} slider", range.label);
    rsx! {
        div {
            role: "slider",
            tabindex: 0,
            "data-menu-range-slider": "",
            "aria-label": "{slider_label}",
            "aria-valuemin": "{min}",
            "aria-valuemax": "{max}",
            "aria-valuenow": "{value}",
            style: "position: relative; width: 100%; height: 16px; cursor: pointer;",
            // A focused slider takes the arrow keys as a native range
            // control does (`add-snapcast-service` task 7.8): one step per
            // press, inside the range.
            onkeydown: move |event: KeyboardEvent| {
                let Some(step) = slider_key_step(&event.key().to_string()) else {
                    return;
                };
                event.stop_propagation();
                slide.call(value.saturating_add(step).clamp(min, max));
            },
            onmounted: move |event: Event<MountedData>| {
                let mut mounted = mounted;
                mounted.set(Some(event.clone()));
                // The first measure: the painted track fills the card, so the
                // press mapping reads its laid-out width rather than a
                // constant beside it.
                spawn(async move {
                    if let Ok(rect) = event.get_client_rect().await {
                        let width = f32_from_f64(rect.width());
                        if width > 0.0 {
                            track_width.set(width);
                        }
                    }
                });
            },
            // A resize re-measures the track, so a card that grew for a long
            // heading or a window that changed scale keeps the mapping true.
            onresize: move |event: Event<ResizeData>| {
                if let Ok(border) = event.data().get_border_box_size() {
                    let width = f32_from_f64(border.width);
                    if width > 0.0 {
                        track_width.set(width);
                    }
                }
            },
            onpointerdown: move |event: PointerEvent| {
                if !primary_pointer(&event) {
                    return;
                }
                event.stop_propagation();
                drag_armed.set(true);
                capture_pointer(mounted, event.pointer_id());
                slide_at(event);
            },
            onpointermove: move |event: PointerEvent| {
                if !*drag_armed.peek() {
                    return;
                }
                event.stop_propagation();
                slide_at(event);
            },
            onpointerup: move |_: PointerEvent| drag_armed.set(false),
            onlostpointercapture: move |_: PointerEvent| drag_armed.set(false),
            span {
                style: "position: absolute; left: 0; right: 0; top: 50%; height: {TRACK_HEIGHT_PX}px; transform: translateY(-50%); border-radius: 2px; background: var(--canvas-library-control);",
            }
            span {
                "data-menu-range-fill": "",
                style: "position: absolute; left: 0; width: {percent}%; top: 50%; height: {TRACK_HEIGHT_PX}px; transform: translateY(-50%); border-radius: 2px; background: var(--canvas-partial);",
            }
            span {
                "data-menu-range-thumb": "",
                style: "position: absolute; left: {percent}%; top: 50%; width: {THUMB_PX}px; height: {THUMB_PX}px; transform: translate(-50%, -50%); border-radius: 9999px; background: var(--canvas-partial);",
            }
        }
    }
}

#[cfg(test)]
mod tests;
