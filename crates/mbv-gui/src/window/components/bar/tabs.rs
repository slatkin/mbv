//! BAR BASE's tab strips (`gui-component-architecture` design D1, D10, D12):
//! the top bar's destination tabs with their overflow window, and a segmented
//! control's tabs.
//!
//! The strip holds one run of whole tabs. A tab that does not fit is not painted;
//! a chevron at the strip's edge steps the first painted tab by one, as the TUI's
//! tab bar scrolls its anchor (`mbv-render`'s `visible_tab_range`). The widths are
//! text measures plus each tab's lead glyph, so the math is pure and needs no
//! layout pass. The strip's own measured width and its first painted tab are
//! presentation state of this slot, so the bar that mounts it holds neither.
//!
//! The tabs paint through CONTROL BASE's [`Tab`]: the bar kind is the destination
//! tab, and the segment kind is one radio of a segmented control.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook};
use crate::window::components::control::tab::{Tab, TabKind};
use crate::window::layout::width_resize;
use crate::window::truncate::{TextStyle, text_width};

/// The width a chevron button takes in the strip, in CSS pixels.
pub const CHEVRON_WIDTH: f32 = 24.0;

/// The tab's horizontal padding (both sides) and the strip's gap between two
/// tabs' pills, in CSS pixels: the values `assets/app.css` sets on the tab and
/// on `[data-bar-tabs]`.
const TAB_CHROME: f32 = 10.0 * 2.0 + 6.0;

/// The width a lead glyph adds to a tab, in CSS pixels (design D2 of
/// `add-miniview-navigation-rail`): its 16 px box and the 8 px the tab's
/// content gap puts before the label.
const TAB_LEAD_WIDTH: f32 = 24.0;

/// The run of tabs the strip paints and the chevrons it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabWindow {
    /// The first painted tab's index.
    pub start: usize,
    /// One past the last painted tab's index.
    pub end: usize,
    /// Whether tabs before `start` are hidden, so the left chevron paints.
    pub left: bool,
    /// Whether tabs from `end` on are hidden, so the right chevron paints.
    pub right: bool,
}

/// One tab of a strip.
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
    /// The glyph the tab paints before its visible label, in the tab's ink; the
    /// tab's measure counts it, and a tab without one paints its label alone.
    pub lead: Option<ControlGlyph>,
    /// A press on the tab.
    pub onpress: Callback<()>,
    /// The tab's own attributes: its position marker and its accessible name.
    pub attrs: Vec<Attribute>,
}

/// The top bar's destination tab strip.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct BarTabsProps {
    /// The tabs, in the frame's catalog order.
    pub tabs: Vec<BarTab>,
    /// The strip's own attributes: its markers.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The painted width of one tab: the mono face at the bar's one tab size,
/// uppercased as the strip paints it. Every tab measures the same way, so a
/// change of the current tab never moves the window.
fn tab_width(tab: &BarTab) -> f32 {
    let style = TextStyle::sans(14.0, 400.0).tracking(0.14);
    let lead = if tab.lead.is_some() {
        TAB_LEAD_WIDTH
    } else {
        0.0
    };
    text_width(&tab.label.to_uppercase(), &style) + TAB_CHROME + lead
}

/// The widths of `tabs`, in order.
fn tab_widths(tabs: &[BarTab]) -> Vec<f32> {
    tabs.iter().map(tab_width).collect()
}

/// The tabs that fit `avail` CSS pixels from `start`. A width of zero or less
/// is a strip the layout has not measured yet: every tab paints and the strip
/// clips. At least one tab always paints.
fn tab_window(widths: &[f32], start: usize, avail: f32) -> TabWindow {
    let count = widths.len();
    if avail <= 0.0 {
        return TabWindow {
            start: 0,
            end: count,
            left: false,
            right: false,
        };
    }
    let start = start.min(count.saturating_sub(1));
    let left = start > 0;
    let fit = |room: f32| {
        let mut used = 0.0;
        let mut end = start;
        while end < count && (end == start || used + widths[end] <= room) {
            used += widths[end];
            end += 1;
        }
        end
    };
    let room = avail - if left { CHEVRON_WIDTH } else { 0.0 };
    let mut end = fit(room);
    let right = end < count;
    if right {
        end = fit(room - CHEVRON_WIDTH);
    }
    TabWindow {
        start,
        end,
        left,
        right,
    }
}

/// The first painted tab that keeps tab `current` painted: `start` itself when
/// the window from it already holds `current`.
fn start_showing(widths: &[f32], current: usize, start: usize, avail: f32) -> usize {
    let mut start = start.min(current);
    while tab_window(widths, start, avail).end <= current && start < current {
        start += 1;
    }
    start
}

/// The top bar's tab strip: the tabs that fit, with a chevron at each edge that
/// hides some.
#[component]
pub fn BarTabs(props: BarTabsProps) -> Element {
    let strip_width = use_signal(|| 0.0_f32);
    let strip_resize = width_resize(strip_width);
    let mut first_tab = use_signal(|| 0_usize);
    // A new current tab, a new tab list, or a new strip width scrolls the
    // current tab into view. The held first tab reads through `peek`, so a
    // chevron press is never undone by this effect.
    use_effect(use_reactive((&props.tabs,), move |(tabs,)| {
        let width = strip_width.cloned();
        let Some(current) = tabs.iter().position(|tab| tab.current) else {
            return;
        };
        let start = start_showing(&tab_widths(&tabs), current, *first_tab.peek(), width);
        if start != *first_tab.peek() && width > 0.0 {
            first_tab.set(start);
        }
    }));
    let widths = tab_widths(&props.tabs);
    let window = tab_window(&widths, first_tab.cloned(), strip_width.cloned());
    let tabs = props.tabs;
    let mut attrs = vec![Attribute::new("data-bar-tabs", "", None, false)];
    attrs.extend(props.attrs);
    rsx! {
        div {
            class: "flex items-center",
            onresize: strip_resize,
            ..attrs,
            if window.left {
                IconButton {
                    glyph: ControlGlyph::ChevronStepLeft,
                    label: "Previous tabs".to_owned(),
                    tooltip: "Previous tabs".to_owned(),
                    look: IconButtonLook::TabsChevron,
                    attrs: vec![Attribute::new("data-library-tabs-left", "", None, false)],
                    onpress: Some(Callback::new(move |()| {
                        first_tab.set(window.start.saturating_sub(1));
                    })),
                }
            }
            for tab in tabs[window.start..window.end].iter() {
                {
                    let current = tab.current;
                    let label = tab.label.clone();
                    let glyph = tab.glyph;
                    let lead = tab.lead;
                    let attrs = tab.attrs.clone();
                    let onpress = tab.onpress;
                    rsx! {
                        Tab {
                            label,
                            current,
                            kind: TabKind::Bar,
                            glyph,
                            lead,
                            attrs,
                            onpress,
                        }
                    }
                }
            }
            if window.right {
                IconButton {
                    glyph: ControlGlyph::ChevronStepRight,
                    label: "Next tabs".to_owned(),
                    tooltip: "Next tabs".to_owned(),
                    look: IconButtonLook::TabsChevron,
                    attrs: vec![Attribute::new("data-library-tabs-right", "", None, false)],
                    onpress: Some(Callback::new(move |()| {
                        first_tab.set(window.start + 1);
                    })),
                }
            }
        }
    }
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
                        Tab {
                            label,
                            current,
                            kind: TabKind::Segment,
                            glyph,
                            lead: None,
                            attrs,
                            onpress,
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
