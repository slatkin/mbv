//! The control level's icon button (`gui-component-architecture` design D1,
//! D10): a glyph alone in a box, in the looks the window paints. The header
//! look is the list headers' 28 px bordered control; the field look is the
//! small clear control a text field carries while it holds text; the player's
//! looks are the transport row's 30 px squares, the play circle, the collapsed
//! rail's controls, and the fold controls' chevrons.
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
//!
//! Every icon button names its tooltip: the required `tooltip` is the short
//! action label the window's hover tooltip paints (design D1 of
//! `gui-tooltips`), so a call site cannot leave the field out. The compiler
//! cannot tell a label from an empty string, which the tooltip reads as an
//! opt-out, so passing real words is the call site's part.
//!
//! A control may also take a secondary (right-button) press of its own. That
//! press stops at the control whether the control is enabled or disabled, so the
//! surface behind it never resolves the same right-click as its own context
//! gesture. A disabled control keeps the stop and takes no press.

use dioxus_native::prelude::*;

use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::RegionTarget;
use crate::window::channel::CoreLink;
use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint, glyph_box};
use crate::window::components::control::style::{ControlFace, control_style, press_now};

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
    /// A pinned rail quick toggle: the glyph alone in a small square.
    RailToggle,
    /// A fold control: the chevron in a small square.
    Chevron,
    /// The Queue footer's 28 px fold control.
    Collapse,
    /// A Library top bar icon: the 44 px wide route the global header leads
    /// with, in the bar's one 34 px hover box height.
    TopBar,
    /// The Library top bar's Home icon, whose glyph paints its own stroke.
    TopBarHome,
    /// The Library top bar's trailing icon: one icon box wide, 28 px tall.
    TopBarTrail,
    /// A Queue header icon: the 32 px control beside the switcher.
    QueueHeader,
    /// The summary carousel's edge chevron: the glyph alone in a 24 × 44 px box.
    CarouselChevron,
    /// A navigation rail section: the glyph alone in one of the rail's slots,
    /// which share its height (change `add-miniview-navigation-rail` design D3).
    NavigationRail,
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
            Self::RailToggle => "rail-toggle",
            Self::Chevron => "chevron",
            Self::Collapse => "collapse",
            Self::TopBar => "top-bar",
            Self::TopBarHome => "top-bar-home",
            Self::TopBarTrail => "top-bar-trail",
            Self::QueueHeader => "queue-header",
            Self::CarouselChevron => "carousel-chevron",
            Self::NavigationRail => "navigation-rail",
        }
    }

    /// The look's glyph box and stroke.
    fn glyph(self) -> GlyphPaint {
        match self {
            Self::Header | Self::QueueHeader => GlyphPaint {
                size: 14,
                stroke: 1.6,
            },
            Self::Field => GlyphPaint {
                size: 12,
                stroke: 2.0,
            },
            Self::Toolbar | Self::NavigationRail => GlyphPaint {
                size: 20,
                stroke: 2.0,
            },
            Self::Play => GlyphPaint {
                size: 22,
                stroke: 2.0,
            },
            Self::Rail | Self::Chevron | Self::CarouselChevron => GlyphPaint {
                size: 16,
                stroke: 2.0,
            },
            Self::RailNext | Self::RailToggle | Self::TopBar | Self::TopBarTrail => GlyphPaint {
                size: 18,
                stroke: 2.0,
            },
            // The canvas paints the Home glyph's stroke 0.2 lighter than the
            // marks beside it, as the Queue footer's fold control carries it.
            Self::Collapse | Self::TopBarHome => GlyphPaint {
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
    /// The red role: the player's Stop control.
    Danger,
    /// The accent role: the play circle while the transport is paused.
    Accent,
    /// The focus accent: the play circle while the transport plays.
    Focus,
    /// The ink on an accent fill: the play circle's glyph.
    OnAccent,
    /// The current destination: the top bar's Home and Playlists marks.
    Selected,
}

impl IconButtonTone {
    /// The tone's `data-control-tone` name, `None` for the look's own ink.
    fn name(self) -> Option<&'static str> {
        match self {
            Self::Look => None,
            Self::Primary => Some("primary"),
            Self::Strong => Some("strong"),
            Self::Muted => Some("muted"),
            Self::Danger => Some("danger"),
            Self::Accent => Some("accent"),
            Self::Focus => Some("focus"),
            Self::OnAccent => Some("on-accent"),
            Self::Selected => Some("selected"),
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
    /// The control's tooltip: the short action label the pointer's hover paints
    /// (design D1 of `gui-tooltips`). Never a keybind hint.
    pub tooltip: String,
    /// The control's look; the header look is the default.
    #[props(default)]
    pub look: IconButtonLook,
    /// The control's glyph ink; the look's own is the default.
    #[props(default)]
    pub tone: IconButtonTone,
    /// Whether the glyph spins: a refresh in flight.
    #[props(default)]
    pub spin: bool,
    /// Whether the control is disabled: it paints the `disabled` attribute and
    /// takes no press.
    #[props(default)]
    pub disabled: bool,
    /// Whether a press must leave the DOM focus where it is, and the control
    /// out of the tab order: a field's clear control.
    #[props(default)]
    pub keeps_focus: bool,
    /// The target the control's press sends as a pointer act (design D8, task
    /// 10.4): the control names what it painted and the core runs the
    /// per-target handling, so it reports no region and no point is resolved.
    #[props(default)]
    pub target: Option<RegionTarget>,
    /// A press on the control.
    #[props(default)]
    pub onpress: Option<Callback<()>>,
    /// A secondary (right-button) press on the control: the press stops at the
    /// control, so the surface behind it resolves no context gesture of its own
    /// (design D1 of `gui-tooltips`). A disabled control stops the press too,
    /// and runs no callback.
    #[props(default)]
    pub onsecondary: Option<Callback<()>>,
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
    let target = props.target;
    // The press a control with a target sends (design D8): the act naming what
    // it painted. A tree with no link — a headless test paints none — sends
    // nothing. The act fires on the press itself and stops at the control, so
    // the window's root press forward never reads the same press as an outside
    // press on an overlay the control opens or sits in. Only a primary press
    // acts: a secondary press sends no act, and stops here only when the
    // control has a secondary press of its own, so the surface behind a control
    // without one resolves its context gesture.
    let act = target.zip(try_consume_context::<CoreLink>());
    let keeps_focus = props.keeps_focus;
    let disabled = props.disabled;
    let onsecondary = props.onsecondary;
    let glyph_class = if props.spin { "animate-spin" } else { "" };
    let glyph = glyph_box(props.glyph.paint(props.look.glyph(), glyph_class));
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            "aria-label": "{props.label}",
            "data-tooltip": "{props.tooltip}",
            disabled: disabled,
            "aria-disabled": disabled.then_some("true"),
            tabindex: keeps_focus.then_some(-1),
            onpointerdown: move |event: PointerEvent| {
                // The control's own secondary press (design D1 of
                // `gui-tooltips`): it stops here, so the surface behind the
                // control resolves no context gesture of its own.
                if matches!(
                    event.data.trigger_button(),
                    Some(dioxus_html::input_data::MouseButton::Secondary)
                ) {
                    secondary_press(&event, onsecondary, disabled);
                    return;
                }
                if disabled {
                    return;
                }
                if !matches!(
                    event.data.trigger_button(),
                    Some(dioxus_html::input_data::MouseButton::Primary)
                ) {
                    return;
                }
                if let Some((target, link)) = &act {
                    event.stop_propagation();
                    link.pointer_act(GuiPointerAct {
                        target: target.clone(),
                        gesture: GuiPointerGesture::Press,
                    });
                }
            },
            onclick: move |event: MouseEvent| {
                if keeps_focus {
                    event.prevent_default();
                }
                if disabled {
                    return;
                }
                press_now(onpress);
            },
            ..attrs,
            {glyph}
        }
    }
}

/// The control's own secondary (right-button) press (design D1 of
/// `gui-tooltips`): the press stops at the control, so the surface behind it
/// resolves no context gesture of its own, and an enabled control runs the press
/// it was given. A disabled control stops the press too — the surface behind it
/// must not take a press the control swallowed — and runs nothing.
fn secondary_press(event: &PointerEvent, onsecondary: Option<Callback<()>>, disabled: bool) {
    if let Some(press) = onsecondary {
        event.stop_propagation();
        if !disabled {
            press.call(());
        }
    }
}

#[cfg(test)]
mod tests;
