//! The control level's hover action (`gui-component-architecture` design D1,
//! D10): the small ghost control a row paints at its trailing end while the
//! pointer is over it — Play, Enqueue, Shuffle, and the expand toggle. The
//! control rests hidden and the row host's `:hover` shows it, so the window
//! keeps no hover state; the reveal itself is the stylesheet's work.
//!
//! The control is the row button's sibling, never its child, and its press
//! stops at the control: a press or a double-click on it never reaches the
//! row's own pick or activation.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint, glyph_box};
use crate::window::components::control::style::{ControlFace, control_style};

/// The control's glyph box and stroke.
const ACTION_GLYPH: GlyphPaint = GlyphPaint {
    size: 14,
    stroke: 2.0,
};

/// The props of the hover action.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct HoverActionProps {
    /// The action's name, as the `data-row-action` attribute paints it.
    pub action: &'static str,
    /// The control's accessible name: it may name the row, as `Play {row_name}`
    /// does.
    pub label: String,
    /// The control's tooltip: the short action label the pointer's hover paints
    /// (design D1 of `gui-tooltips`), never the row's name.
    pub tooltip: String,
    /// The control's glyph.
    pub glyph: ControlGlyph,
    /// A press on the control.
    pub onpress: Callback<()>,
}

/// The hover action.
#[component]
pub fn HoverAction(props: HoverActionProps) -> Element {
    let face = ControlFace {
        variant: "hover-action",
        kind: None,
        tone: None,
        current: false,
        cursor: false,
    };
    let attrs = face.attrs(vec![Attribute::new(
        "data-row-action",
        props.action,
        None,
        false,
    )]);
    let glyph = glyph_box(props.glyph.paint(ACTION_GLYPH, ""));
    let onpress = props.onpress;
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            "aria-label": "{props.label}",
            "data-tooltip": "{props.tooltip}",
            onclick: move |event: MouseEvent| {
                event.stop_propagation();
                onpress.call(());
            },
            ondoubleclick: move |event: MouseEvent| event.stop_propagation(),
            ..attrs,
            {glyph}
        }
    }
}
