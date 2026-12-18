//! The control level's pick button (`gui-component-architecture` design D1,
//! D10): the control that shows a row's value and opens the row's values — the
//! value and a chevron, in the raised fill and the control border. A press
//! runs the row's activation, the same one the keyboard's Enter runs, so the
//! pointer and the keyboard open one menu. The menu is POPUP BASE's; this
//! control paints the button alone.
//!
//! A consumer whose press-outside close runs at a screen root takes the press's
//! `pointerdown` through [`PickButtonProps::onpointerdown`]: the control calls
//! it and then stops the press there, so the root never reads the trigger as an
//! outside press.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint, glyph_box};
use crate::window::components::control::style::{ControlFace, control_style, press};
use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::tokens::TypeRole;
use crate::window::truncate::{TextStyle, Truncate};

/// The pick button's look: the row's raised box, or a Settings form's field box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickLook {
    /// A setting row's value control.
    #[default]
    Row,
    /// A Settings form's field-shaped control (the Feeds kind pick).
    Field,
}

impl PickLook {
    /// The look's `data-control-kind` name.
    fn name(self) -> &'static str {
        match self {
            Self::Row => "row",
            Self::Field => "field",
        }
    }

    /// The value's measure: the body role every look paints (D1 of
    /// `gui-ui-refresh`), so the value reads as the control's own text.
    fn text(self) -> TextStyle {
        match self {
            Self::Row | Self::Field => TypeRole::Body.text_style(),
        }
    }
}

/// The chevron's box and stroke.
const CHEVRON_GLYPH: GlyphPaint = GlyphPaint {
    size: 12,
    stroke: 2.2,
};

/// The props of the pick button.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct PickButtonProps {
    /// The value the row shows now, already formatted by the consumer.
    pub value: String,
    /// The control's look; the row's raised box is the default.
    #[props(default)]
    pub look: PickLook,
    /// The control's accessible name, already formatted by the consumer.
    pub label: String,
    /// Whether the row's menu is open.
    pub expanded: bool,
    /// Whether the pick cannot be operated.
    #[props(default)]
    pub disabled: bool,
    /// Whether the keyboard cursor rests on the pick while its pane holds the
    /// keyboard.
    #[props(default)]
    pub cursor: bool,
    /// A press on the button: the row's activation.
    pub onpress: Callback<()>,
    /// The press's `pointerdown`, before the control stops it.
    #[props(default)]
    pub onpointerdown: Option<EventHandler<PointerEvent>>,
    /// The consumer's own attributes: its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The pick button.
#[component]
pub fn PickButton(props: PickButtonProps) -> Element {
    let look = props.look;
    let face = ControlFace {
        variant: "pick",
        kind: Some(look.name()),
        tone: None,
        current: false,
        cursor: props.cursor,
    };
    let attrs = face.attrs(props.attrs);
    let onpress = props.onpress;
    let onpointerdown = props.onpointerdown;
    let disabled = props.disabled;
    // The pick that paints the cursor reveals itself, as every cursor stop
    // does.
    let mut reveal = cursor_reveal(props.cursor);
    let chevron = glyph_box(ControlGlyph::ChevronDown.paint(CHEVRON_GLYPH, ""));
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            "aria-label": "{props.label}",
            "aria-haspopup": "menu",
            "aria-expanded": "{props.expanded}",
            disabled: props.disabled,
            onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
            onpointerdown: move |event: PointerEvent| {
                if let Some(onpointerdown) = onpointerdown {
                    onpointerdown.call(event.clone());
                }
                event.stop_propagation();
            },
            onclick: move |_| press(disabled, Some(onpress)),
            ..attrs,
            Truncate {
                text: props.value.clone(),
                class: "min-w-0".to_owned(),
                style: look.text(),
            }
            {chevron}
        }
    }
}
