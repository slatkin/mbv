//! The control level's icon button (`gui-component-architecture` design D1,
//! D10): a glyph alone in a square box, in the looks the window paints. The
//! header look is the list headers' 28 px bordered control; the field look is
//! the small clear control a text field carries while it holds text.
//!
//! A field's clear control must not take the keyboard from its field: Blitz
//! clears the DOM focus on a click that matches no text input, and a blurred
//! filter closes. Such a control leaves the tab order and stops the click's
//! default action, so the field keeps the caret it had.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint};
use crate::window::components::control::style::{ControlFace, control_style, press_now};

/// The button's look: its box, its border, and its glyph's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconButtonLook {
    /// The list header's 28 px bordered control.
    #[default]
    Header,
    /// A text field's small clear control.
    Field,
}

impl IconButtonLook {
    /// The look's `data-control-kind` name.
    fn name(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::Field => "field",
        }
    }

    /// The look's glyph box and stroke.
    fn glyph(self) -> GlyphPaint {
        match self {
            Self::Header => GlyphPaint {
                size: 14,
                stroke: 1.6,
            },
            Self::Field => GlyphPaint {
                size: 12,
                stroke: 2.0,
            },
        }
    }
}

/// The props of the icon button.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct IconButtonProps {
    /// The control's glyph.
    pub glyph: ControlGlyph,
    /// The control's accessible name, which is also its tooltip.
    pub label: String,
    /// The control's look; the header look is the default.
    #[props(default)]
    pub look: IconButtonLook,
    /// Whether the glyph spins: a refresh in flight.
    #[props(default)]
    pub spin: bool,
    /// Whether a press must leave the DOM focus where it is, and the control
    /// out of the tab order: a field's clear control.
    #[props(default)]
    pub keeps_focus: bool,
    /// A press on the control.
    #[props(default)]
    pub onpress: Option<Callback<()>>,
    /// The consumer's own attributes: its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The icon button.
#[component]
pub fn IconButton(props: IconButtonProps) -> Element {
    let face = ControlFace {
        variant: "icon",
        kind: Some(props.look.name()),
        tone: None,
        current: false,
        cursor: false,
    };
    let attrs = face.attrs(props.attrs);
    let onpress = props.onpress;
    let keeps_focus = props.keeps_focus;
    let glyph_class = if props.spin { "animate-spin" } else { "" };
    let glyph = props.glyph.paint(props.look.glyph(), glyph_class);
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            "aria-label": "{props.label}",
            title: "{props.label}",
            tabindex: keeps_focus.then_some(-1),
            onclick: move |event: MouseEvent| {
                if keeps_focus {
                    event.prevent_default();
                }
                press_now(onpress);
            },
            ..attrs,
            {glyph}
        }
    }
}
