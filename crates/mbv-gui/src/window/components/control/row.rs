//! The control level's row button (`gui-component-architecture` design D1, D10):
//! the full-width pressable row the Settings screen paints — the sidebar's Back
//! control and its section rows, an activatable entry row, and a checkbox
//! grid's choice box. One mechanic serves them all: an optional leading mark, a
//! label that truncates where the row fills its host, an optional trailing
//! value, the row's own fill and ink, and the keyboard cursor's reveal.
//!
//! The row's look names its height, padding, gap, corner, fill, border, ink,
//! type, and lead ink through the control tokens (design D10), so no look names
//! a colour, size, or radius. The look's own facts — a section row's picked
//! fill, a choice box's checked fill, an entry row's cursor fill — are state
//! values of those same tokens. The leading mark paints through
//! [`RowLead`]: a leaf glyph, an entry row's check mark, or the checkbox grid's
//! box. The state is data (`current`, `cursor`, `disabled`): the row holds no
//! signal of its own.
//!
//! A row that paints the Settings cursor reveals itself through
//! [`cursor_reveal`], the port of the screen's `scrollIntoView` effect.

use dioxus_native::prelude::*;

use crate::window::components::control::checkbox::{Checkbox, CheckboxLook};
use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint, glyph_box};
use crate::window::components::control::style::{ControlFace, control_style, press};
use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::truncate::{TextStyle, Truncate};

/// The entry row's mark box and stroke, and the leading glyph's.
const ENTRY_GLYPH: GlyphPaint = GlyphPaint {
    size: 14,
    stroke: 2.0,
};

/// A sidebar row's leading glyph box and stroke.
const NAV_GLYPH: GlyphPaint = GlyphPaint {
    size: 16,
    stroke: 2.0,
};

/// The row's look: its shape and the state values it paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowLook {
    /// A bare-word row: the Settings sidebar's Back control.
    #[default]
    Word,
    /// A sidebar section row: a leading icon, the section's name, and the open
    /// section's fill.
    Nav,
    /// An activatable entry row: a choice mark or a leading glyph, the label,
    /// and an optional trailing value.
    Entry,
    /// A checkbox grid's choice box: the box, the label, and the checked fill.
    Choice,
}

impl RowLook {
    /// The look's `data-control-kind` name.
    fn name(self) -> &'static str {
        match self {
            Self::Word => "word",
            Self::Nav => "nav",
            Self::Entry => "entry",
            Self::Choice => "choice",
        }
    }

    /// The label's measure style, `None` for a look that paints its label
    /// untruncated.
    fn text(self) -> Option<TextStyle> {
        match self {
            Self::Entry => Some(TextStyle::sans(14.0, 400.0)),
            Self::Choice => Some(TextStyle::sans(13.0, 400.0)),
            Self::Word | Self::Nav => None,
        }
    }

    /// The leading glyph's box and stroke.
    fn glyph(self) -> GlyphPaint {
        match self {
            Self::Entry | Self::Choice => ENTRY_GLYPH,
            Self::Word | Self::Nav => NAV_GLYPH,
        }
    }
}

/// The row's leading mark, as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowLead {
    /// A leaf glyph: a sidebar section's icon or an entry row's control mark.
    Glyph {
        /// The glyph.
        glyph: ControlGlyph,
        /// Whether the glyph spins: a refresh in flight.
        spin: bool,
    },
    /// An entry row's choice mark: the check while the entry is marked.
    Mark {
        /// Whether the entry is marked.
        checked: bool,
    },
    /// A checkbox grid's box.
    Box {
        /// Whether the box is checked.
        checked: bool,
    },
}

/// The row's picked and cursor facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RowState {
    /// The row is the picked one of its set: an open section, a marked entry, or
    /// a checked box.
    pub current: bool,
    /// The keyboard cursor rests on the row.
    pub cursor: bool,
}

