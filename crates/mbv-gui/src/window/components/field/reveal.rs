//! A secret field's show/hide control (change `unify-service-setup-lifecycle`,
//! design D6): the CONTROL BASE icon button the field paints at its input's
//! trailing edge, so the typed text can be read and masked again. The Lucide
//! `eye` paints while the field masks its text and `eye-off` while it shows it,
//! and the control's press flips the shown fact the window holds for the field.
//!
//! The control must not take the keyboard from its field, as the clear control
//! must not: CONTROL BASE's field look leaves the tab order and stops the
//! press's default action, so the field keeps the caret it had. The keyboard's
//! way to the control is its own content-cursor entry, after its field.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook};
use crate::window::components::field::input::SecretReveal;
use crate::window::components::field::style::field_reveal_style;

/// The show/hide control, in its slot: the glyph the shown fact names, the name
/// and the short tooltip that say what a press does, and the press that flips
/// the fact. The accessible name carries `aria_label`'s text; the tooltip is the
/// one short action label the shared framework paints (design D5 of
/// `gui-tooltips`).
pub(super) fn paint_reveal(reveal: SecretReveal, aria_label: &str) -> Element {
    let SecretReveal {
        shown,
        onpress,
        attrs,
    } = reveal;
    let (glyph, action) = if shown {
        (ControlGlyph::EyeOff, "Hide")
    } else {
        (ControlGlyph::Eye, "Show")
    };
    let label = format!("{action} {aria_label}");
    rsx! {
        div {
            style: field_reveal_style(),
            "data-field-reveal": if shown { "shown" } else { "hidden" },
            IconButton {
                glyph,
                label,
                tooltip: action.to_owned(),
                look: IconButtonLook::Field,
                keeps_focus: true,
                attrs,
                onpress: move |()| onpress.call(()),
            }
        }
    }
}
