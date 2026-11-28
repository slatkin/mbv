//! The control level's pill (`gui-component-architecture` design D1, D10): a
//! compact rounded label, in the three kinds the window paints. The action
//! kind is a pressable pill — the Hero's Play, Shuffle, and Enqueue, and the
//! player panel's chips — with an optional glyph. The badge kind is a state
//! badge with a leading dot, and the label kind is the bare word the status
//! bars paint: both are decoration, and neither takes a press.
//!
//! A pill with a press paints a `button`; a pill without one paints a `span`,
//! so a badge never joins the tab order.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint};
use crate::window::components::control::style::{ControlFace, control_style};

/// The pill's kind: its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PillKind {
    /// A pressable action pill.
    #[default]
    Action,
    /// A state badge with a leading dot.
    Badge,
    /// A bare word with no box.
    Label,
}

impl PillKind {
    /// The kind's `data-control-kind` name.
    fn name(self) -> &'static str {
        match self {
            Self::Action => "action",
            Self::Badge => "badge",
            Self::Label => "label",
        }
    }
}

/// The pill's tone: the fill, the border, and the ink it paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PillTone {
    /// The muted ink, and no fill of its own.
    #[default]
    Neutral,
    /// The accent fill, or the accent ink on the label kind.
    Accent,
    /// The raised fill and the control border.
    Raised,
    /// The destructive outline and ink.
    Destructive,
}

impl PillTone {
    /// The tone's `data-control-tone` name.
    fn name(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Accent => "accent",
            Self::Raised => "raised",
            Self::Destructive => "destructive",
        }
    }
}

/// The action pill's glyph box and stroke.
const ACTION_GLYPH: GlyphPaint = GlyphPaint {
    size: 14,
    stroke: 2.0,
};

/// The props of the pill.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct PillProps {
    /// The pill's visible label.
    pub label: String,
    /// The pill's kind; the action kind is the default.
    #[props(default)]
    pub kind: PillKind,
    /// The pill's tone; the neutral tone is the default.
    #[props(default)]
    pub tone: PillTone,
    /// The pill's leading glyph, which only the action kind paints.
    #[props(default)]
    pub glyph: Option<ControlGlyph>,
    /// Whether the badge kind paints its leading dot.
    #[props(default)]
    pub dot: bool,
    /// A press on the pill; `None` paints the pill as decoration.
    #[props(default)]
    pub press: Option<Callback<()>>,
    /// The consumer's own attributes: its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The pill.
#[component]
pub fn Pill(props: PillProps) -> Element {
    let face = ControlFace {
        variant: "pill",
        kind: Some(props.kind.name()),
        tone: Some(props.tone.name()),
        current: false,
        cursor: false,
    };
    let attrs = face.attrs(props.attrs);
    let glyph = props.glyph.map(|glyph| glyph.paint(ACTION_GLYPH, ""));
    let dot = props.dot;
    let onpress = props.press;
    let label = props.label;
    match onpress {
        Some(onpress) => rsx! {
            button {
                "type": "button",
                style: control_style(),
                onclick: move |_| onpress.call(()),
                ..attrs,
                {glyph}
                "{label}"
            }
        },
        None => rsx! {
            span {
                style: control_style(),
                ..attrs,
                if dot {
                    span { "aria-hidden": "true", "data-control-dot": "" }
                }
                {glyph}
                "{label}"
            }
        },
    }
}
