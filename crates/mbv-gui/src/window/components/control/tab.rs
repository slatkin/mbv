//! The control level's tab (`gui-component-architecture` design D1, D10): the
//! control that picks one of a set. Its one kind is the segment of a segmented
//! control: the current segment takes the selected fill and the heading tone,
//! and every segment after the first draws the divider its neighbour needs. The
//! top bar's destination tab is retired (design D5 of
//! `gui-library-navigation-sidebar`), so the tab paints no pill and no bar-tab
//! page semantics.
//!
//! The kind carries the semantics: a segment is one `radio` of its group. A
//! consumer composes the segments' group — the segmented control's box — and
//! passes each tab's own hooks as attributes.
//!
//! A tab that carries a glyph paints the glyph in place of its visible label,
//! and its label stays its accessible name (`gui-library-first-layout` design
//! D7's List layout switch): the mark is data the control paints, so the
//! consumer hands no markup in. Such a tab is an icon-only control, so the
//! same label is its tooltip (design D1 of `gui-tooltips`).

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint, glyph_box};
use crate::window::components::control::style::{ControlFace, control_style};

/// The props of the tab.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct TabProps {
    /// The tab's visible label, or the accessible name of a tab that paints a
    /// glyph instead.
    pub label: String,
    /// Whether this tab is the picked one.
    pub current: bool,
    /// The glyph the tab paints in place of its visible label, which stays its
    /// accessible name; the label paints when this is `None`.
    #[props(default)]
    pub glyph: Option<ControlGlyph>,
    /// A press on the tab: the consumer picks it.
    pub onpress: Callback<()>,
    /// The consumer's own attributes: its hooks and its position.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The tab: one segment of a segmented control.
#[component]
pub fn Tab(props: TabProps) -> Element {
    let face = ControlFace {
        variant: "tab",
        kind: Some("segment"),
        tone: None,
        current: props.current,
        cursor: false,
    };
    let attrs = face.attrs(props.attrs);
    let onpress = props.onpress;
    // The segment's glyph sits in the header control's 14 px box beside it.
    let glyph = props.glyph.map(|glyph| {
        glyph.paint(
            GlyphPaint {
                size: 14,
                stroke: 1.6,
            },
            "",
        )
    });
    let named = glyph.is_some();
    // A tab that paints a glyph in place of its label is an icon-only control,
    // so its label is also its tooltip (design D1 of `gui-tooltips`). A tab
    // that paints its label needs none.
    let tooltip = named.then(|| props.label.clone());
    let checked = props.current.to_string();
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            "aria-checked": checked,
            "aria-label": named.then(|| props.label.clone()),
            "data-tooltip": tooltip,
            role: "radio",
            onclick: move |_| onpress.call(()),
            ..attrs,
            if let Some(glyph) = glyph {
                {glyph_box(glyph)}
            } else {
                span { "data-control-run": "", "{props.label}" }
            }
        }
    }
}
