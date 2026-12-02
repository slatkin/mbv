//! MENU's range row (`add-snapcast-service` design D6, D14, `design-slider.md`
//! S1, S7): a label, a slider, an editable value beside it, and the range's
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

use dioxus_native::prelude::dioxus_html::input_data::MouseButton;
use dioxus_native::prelude::*;

use mbv_emby_model::saturating_i64_from_f64;

use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::input::slider_key_step;

/// The slider track's width, in logical pixels: the slider maps a pointer's
/// offset from its left edge over this width, so no layout is read. The canvas
/// menu card holds it inside its padding.
const TRACK_PX: f32 = 196.0;

/// The track's thickness, in logical pixels.
const TRACK_HEIGHT_PX: f32 = 4.0;

/// The thumb's width and height, in logical pixels.
const THUMB_PX: f32 = 12.0;

/// The value field's slot, in logical pixels, beside the label.
const VALUE_WIDTH_PX: f32 = 64.0;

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
    /// A keystroke in the value field: the new text.
    pub on_input: Callback<String>,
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

/// The value a pointer at `x` names on a track `width` pixels wide: the
/// fraction of the track mapped over `min..=max`, rounded, and held inside the
/// range.
pub(super) fn value_at(x: f64, width: f32, min: i64, max: i64) -> i64 {
    let fraction = (x / f64::from(width)).clamp(0.0, 1.0);
    let span = max.saturating_sub(min);
    let span = u32::try_from(span).unwrap_or(u32::MAX);
    let offset = saturating_i64_from_f64((fraction * f64::from(span)).round());
    min.saturating_add(offset)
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
    let value = range.value;
    let min = range.min;
    let max = range.max;
    let percent = percent(value, min, max);
    let slide = range.on_slide;
    let on_slide = Callback::new(move |event: PointerEvent| {
        event.stop_propagation();
        let value = value_at(event.data.element_coordinates().x, TRACK_PX, min, max);
        slide.call(value);
    });
    let label = range.label.clone();
    let value_text = range.text.clone();
    let unit = range.unit.clone();
    let max_label = format!("{max} {unit}");
    let slider_label = format!("{} slider", range.label);
    let value_label = format!("{} in {unit}", range.label);
    rsx! {
        div {
            "data-menu-range": "{label}",
            style: "display: flex; flex-direction: column; gap: 6px; padding: 6px 10px 8px;",
            div {
                style: "display: flex; align-items: center; gap: 10px;",
                span { style: "flex: 1;", "{label}" }
                div {
                    style: "width: {VALUE_WIDTH_PX}px; display: flex; flex: none;",
                    Field {
                        value: value_text,
                        look: FieldLook::Filter,
                        aria_label: value_label,
                        on_input: range.on_input,
                        on_commit: range.on_commit,
                        on_cancel: range.on_cancel,
                        input_attrs: vec![Attribute::new("data-menu-range-value", "", None, false)],
                    }
                }
                span {
                    class: "font-mono",
                    style: "font-size: 11px; color: var(--canvas-muted);",
                    "data-menu-range-unit": "",
                    "{unit}"
                }
            }
            div {
                role: "slider",
                tabindex: 0,
                "data-menu-range-slider": "",
                "aria-label": "{slider_label}",
                "aria-valuemin": "{min}",
                "aria-valuemax": "{max}",
                "aria-valuenow": "{value}",
                style: "position: relative; width: {TRACK_PX}px; height: 16px; cursor: pointer;",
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
                onpointerdown: move |event: PointerEvent| on_slide.call(event),
                onpointermove: move |event: PointerEvent| {
                    if !event.data.held_buttons().contains(MouseButton::Primary) {
                        return;
                    }
                    event.stop_propagation();
                    on_slide.call(event);
                },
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
            div {
                class: "font-mono",
                style: "display: flex; justify-content: space-between; font-size: 10px; color: var(--canvas-ordinal);",
                span { "{min}" }
                span { "{max_label}" }
            }
        }
    }
}

#[cfg(test)]
mod tests;
