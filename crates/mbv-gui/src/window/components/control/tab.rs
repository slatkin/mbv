//! The control level's tab (`gui-component-architecture` design D1, D10): the
//! control that picks one of a set, in the two kinds the window paints. The
//! bar kind is a destination tab: its Service mark, its label, and the current
//! tab's two pixel accent underline (design D7 of `gui-ui-refresh`). The
//! segment kind is a segment of a segmented control: the current segment takes
//! the selected fill and the heading tone, and every segment after the first
//! draws the divider its neighbour needs.
//!
//! The kind carries the semantics: a bar tab marks itself `aria-current`, and
//! a segment is one `radio` of its group. A consumer composes the tabs' group
//! — the tab strip, or the segmented control's box — and passes each tab's own
//! hooks as attributes.
//!
//! A tab that carries a glyph paints the glyph in place of its visible label,
//! and its label stays its accessible name (`gui-library-first-layout` design
//! D7's List layout switch): the mark is data the control paints, so the
//! consumer hands no markup in. Such a tab is an icon-only control, so the
//! same label is its tooltip (design D1 of `gui-tooltips`).

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint, glyph_box};
use crate::window::components::control::style::{ControlFace, control_style};
use crate::window::service_mark::{AccentMark, MarkInk, ServiceMarkIcon};

/// The box a tab's Service mark paints in, in CSS pixels (design D4 of
/// `gui-ui-refresh`).
const MARK_SIZE: u16 = 16;

/// The tab's kind: its look and its role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TabKind {
    /// A destination tab on the top bar.
    #[default]
    Bar,
    /// A segment of a segmented control.
    Segment,
}

impl TabKind {
    /// The kind's `data-control-kind` name.
    fn name(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Segment => "segment",
        }
    }

    /// The kind's glyph box and stroke: a segment's glyph sits in the header
    /// control's 14 px box beside it, and a bar tab's in the top bar's 18 px
    /// one.
    fn glyph(self) -> GlyphPaint {
        match self {
            Self::Bar => GlyphPaint {
                size: 18,
                stroke: 2.0,
            },
            Self::Segment => GlyphPaint {
                size: 14,
                stroke: 1.6,
            },
        }
    }
}

/// The props of the tab.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct TabProps {
    /// The tab's visible label, or the accessible name of a tab that paints a
    /// glyph instead.
    pub label: String,
    /// Whether this tab is the picked one.
    pub current: bool,
    /// The tab's kind; the bar kind is the default.
    #[props(default)]
    pub kind: TabKind,
    /// The glyph the tab paints in place of its visible label, which stays its
    /// accessible name; the label paints when this is `None`.
    #[props(default)]
    pub glyph: Option<ControlGlyph>,
    /// The Service mark the tab paints before its label, in its own accent
    /// (design D4 of `gui-ui-refresh`): the top bar's destination tabs paint
    /// one, and a segmented control's tabs paint none.
    #[props(default)]
    pub mark: Option<AccentMark>,
    /// A press on the tab: the consumer picks it.
    pub onpress: Callback<()>,
    /// The consumer's own attributes: its hooks and its position.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The tab.
#[component]
pub fn Tab(props: TabProps) -> Element {
    let kind = props.kind;
    let current = props.current;
    let face = ControlFace {
        variant: "tab",
        kind: Some(kind.name()),
        tone: None,
        current,
        cursor: false,
    };
    let attrs = face.attrs(props.attrs);
    let onpress = props.onpress;
    let page = kind == TabKind::Bar;
    let mark = props.mark;
    // The tab writes its own accent, so its mark and its underline read the one
    // `--library-accent` property the parts name.
    let style = mark.map_or_else(
        || control_style().to_owned(),
        |mark| format!("{}{}", control_style(), mark.accent_style()),
    );
    let glyph = props.glyph.map(|glyph| glyph.paint(kind.glyph(), ""));
    let named = glyph.is_some();
    // A tab that paints a glyph in place of its label is an icon-only control,
    // so its label is also its tooltip (design D1 of `gui-tooltips`). A tab
    // that paints its label needs none.
    let tooltip = named.then(|| props.label.clone());
    rsx! {
        button {
            "type": "button",
            style: style,
            "aria-current": (page && current).then_some("page"),
            "aria-checked": (kind == TabKind::Segment).then(|| current.to_string()),
            "aria-label": named.then(|| props.label.clone()),
            "data-tooltip": tooltip,
            role: (kind == TabKind::Segment).then_some("radio"),
            onclick: move |_| onpress.call(()),
            ..attrs,
            if let Some(mark) = mark {
                span { "data-control-mark": "",
                    ServiceMarkIcon { mark: mark.mark, size: MARK_SIZE, ink: MarkInk::Accent }
                }
            }
            if let Some(glyph) = glyph {
                {glyph_box(glyph)}
            } else {
                span { "data-control-run": "", "{props.label}" }
            }
            if page && current {
                span { "data-control-underline": "", }
            }
        }
    }
}
