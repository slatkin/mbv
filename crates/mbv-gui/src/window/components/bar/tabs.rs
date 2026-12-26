//! BAR BASE's segmented control (`gui-component-architecture` design D1, D10,
//! D12): one tab per choice, the picked one filled. It is the bar's one run of
//! tabs, because the Library top bar's destination strip is retired (design D5
//! of `gui-library-navigation-sidebar`): a Library list's layout switch and the
//! summary panel's tabs paint through this slot.
//!
//! The segments paint through CONTROL BASE's [`Tab`], whose one kind is the
//! segment: each choice is a radio of the control's group.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::tab::Tab;

/// One tab of a segmented control.
#[derive(Debug, Clone, PartialEq)]
pub struct BarTab {
    /// The tab's visible label, or the accessible name of a tab that paints a
    /// glyph instead.
    pub label: String,
    /// Whether this tab is the picked one.
    pub current: bool,
    /// The glyph the tab paints in place of its visible label, which stays its
    /// accessible name; the label paints when this is `None`.
    pub glyph: Option<ControlGlyph>,
    /// A press on the tab.
    pub onpress: Callback<()>,
    /// The tab's own attributes: its position marker and its accessible name.
    pub attrs: Vec<Attribute>,
}

/// A segmented control: one tab per choice, the picked one filled.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct BarSegmentProps {
    /// The segmented control's accessible name.
    pub label: String,
    /// The choices, in paint order.
    pub choices: Vec<BarTab>,
    /// The control's own attributes: its markers.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The segmented control.
#[component]
pub fn BarSegment(props: BarSegmentProps) -> Element {
    let mut attrs = vec![
        Attribute::new("data-control-group", "segmented", None, false),
        Attribute::new("role", "radiogroup", None, false),
    ];
    attrs.extend(props.attrs);
    let label = props.label;
    rsx! {
        div { "aria-label": "{label}", ..attrs,
            for choice in props.choices {
                {
                    let label = choice.label.clone();
                    let current = choice.current;
                    let glyph = choice.glyph;
                    let attrs = choice.attrs.clone();
                    let onpress = choice.onpress;
                    rsx! {
                        Tab { label, current, glyph, attrs, onpress }
                    }
                }
            }
        }
    }
}
