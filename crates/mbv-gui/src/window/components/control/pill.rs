//! The control level's pill (`gui-component-architecture` design D1, D10): a
//! compact rounded label, in the kinds the window paints. The action kind is a
//! pressable pill — the Hero's Play, Shuffle, and Enqueue, and the player
//! panel's chips — with an optional glyph. The chip kind is the player panel's
//! stream chip, whose glyph paints in its own role hue. The nav kind is the
//! Queue header's playback-target control: a bordered dropdown trigger with a
//! leading mark and a trailing chevron. The badge kind is a state badge with a
//! leading dot, and the label kind is the bare word the status bars paint: both
//! are decoration, and neither takes a press.
//!
//! A pill with a press paints a `button`; a pill without one paints a `span`,
//! so a badge never joins the tab order.

use dioxus_native::prelude::*;

use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::RegionTarget;
use crate::window::channel::CoreLink;
use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint, glyph_box};
use crate::window::components::control::style::{ControlFace, control_style};
use crate::window::layout::region_set::MarkHandler;

/// The pill's kind: its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PillKind {
    /// A pressable action pill.
    #[default]
    Action,
    /// A player-panel stream chip.
    Chip,
    /// A dropdown trigger: a leading mark, a label, and a trailing chevron.
    Nav,
    /// The Queue header's switcher: a leading list mark, the shown queue's name,
    /// its slot count, and a trailing chevron.
    Switcher,
    /// The Library list header's dropdown trigger: the accent outline around the
    /// active choice's label and a trailing chevron.
    Trigger,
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
            Self::Chip => "chip",
            Self::Nav => "nav",
            Self::Switcher => "switcher",
            Self::Trigger => "trigger",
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
    /// The Settings screen's Ready state: the success fill, in the accent.
    Success,
    /// The source hue: a connecting Service.
    Source,
    /// The partial hue: a Service that needs authentication.
    Partial,
    /// The local playback target's hue.
    Local,
    /// A remote playback target's hue.
    Remote,
    /// A stream chip's resolution mark.
    Resolution,
    /// A stream chip's audio mark.
    Audio,
    /// A stream chip's subtitle mark.
    Subtitles,
}

impl PillTone {
    /// The tone's `data-control-tone` name.
    fn name(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Accent => "accent",
            Self::Raised => "raised",
            Self::Destructive => "destructive",
            Self::Success => "success",
            Self::Source => "source",
            Self::Partial => "partial",
            Self::Local => "local",
            Self::Remote => "remote",
            Self::Resolution => "resolution",
            Self::Audio => "audio",
            Self::Subtitles => "subtitles",
        }
    }
}

/// The action pill's glyph box and stroke.
const ACTION_GLYPH: GlyphPaint = GlyphPaint {
    size: 14,
    stroke: 2.0,
};

/// The chip's glyph box and stroke.
const CHIP_GLYPH: GlyphPaint = GlyphPaint {
    size: 12,
    stroke: 2.0,
};

/// The nav pill's leading mark.
const NAV_GLYPH: GlyphPaint = GlyphPaint {
    size: 16,
    stroke: 2.0,
};

/// The nav pill's trailing chevron.
const CHEVRON_GLYPH: GlyphPaint = GlyphPaint {
    size: 12,
    stroke: 2.0,
};

/// The Library trigger's trailing chevron: the box its button painted before
/// the pill owned it.
const TRIGGER_CHEVRON_GLYPH: GlyphPaint = GlyphPaint {
    size: 14,
    stroke: 2.0,
};

/// The switcher's leading mark and its trailing chevron: the box the Queue
/// header's own button gave them.
const SWITCHER_GLYPH: GlyphPaint = GlyphPaint {
    size: 14,
    stroke: 1.6,
};
const SWITCHER_CHEVRON_GLYPH: GlyphPaint = GlyphPaint {
    size: 12,
    stroke: 1.6,
};

