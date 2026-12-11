//! The field's shared paint (`gui-component-architecture` design D10, change
//! `per-source-settings-pages` design D11): the inline styles the frame, the
//! input, the clear control's slot, the required mark, and the error line read,
//! and the attribute that keys the look in the stylesheet. Every value is one of
//! the field tokens `assets/app.css` sets at the field's root, so no style here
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

/// A secret input's face, appended to the look's own input style: every
/// character paints as a disc while the input keeps the typed text. Blitz
/// paints a password input's text as typed, so the mask is the face's, and every
/// secret field takes it from this one place.
pub(super) fn field_secret_input_style() -> &'static str {
    "font-family: var(--field-secret-font-family); "
}

/// A secret field's row, which holds the input and its show/hide control: the
/// control takes the row's trailing edge, so it sits at the input's edge
/// whatever direction the look lays the frame (a Settings field stacks its
/// label above the input, and every other look paints one row already).
pub(super) fn field_secret_row_style() -> &'static str {
    "box-sizing: border-box; display: flex; align-items: center; gap: 6px; min-width: 0; "
}

/// The input inside a secret field's row: it takes the row's width, so the
/// control takes the trailing edge and the typed text keeps its box.
pub(super) fn field_secret_row_input_style() -> &'static str {
    "flex: 1 1 auto; min-width: 0; "
}

/// The show/hide control's slot: the trailing item of the secret field's row,
/// sized by the control itself.
pub(super) fn field_reveal_style() -> &'static str {
    "display: flex; align-items: center; flex: none; "
}

/// A required field's mark: the ` *` after the label, in the required mark's
/// own ink. The mark takes no press, so a press on it reaches the field's frame
/// and hands the input the focus.
pub(super) fn field_required_style() -> &'static str {
    concat!(
        "pointer-events: none; ",
        "color: var(--field-required-ink); ",
    )
}

/// A refused field's input edge: the invalid border token, appended to the
/// look's own input style, so the refusal paints over whatever edge the look
/// paints.
pub(super) fn field_invalid_input_style() -> &'static str {
    "border: var(--field-invalid-border); "
}

/// A refused field's error line: the refusal's message under the input, in the
/// destructive ink.
pub(super) fn field_error_style() -> &'static str {
    concat!(
        "line-height: 1.35; ",
        "color: var(--field-invalid-ink); ",
        "font-size: var(--field-error-font-size); ",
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
/// that names its field with a label above the input paints none by default. A
/// saved credential's mask paints in the same box, which the look moves onto the
/// input's own box (change `unify-service-setup-lifecycle`, design D6).
pub(super) fn field_placeholder_style() -> &'static str {
    concat!(
        "position: absolute; ",
        "display: var(--field-placeholder-display); ",
        "align-items: center; ",
        "left: var(--field-placeholder-inset); ",
        "right: 0; ",
        "top: var(--field-placeholder-top); ",
        "bottom: var(--field-placeholder-bottom); ",
        "height: var(--field-placeholder-height); ",
        "overflow: hidden; ",
        "white-space: nowrap; ",
        "pointer-events: none; ",
        "color: var(--field-placeholder-ink); ",
        "font-family: var(--field-input-font-family); ",
        "font-size: var(--field-input-font-size); ",
    )
}

/// A saved credential's mask, appended to the hint's style: the typed text's own
/// ink and the secret input's face, so a stored password reads as the standard
/// run of discs every password box paints, in the box the hint would fill
/// (change `unify-service-setup-lifecycle`, design D6).
pub(super) fn field_saved_mask_style() -> &'static str {
    concat!(
        "color: var(--field-input-ink); ",
        "font-family: var(--field-secret-font-family); ",
    )
}

/// The frame's attributes: its look, followed by the consumer's own hooks.
pub(super) fn field_attrs(look: FieldLook, extra: Vec<Attribute>) -> Vec<Attribute> {
    let mut attrs = vec![Attribute::new("data-field", look.name(), None, false)];
    attrs.extend(extra);
    attrs
}
