//! The control level's checkbox (`gui-component-architecture` design D1, D10):
//! the square that leads a checkbox row — an outline while unchecked, the
//! accent fill with the check mark while checked. The box is decoration inside
//! the row's own pressable control, so it paints a `span` and takes no press.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint};
use crate::window::components::control::style::{ControlFace, control_style};

/// The check mark's box and stroke.
const CHECK_GLYPH: GlyphPaint = GlyphPaint {
    size: 11,
    stroke: 3.5,
};

/// The props of the checkbox box.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct CheckboxProps {
    /// Whether the box carries the check mark.
    pub checked: bool,
    /// Whether the box is decoration for assistive technology: the mark inside
    /// its row's own button.
    #[props(default)]
    pub aria_hidden: bool,
    /// The consumer's own attributes: its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The checkbox box.
#[component]
pub fn Checkbox(props: CheckboxProps) -> Element {
    let face = ControlFace {
        variant: "checkbox",
        kind: None,
        tone: None,
        current: props.checked,
        cursor: false,
    };
    let attrs = face.attrs(props.attrs);
    let check = props
        .checked
        .then(|| ControlGlyph::Check.paint(CHECK_GLYPH, ""));
    rsx! {
        span {
            style: control_style(),
            "aria-hidden": props.aria_hidden.then_some("true"),
            ..attrs,
            {check}
        }
    }
}
