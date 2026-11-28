//! The control level's icon button (`gui-component-architecture` design D1,
//! D10): a glyph alone in a box, in the looks the window paints. The header
//! look is the list headers' 28 px bordered control; the field look is the
//! small clear control a text field carries while it holds text; the player's
//! looks are the transport row's 30 px squares, the play circle, the collapsed
//! rail's two controls, and the fold controls' chevrons.
//!
//! The tone names the glyph's ink where the look takes it from the state rather
//! than from itself: the transport's glyphs paint strong while their control
//! acts and muted while it does not, and the play circle's glyph takes the
//! accent or the focus accent.
//!
//! A field's clear control must not take the keyboard from its field: Blitz
//! clears the DOM focus on a click that matches no text input, and a blurred
//! filter closes. Such a control leaves the tab order and stops the click's
//! default action, so the field keeps the caret it had.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint, glyph_box};
use crate::window::components::control::style::{ControlFace, control_style, press_now};
use crate::window::layout::region_set::MarkHandler;

/// The button's look: its box, its border, and its glyph's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconButtonLook {
    /// The list header's 28 px bordered control.
    #[default]
    Header,
    /// A text field's small clear control.
    Field,
    /// One of the transport row's 30 px squares.
    Toolbar,
    /// The play circle at the transport row's leading edge.
    Play,
    /// The collapsed rail's play circle, on the rail's raised fill.
    Rail,
    /// The collapsed rail's next control: the glyph alone, with no box.
    RailNext,
    /// A fold control: the chevron in a small square.
    Chevron,
    /// The Queue footer's 28 px fold control.
    Collapse,
}

impl IconButtonLook {
    /// The look's `data-control-kind` name.
    fn name(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::Field => "field",
            Self::Toolbar => "toolbar",
            Self::Play => "play",
            Self::Rail => "rail",
            Self::RailNext => "rail-next",
            Self::Chevron => "chevron",
            Self::Collapse => "collapse",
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
            Self::Toolbar => GlyphPaint {
                size: 20,
                stroke: 2.0,
            },
            Self::Play => GlyphPaint {
                size: 22,
                stroke: 2.0,
            },
            Self::Rail | Self::Chevron => GlyphPaint {
                size: 16,
                stroke: 2.0,
            },
            Self::RailNext => GlyphPaint {
                size: 18,
                stroke: 2.0,
            },
            Self::Collapse => GlyphPaint {
                size: 18,
                stroke: 1.8,
            },
        }
    }
}

/// The glyph's ink: the look's own, or the role that carries the control's
/// state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconButtonTone {
    /// The look's own ink.
    #[default]
    Look,
    /// The primary text role: the transport row's own glyphs.
    Primary,
    /// The strong text role: the collapsed rail's next control.
    Strong,
    /// The muted role: a transport control that does not act.
    Muted,
    /// The accent role: the play circle while the transport is paused.
    Accent,
    /// The focus accent: the play circle while the transport plays.
    Focus,
    /// The ink on an accent fill: the play circle's glyph.
    OnAccent,
}

impl IconButtonTone {
    /// The tone's `data-control-tone` name, `None` for the look's own ink.
    fn name(self) -> Option<&'static str> {
        match self {
            Self::Look => None,
            Self::Primary => Some("primary"),
            Self::Strong => Some("strong"),
            Self::Muted => Some("muted"),
            Self::Accent => Some("accent"),
            Self::Focus => Some("focus"),
            Self::OnAccent => Some("on-accent"),
        }
    }
}

/// The props of the icon button.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct IconButtonProps {
    /// The control's glyph.
    pub glyph: ControlGlyph,
    /// The control's accessible name.
    pub label: String,
    /// The control's tooltip, where the control paints one.
    #[props(default)]
    pub title: Option<String>,
    /// The control's look; the header look is the default.
    #[props(default)]
    pub look: IconButtonLook,
    /// The control's glyph ink; the look's own is the default.
    #[props(default)]
    pub tone: IconButtonTone,
    /// Whether the glyph spins: a refresh in flight.
    #[props(default)]
    pub spin: bool,
    /// Whether a press must leave the DOM focus where it is, and the control
    /// out of the tab order: a field's clear control.
    #[props(default)]
    pub keeps_focus: bool,
    /// The control's mounted hook: the region a surface reports for it.
    #[props(default)]
    pub onmount: Option<MarkHandler>,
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
        tone: props.tone.name(),
        current: false,
        cursor: false,
    };
    let attrs = face.attrs(props.attrs);
    let onpress = props.onpress;
    let onmount = props.onmount;
    let keeps_focus = props.keeps_focus;
    let glyph_class = if props.spin { "animate-spin" } else { "" };
    let glyph = glyph_box(props.glyph.paint(props.look.glyph(), glyph_class));
    let title = props.title.clone();
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            "aria-label": "{props.label}",
            title: title,
            tabindex: keeps_focus.then_some(-1),
            onmounted: move |event| {
                if let Some(onmount) = onmount {
                    onmount.call(event);
                }
            },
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
