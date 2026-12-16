//! The field's clear control (`gui-component-architecture` design D1): the
//! small CONTROL BASE icon button the field paints at its trailing end while it
//! holds text. Its press empties the draft through the field's own `on_input`
//! write, so the consumer has one way to write a draft, and the clear is that
//! write with an empty text.
//!
//! The control must not take the keyboard from its field: CONTROL BASE's field
//! look leaves the tab order and stops the press's default action, so the field
//! keeps the caret it had. A consumer that must put the keyboard back into the
//! cleared field, as the Library's Search does, names its `on_cleared` callback;
//! the control runs it after the empty write.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook};
use crate::window::components::field::style::field_clear_style;

/// The clear control, in its slot: its accessible name, the draft write it
/// empties, and the consumer's fact once the clear has run. Its tooltip is the
/// one short action label the shared framework paints (design D5 of
/// `gui-tooltips`), while its accessible name may name what it clears.
pub(super) fn paint_clear(
    label: String,
    on_input: Callback<String>,
    on_cleared: Option<Callback<()>>,
) -> Element {
    rsx! {
        div {
            style: field_clear_style(),
            IconButton {
                glyph: ControlGlyph::Close,
                label,
                tooltip: "Clear".to_owned(),
                look: IconButtonLook::Field,
                keeps_focus: true,
                attrs: vec![Attribute::new("data-field-clear", "", None, false)],
                onpress: move |()| {
                    on_input.call(String::new());
                    if let Some(on_cleared) = on_cleared {
                        on_cleared.call(());
                    }
                },
            }
        }
    }
}
