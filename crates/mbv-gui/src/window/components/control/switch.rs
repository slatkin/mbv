//! The control level's switch (`gui-component-architecture` design D1, D10): a
//! track with a knob, `role="switch"` and `aria-checked` for assistive
//! technology, and the accent fill while it is on. A press runs the same store
//! function the keyboard's Space runs, so the two paths share one effect.

use dioxus_native::prelude::*;

use crate::window::components::control::style::{ControlFace, control_style, press};

/// The props of the switch.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct SwitchProps {
    /// The toggle's accessible name.
    pub label: String,
    /// Whether the toggle is on.
    pub checked: bool,
    /// Whether the toggle cannot be operated.
    #[props(default)]
    pub disabled: bool,
    /// A press on the track.
    pub onpress: Callback<()>,
    /// The consumer's own attributes: its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The switch.
#[component]
pub fn Switch(props: SwitchProps) -> Element {
    let face = ControlFace {
        variant: "switch",
        kind: None,
        tone: None,
        current: false,
        cursor: false,
    };
    let attrs = face.attrs(props.attrs);
    let checked = props.checked;
    let onpress = props.onpress;
    let disabled = props.disabled;
    rsx! {
        button {
            "type": "button",
            role: "switch",
            "aria-checked": "{checked}",
            "aria-label": "{props.label}",
            style: control_style(),
            disabled: props.disabled,
            onclick: move |_| press(disabled, Some(onpress)),
            ..attrs,
            span { "aria-hidden": "true", "data-control-knob": "" }
        }
    }
}
