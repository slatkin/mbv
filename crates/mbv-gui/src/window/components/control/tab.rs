//! The control level's tab (`gui-component-architecture` design D1, D10): the
//! control that picks one of a set, in the two kinds the window paints. The
//! bar kind is a destination tab: the mono uppercase label on the top bar,
//! with the current tab's two underline strokes around it. The segment kind is
//! a segment of a segmented control: the current segment takes the selected
//! fill and the heading tone, and every segment after the first draws the
//! divider its neighbour needs.
//!
//! The kind carries the semantics: a bar tab marks itself `aria-current`, and
//! a segment is one `radio` of its group. A consumer composes the tabs' group
//! — the tab strip, or the segmented control's box — and passes each tab's own
//! hooks as attributes.

use dioxus_native::prelude::*;

use crate::window::components::control::style::{ControlFace, control_style};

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
}

/// The props of the tab.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct TabProps {
    /// The tab's visible label.
    pub label: String,
    /// Whether this tab is the picked one.
    pub current: bool,
    /// The tab's kind; the bar kind is the default.
    #[props(default)]
    pub kind: TabKind,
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
    rsx! {
        button {
            "type": "button",
            style: control_style(),
            "aria-current": (page && current).then_some("page"),
            "aria-checked": (kind == TabKind::Segment).then(|| current.to_string()),
            role: (kind == TabKind::Segment).then_some("radio"),
            onclick: move |_| onpress.call(()),
            ..attrs,
            span { "data-control-run": "", "{props.label}" }
        }
    }
}