/// The paint a kind gives its leading glyph.
fn glyph_paint(kind: PillKind, glyph: ControlGlyph) -> GlyphPaint {
    match kind {
        // The nav pill's mark leads the Queue header's trigger in the box the
        // control carried before the pill painted it, and the Library trigger's
        // chevron paints at the same size.
        PillKind::Nav | PillKind::Trigger => NAV_GLYPH,
        // The switcher's list mark keeps the smaller box the header's own button
        // gave it.
        PillKind::Switcher => SWITCHER_GLYPH,
        // The Play triangle is its fill alone: the Hero's Play has never
        // carried a stroke.
        PillKind::Action => match glyph {
            ControlGlyph::Play => GlyphPaint {
                size: 14,
                stroke: 0.0,
            },
            _ => ACTION_GLYPH,
        },
        _ => CHIP_GLYPH,
    }
}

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
    /// The pill's leading glyph, which the badge and label kinds do not paint.
    #[props(default)]
    pub glyph: Option<ControlGlyph>,
    /// The pill's trailing glyph: the nav kind's chevron.
    #[props(default)]
    pub trail: Option<ControlGlyph>,
    /// A count chip after the label: the switcher kind's slot count.
    #[props(default)]
    pub count: Option<String>,
    /// Whether the badge kind paints its leading dot.
    #[props(default)]
    pub dot: bool,
    /// The control's mounted hook: the region a surface reports for it. A pill
    /// that names a target attaches none.
    #[props(default)]
    pub onmount: Option<MarkHandler>,
    /// Whether the pill acts without a Rust press handler: a popup trigger the
    /// core resolves from the pointer path.
    #[props(default)]
    pub acts: bool,
    /// The target the pill's press sends as a pointer act (design D8, task
    /// 10.4): the pill names what it painted and the core runs the per-target
    /// handling, so it reports no region and no point is resolved for it.
    #[props(default)]
    pub target: Option<RegionTarget>,
    /// A press on the pill; `None` paints the pill as decoration unless it
    /// acts.
    #[props(default)]
    pub press: Option<Callback<()>>,
    /// The consumer's own attributes: its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The pill.
#[component]
pub fn Pill(props: PillProps) -> Element {
    let kind = props.kind;
    let face = ControlFace {
        variant: "pill",
        kind: Some(kind.name()),
        tone: Some(props.tone.name()),
        current: false,
        cursor: false,
    };
    let attrs = face.attrs(props.attrs);
    let glyph = props
        .glyph
        .map(|glyph| glyph_box(glyph.paint(glyph_paint(kind, glyph), "")));
    let trail = props.trail.map(|trail| {
        let paint = match kind {
            PillKind::Trigger => TRIGGER_CHEVRON_GLYPH,
            PillKind::Switcher => SWITCHER_CHEVRON_GLYPH,
            _ => CHEVRON_GLYPH,
        };
        glyph_box(trail.paint(paint, ""))
    });
    let dot = props.dot;
    let label = props.label;
    // An absent label paints no box, so the pill's gap stays between the glyphs
    // it does paint.
    let label_box = (!label.is_empty()).then(|| {
        rsx! {
            span { "data-control-label": "", "{label}" }
        }
    });
    // A count chip follows the label: the Queue switcher's slot count.
    let count_box = props.count.map(|count| {
        rsx! {
            span { "data-control-count": "", "{count}" }
        }
    });
    let target = props.target;
    // A pill that names a target reports no region: the core's hit map would
    // dispatch the same press a second time, so the caller's mark is not
    // attached.
    let onmount = if target.is_some() {
        None
    } else {
        props.onmount
    };
    let mounted = move |event: Event<MountedData>| {
        if let Some(onmount) = onmount {
            onmount.call(event);
        }
    };
    // The press a pill with a target sends (design D8): the act naming what it
    // painted. A tree with no link — a headless test paints none — sends
    // nothing.
    let act = target.zip(try_consume_context::<CoreLink>());
    let onpress = props.press;
    // A pill that takes a press paints a button, and so do a trigger the core
    // resolves from the pointer path alone and a pill that sends its own act:
    // the three facts are the pill's one answer to "does this shape act".
    if props.acts || onpress.is_some() || target.is_some() {
        rsx! {
            button {
                "type": "button",
                style: control_style(),
                onmounted: mounted,
                // A pill that names a target sends its act on the press and
                // stops the press at the pill (design D8): the window's root
                // press forward would otherwise reach the core after the act
                // and, because the pill reports no region, read it as an
                // outside press on the overlay the pill owns or sits in.
                onpointerdown: move |event: PointerEvent| {
                    if let Some((target, link)) = &act {
                        event.stop_propagation();
                        link.pointer_act(GuiPointerAct {
                            target: *target,
                            gesture: GuiPointerGesture::Press,
                        });
                    }
                },
                onclick: move |_| {
                    if let Some(onpress) = onpress {
                        onpress.call(());
                    }
                },
                ..attrs,
                {glyph}
                {label_box}
                {count_box}
                {trail}
            }
        }
    } else {
        rsx! {
            span {
                style: control_style(),
                onmounted: mounted,
                ..attrs,
                if dot {
                    span { "aria-hidden": "true", "data-control-dot": "" }
                }
                {glyph}
                {label_box}
                {count_box}
                {trail}
            }
        }
    }
}