/// The props of the row button.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct RowProps {
    /// The row's visible label.
    pub label: String,
    /// The row's look; the bare-word look is the default.
    #[props(default)]
    pub look: RowLook,
    /// The row's leading mark, where it paints one.
    #[props(default)]
    pub lead: Option<RowLead>,
    /// The row's trailing value, where it paints one.
    #[props(default)]
    pub trailing: Option<String>,
    /// The row's picked and cursor facts.
    #[props(default)]
    pub state: RowState,
    /// Whether the row activates nothing.
    #[props(default)]
    pub disabled: bool,
    /// Whether the row indents under its group header.
    #[props(default)]
    pub indent: bool,
    /// A press on the row.
    #[props(default)]
    pub onpress: Option<Callback<()>>,
    /// The consumer's own attributes: its markers, its role, and its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The row button.
#[component]
pub fn Row(props: RowProps) -> Element {
    let look = props.look;
    let face = ControlFace {
        variant: "row",
        kind: Some(look.name()),
        tone: None,
        current: props.state.current,
        cursor: props.state.cursor,
    };
    let attrs = face.attrs(props.attrs);
    let disabled = props.disabled;
    let cursor = props.state.cursor;
    let onpress = props.onpress;
    let lead = props.lead.map(|lead| lead_box(look, lead));
    let label = props.label;
    let trailing = props.trailing;
    // The row that paints the cursor reveals itself, as every cursor row does.
    let mut reveal = cursor_reveal(cursor);
    let style = if props.indent {
        concat!(
            "width: var(--control-width); min-width: var(--control-min-width); ",
            "height: var(--control-height); padding: var(--control-padding); ",
            "padding-left: var(--control-indent); ",
            "gap: var(--control-gap); justify-content: var(--control-justify); ",
            "flex: var(--control-flex); background: var(--control-fill); ",
            "border: var(--control-border); border-radius: var(--control-radius); ",
            "color: var(--control-ink); font-family: var(--control-font-family); ",
            "font-size: var(--control-font-size); font-weight: var(--control-font-weight); ",
            "letter-spacing: var(--control-tracking); text-transform: var(--control-transform); ",
        )
    } else {
        control_style()
    };
    let label_box = match look.text() {
        Some(text) => rsx! {
            Truncate { text: label, class: "min-w-0 flex-1".to_owned(), style: text }
        },
        None => rsx! { "{label}" },
    };
    let trailing_box = trailing.map(|trailing| {
        rsx! {
            Truncate {
                text: trailing,
                class: "flex-none".to_owned(),
                style: TextStyle::sans(14.0, 400.0),
                css: "color: var(--control-detail-ink);".to_owned(),
            }
        }
    });
    rsx! {
        button {
            "type": "button",
            style: "{style}",
            disabled: props.disabled,
            onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
            onclick: move |_| press(disabled, onpress),
            ..attrs,
            {lead}
            {label_box}
            {trailing_box}
        }
    }
}

/// The row's leading mark, in the box its look gives it.
fn lead_box(look: RowLook, lead: RowLead) -> Element {
    match lead {
        RowLead::Glyph { glyph, spin } => {
            let class = if spin { "animate-spin" } else { "" };
            let glyph = glyph.paint(look.glyph(), class);
            rsx! {
                span {
                    "data-control-glyph": "",
                    "aria-hidden": "true",
                    {glyph}
                }
            }
        }
        RowLead::Mark { checked } => {
            let check = checked.then(|| glyph_box(ControlGlyph::Check.paint(ENTRY_GLYPH, "")));
            rsx! {
                span {
                    class: "flex flex-none items-center",
                    style: "width: var(--control-lead-width); color: var(--control-mark-ink);",
                    "aria-hidden": "true",
                    {check}
                }
            }
        }
        RowLead::Box { checked } => rsx! {
            Checkbox { checked, look: CheckboxLook::Grid, aria_hidden: true }
        },
    }
}
