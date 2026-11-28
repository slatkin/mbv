//! The control level's text button (`gui-component-architecture` design D1,
//! D10): a text-only action with no fill and no border, in the muted ink. The
//! Settings screen's ghost kind is this control: an action that reads as a
//! word rather than as a box.

use dioxus_native::prelude::*;

use crate::window::components::control::style::{ControlFace, control_style, press};
use crate::window::components::cursor_reveal::cursor_reveal;

/// The props of the text button.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct TextButtonProps {
    /// The button's visible label.
    pub label: String,
    /// Whether the action is currently unavailable.
    #[props(default)]
    pub disabled: bool,
    /// Whether the keyboard cursor rests on the button while its pane holds
    /// the keyboard.
    #[props(default)]
    pub cursor: bool,
    /// A press on the button.
    #[props(default)]
    pub onpress: Option<Callback<()>>,
    /// The consumer's own attributes: its hooks and its content-entry facts.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The text button.
#[component]
pub fn TextButton(props: TextButtonProps) -> Element {
    let face = ControlFace {
        variant: "text",
        kind: None,
        tone: None,
        current: false,
        cursor: props.cursor,
    };
    let attrs = face.attrs(props.attrs);
    let onpress = props.onpress;
    let disabled = props.disabled;
    let mut reveal = cursor_reveal(props.cursor);
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            disabled: props.disabled,
            onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
            onclick: move |_| press(disabled, onpress),
            ..attrs,
            "{props.label}"
        }
    }
}
