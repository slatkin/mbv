//! The control level's checkbox (`gui-component-architecture` design D1, D10):
//! the square that leads a checkbox row — an outline while unchecked, the
//! accent fill with the check mark while checked. The box is decoration inside
//! the row's own pressable control, so it paints a `span` and takes no press.
//!
//! The look names the box's size, corner, border, fill, and check mark: the
//! Settings grid's 16 px box, the row menu's 14 px box beside its label, and
//! the Library collection dropdown's 14 px box.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint, glyph_box};
use crate::window::components::control::style::{ControlFace, control_style};

/// The box's look: its size, corner, border, and check mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckboxLook {
    /// The Settings checkbox grid's 16 px box.
    #[default]
    Grid,
    /// The row menu's 14 px box.
    Menu,
    /// The Library collection dropdown's 14 px box.
    Collections,
}

impl CheckboxLook {
    /// The look's `data-control-kind` name.
    fn name(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Menu => "menu",
            Self::Collections => "collections",
        }
    }

    /// The look's check mark box and stroke.
    fn glyph(self) -> GlyphPaint {
        match self {
            Self::Grid => GlyphPaint {
                size: 11,
                stroke: 3.5,
            },
            Self::Menu => GlyphPaint {
                size: 10,
                stroke: 3.0,
            },
            Self::Collections => GlyphPaint {
                size: 10,
                stroke: 2.0,
            },
        }
    }
}

/// The props of the checkbox box.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct CheckboxProps {
    /// Whether the box carries the check mark.
    pub checked: bool,
    /// The box's look; the Settings grid's box is the default.
    #[props(default)]
    pub look: CheckboxLook,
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
        kind: Some(props.look.name()),
        tone: None,
        current: props.checked,
        cursor: false,
    };
    let attrs = face.attrs(props.attrs);
    let check = props
        .checked
        .then(|| glyph_box(ControlGlyph::Check.paint(props.look.glyph(), "")));
    rsx! {
        span {
            style: control_style(),
            "aria-hidden": props.aria_hidden.then_some("true"),
            ..attrs,
            {check}
        }
    }
}
