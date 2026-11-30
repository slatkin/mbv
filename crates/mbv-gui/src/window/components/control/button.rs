//! The control level's block button (`gui-component-architecture` design D1,
//! D10): the 36 px labelled button in the kinds the Settings screen paints.
//! The secondary kind is the base's default; the primary kind is the accent
//! fill with the ink text, the destructive kind is the destructive outline,
//! and the chord kind is the secondary box around a key chord in the mono
//! face. A disabled button paints as unavailable and takes no press.

use dioxus_native::prelude::*;

use crate::window::components::control::style::{ControlFace, control_style, press, press_shifted};
use crate::window::components::cursor_reveal::cursor_reveal;

/// The button's kind: the fill, the border, and the ink it paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonKind {
    /// The raised fill and the control border.
    #[default]
    Secondary,
    /// The accent fill and the ink text.
    Primary,
    /// The destructive outline and text.
    Destructive,
    /// The secondary box around a key chord, in the mono face.
    Chord,
}

impl ButtonKind {
    /// The kind's `data-control-kind` name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Secondary => "secondary",
            Self::Primary => "primary",
            Self::Destructive => "destructive",
            Self::Chord => "chord",
        }
    }
}

/// The props of the block button.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct ButtonProps {
    /// The button's visible label.
    pub label: String,
    /// The button's kind; secondary is the default.
    #[props(default)]
    pub kind: ButtonKind,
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
    /// A press that reports whether Shift was held. When set, it runs in place
    /// of `onpress`: a stepper's press steps by ten with Shift.
    #[props(default)]
    pub onpress_shift: Option<Callback<bool>>,
    /// The consumer's own attributes: its hooks and its content-entry facts.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The block button.
#[component]
pub fn Button(props: ButtonProps) -> Element {
    let face = ControlFace {
        variant: "button",
        kind: Some(props.kind.name()),
        tone: None,
        current: false,
        cursor: props.cursor,
    };
    let attrs = face.attrs(props.attrs);
    let onpress = props.onpress;
    let onpress_shift = props.onpress_shift;
    let disabled = props.disabled;
    // The button that paints the cursor reveals itself, as every cursor row
    // does.
    let mut reveal = cursor_reveal(props.cursor);
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            disabled: props.disabled,
            onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
            onclick: move |event: MouseEvent| match onpress_shift {
                Some(onpress_shift) => press_shifted(
                    disabled,
                    onpress_shift,
                    event.modifiers().contains(Modifiers::SHIFT),
                ),
                None => press(disabled, onpress),
            },
            ..attrs,
            "{props.label}"
        }
    }
}
