//! The field's shared paint (`gui-component-architecture` design D10): the
//! inline styles the frame, the input, and the clear control's slot read, and
//! the attribute that keys the look in the stylesheet. Every value is one of the
//! field tokens `assets/app.css` sets at the field's root, so no style here
//! names a colour, size, or radius of its own, and only this level paints them.

use dioxus_native::prelude::*;

use crate::window::components::field::look::FieldLook;

/// The frame's inline style: the box around the label, the input, and the clear
/// control's slot. Its bottom border is its own token because a menu popover's
/// filter row paints a divider and no other edge. The frame is positioned: the
/// empty field's hint anchors to it, over the input's text box.
pub(super) fn field_frame_style() -> &'static str {
    concat!(
        "box-sizing: border-box; ",
        "position: relative; ",
        "display: flex; ",
        "flex-direction: var(--field-direction); ",
        "align-items: var(--field-align); ",
        "width: var(--field-width); ",
        "min-width: var(--field-min-width); ",
        "height: var(--field-height); ",
        "padding: var(--field-padding); ",
        "gap: var(--field-gap); ",
        "background: var(--field-fill); ",
        "border: var(--field-border); ",
        "border-bottom: var(--field-border-bottom); ",
        "border-radius: var(--field-radius); ",
        "color: var(--field-ink); ",
        "font-size: var(--field-font-size); ",
        "flex: var(--field-flex); ",
    )
}

/// The input's inline style: the typed text's own box, its box and face, and
/// no outline — a field's focus is the window's cursor, not the platform's
/// ring.
pub(super) fn field_input_style() -> &'static str {
    concat!(
        "box-sizing: border-box; ",
        "width: var(--field-input-width); ",
        "min-width: var(--field-input-min-width); ",
        "height: var(--field-input-height); ",
        "padding: var(--field-input-padding); ",
        "flex: var(--field-input-flex); ",
        "background: var(--field-input-fill); ",
        "border: var(--field-input-border); ",
        "border-radius: var(--field-input-radius); ",
        "outline: none; ",
        "color: var(--field-input-ink); ",
        "font-family: var(--field-input-font-family); ",
        "font-size: var(--field-input-font-size); ",
    )
}

/// The clear control's slot: in the frame's row after the input, or overlaid on
/// the input's trailing end — an overlaid slot anchors to the frame, which is
/// the positioned box the field paints.
pub(super) fn field_clear_style() -> &'static str {
    concat!(
        "position: var(--field-clear-position); ",
        "right: var(--field-clear-right); ",
        "top: var(--field-clear-top); ",
        "transform: var(--field-clear-transform); ",
    )
}

/// The empty field's hint: the placeholder over the input's text box, in the
/// typed text's face, dimmed to the hint's own ink. It takes no press, so a
/// press on it reaches the field's frame and hands the input the focus. A look
/// that names its field with a label above the input paints none.
pub(super) fn field_placeholder_style() -> &'static str {
    concat!(
        "position: absolute; ",
        "display: var(--field-placeholder-display); ",
        "align-items: center; ",
        "left: var(--field-placeholder-inset); ",
        "right: 0; ",
        "top: var(--field-placeholder-top, 0); ",
        "bottom: 0; ",
        "height: var(--field-placeholder-height, auto); ",
        "overflow: hidden; ",
        "white-space: nowrap; ",
        "pointer-events: none; ",
        "color: var(--field-placeholder-ink); ",
        "font-family: var(--field-input-font-family); ",
        "font-size: var(--field-input-font-size); ",
    )
}

/// The frame's attributes: its look, followed by the consumer's own hooks.
pub(super) fn field_attrs(look: FieldLook, extra: Vec<Attribute>) -> Vec<Attribute> {
    let mut attrs = vec![Attribute::new("data-field", look.name(), None, false)];
    attrs.extend(extra);
    attrs
}
