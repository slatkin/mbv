//! The control level's text button (`gui-component-architecture` design D1,
//! D10): a text-only action with no fill and no border, in the muted ink. The
//! Settings screen's ghost kind is this control: an action that reads as a
//! word rather than as a box. The toolbar kind is the transport row's two
//! skip controls, whose label is the amount they seek in the mono face.

use dioxus_native::prelude::*;

use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::RegionTarget;
use crate::window::channel::CoreLink;
use crate::window::components::control::style::{ControlFace, control_style, press};
use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::layout::region_set::MarkHandler;

/// The button's kind: its look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextButtonKind {
    /// A word with no box, in the muted ink.
    #[default]
    Plain,
    /// One of the transport row's 30 px skip squares, in the mono face.
    Toolbar,
}

impl TextButtonKind {
    /// The kind's `data-control-kind` name, `None` for the bare word.
    fn name(self) -> Option<&'static str> {
        match self {
            Self::Plain => None,
            Self::Toolbar => Some("toolbar"),
        }
    }
}

/// The props of the text button.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct TextButtonProps {
    /// The button's visible label.
    pub label: String,
    /// The button's kind; the plain kind is the default.
    #[props(default)]
    pub kind: TextButtonKind,
    /// The button's tooltip, where the button paints one.
    #[props(default)]
    pub title: Option<String>,
    /// Whether the action is currently unavailable.
    #[props(default)]
    pub disabled: bool,
    /// Whether the keyboard cursor rests on the button while its pane holds
    /// the keyboard.
    #[props(default)]
    pub cursor: bool,
    /// The control's mounted hook: the region a surface reports for it. A
    /// control that names a target attaches none.
    #[props(default)]
    pub onmount: Option<MarkHandler>,
    /// The target the button's press sends as a pointer act (design D8, task
    /// 10.4): the button names what it painted and the core runs the
    /// per-target handling, so it reports no region and no point is resolved.
    #[props(default)]
    pub target: Option<RegionTarget>,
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
        kind: props.kind.name(),
        tone: None,
        current: false,
        cursor: props.cursor,
    };
    let attrs = face.attrs(props.attrs);
    let onpress = props.onpress;
    let target = props.target;
    // The press a button with a target sends (design D8): the act naming what it
    // painted. A tree with no link — a headless test paints none — sends
    // nothing.
    let act = target.zip(try_consume_context::<CoreLink>());
    // A button that names a target reports no region: the core's hit map would
    // dispatch the same press a second time, so the caller's mark is not
    // attached.
    let onmount = if target.is_some() {
        None
    } else {
        props.onmount
    };
    let disabled = props.disabled;
    let title = props.title.clone();
    let mut reveal = cursor_reveal(props.cursor);
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            title: title,
            disabled: props.disabled,
            onmounted: move |event| {
                reveal.set(Some(event.clone()));
                if let Some(onmount) = onmount {
                    onmount.call(event);
                }
            },
            onclick: move |_| {
                if disabled {
                    return;
                }
                if let Some((target, link)) = &act {
                    link.pointer_act(GuiPointerAct {
                        target: *target,
                        gesture: GuiPointerGesture::Press,
                    });
                }
                press(disabled, onpress);
            },
            ..attrs,
            "{props.label}"
        }
    }
}
