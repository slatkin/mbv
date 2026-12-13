//! BAR BASE (`gui-component-architecture` design D1, D2, D10; invariant 38):
//! the window's one horizontal band. Every bar the window paints — the Library
//! top bar, a Library list's heading line, the Queue header, the Settings
//! screen's status line, and the Queue footer — paints through this level, so
//! one height, one padding, one fill, one rule, one type, and one group
//! arrangement serve them all.
//!
//! A bar takes its content as data: a leading slot list, an optional title slot,
//! and a trailing slot list (design D1). A slot is a [`BarSlot`] value — a text
//! run, an icon control, a pill, a hint, a Service mark, a tab strip, a
//! segmented control, a dropdown, the Queue's switcher, the Queue's filter, or
//! a nested group — and the base paints it through CONTROL BASE, POPUP BASE, and
//! the window's leaf parts. The bar takes no `Element`, no children, and no
//! closure that returns one (design D2), so no consumer hands its own band
//! markup to it.
//!
//! Two bar slots mount a whole control instead of painting data: the Library
//! top bar's Search control and the Queue header's playback-target control.
//! Each owns its own store reads, its own region set, and its own popover, so
//! its data is the control's own identity and nothing else ([`BarSlot::Search`],
//! [`BarSlot::PlaybackTarget`], [`BarSlot::Speaker`]). A slot may also carry
//! FIELD BASE's field as data ([`BarSlot::Field`]), so the Library list's `/`
//! filter rides its heading line without the band taking a consumer's markup.
//!
//! The look lives in `assets/app.css`, keyed by the `data-bar` attribute the
//! band paints with its look's name (design D10): each look sets only the bar
//! tokens' values at its own root, and the band's inline style names no colour,
//! size, or radius but reads those tokens through [`style`]. A slot paints its
//! own look through the control and popup tokens it reads, so a bar cannot
//! invent a second colour or a second control shape.
//!
//! The band's arrangement is the same at every look: the leading group, the
//! title, and the trailing group, with the trailing group pushed to the band's
//! far edge. A group with no slots paints no box at all: the band's flex gap
//! never spaces an absent group as a member. A look that needs a gap between two
//! runs of leading content sets it in its own tokens; a slot that paints a box
//! of several parts carries them as a [`BarGroup`].

use dioxus_native::prelude::*;

pub mod tabs;

mod field;
mod paint;
mod popup;
mod style;

#[cfg(test)]
mod tests;

pub use field::BarField;
pub use paint::{
    BarFilter, BarGap, BarGlyph, BarGroup, BarHint, BarIcon, BarInk, BarMark, BarPill, BarText,
    BarTipped,
};
pub use popup::{BarMenu, BarMenuKind, BarSwitcher};
pub use tabs::{BarSegmentProps, BarTab, BarTabsProps};

/// One bar's look: the band values the stylesheet sets at the bar's `data-bar`
/// root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarLook {
    /// The Library top bar: the global header above the panel row.
    #[default]
    TopBar,
    /// A Library list's heading line: the destination's mark or title and its
    /// trailing control group.
    ListHeader,
    /// The Queue header: the queue column's own 48 px bar.
    QueueHeader,
    /// The Settings screen's status line.
    SettingsStatus,
    /// The Queue footer: the queue column's floor.
    QueueFooter,
    /// The Hero footer (user request 2026-12-08): the Wide Hero pane's floor,
    /// the band that carries the pane's collapse control.
    HeroFooter,
}

impl BarLook {
    /// The look's `data-bar` value.
    const fn name(self) -> &'static str {
        match self {
            Self::TopBar => "top-bar",
            Self::ListHeader => "list-header",
            Self::QueueHeader => "queue-header",
            Self::SettingsStatus => "settings-status",
            Self::QueueFooter => "queue-footer",
            Self::HeroFooter => "hero-footer",
        }
    }
}

/// One slot of a bar: the data the base paints (design D2).
#[derive(Debug, Clone, PartialEq)]
pub enum BarSlot {
    /// A run of text at one of the band's ink tokens.
    Text(BarText),
    /// An icon control: a CONTROL BASE icon button.
    Icon(BarIcon),
    /// An icon control under a hover tooltip, with a secondary press of its own.
    Tipped(BarTipped),
    /// A decoration glyph: an icon that takes no press.
    Glyph(BarGlyph),
    /// A CONTROL BASE pill: an action, a nav trigger, a state badge, or a bare
    /// word.
    Pill(BarPill),
    /// A status band's key hint: the key in the source hue and its label.
    Hint(BarHint),
    /// A Service destination's mark.
    Mark(BarMark),
    /// A tab strip: the top bar's destination tabs, with their overflow window.
    Tabs(BarTabsProps),
    /// A segmented control's tabs.
    Segment(BarSegmentProps),
    /// A dropdown: the trigger and the MENU popover under it.
    Menu(BarMenu),
    /// The Queue header's switcher and its Queue chooser.
    Switcher(BarSwitcher),
    /// The Queue header's filter control.
    Filter(BarFilter),
    /// FIELD BASE's field, inline on the band: the Library list's `/` filter,
    /// which rides the heading line beside the list's title.
    Field(BarField),
    /// The Library top bar's Search control: the icon, or the field inline
    /// while it is expanded.
    Search,
    /// The Queue header's playback-target control.
    PlaybackTarget,
    /// The Queue header's Speaker control: the icon and its open dropdown,
    /// which mounts its own store reads and its own popover
    /// (`local-audio-output` design D8).
    Speaker,
    /// A nested run of slots at one gap.
    Group(BarGroup),
}

/// The props of the bar.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct BarProps {
    /// The bar's look.
    pub look: BarLook,
    /// The leading slots, in paint order.
    #[props(default)]
    pub lead: Vec<BarSlot>,
    /// The title slot, when the bar names one.
    #[props(default)]
    pub title: Option<BarSlot>,
    /// The trailing slots, in paint order, pushed to the band's far edge.
    #[props(default)]
    pub trail: Vec<BarSlot>,
    /// Whether the band carries the flexible spacer a bar with no title needs:
    /// the Queue header keeps its trailing controls at the far edge with it.
    #[props(default)]
    pub spacer: bool,
    /// The consumer's own attributes: its hooks, its zone, and its name.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The bar.
#[component]
pub fn Bar(props: BarProps) -> Element {
    let look = props.look;
    let mut attrs = style::band_attrs(look);
    attrs.extend(props.attrs.iter().cloned());
    let lead = props.lead;
    let title = props.title;
    let trail = props.trail;
    let spacer = props.spacer;
    rsx! {
        div {
            style: style::band_style(),
            ..attrs,
            // A group with no slots paints no box: the band's flex gap would
            // otherwise space the empty box as a member, shifting the slots
            // that follow it.
            if !lead.is_empty() {
                div {
                    "data-bar-lead": "",
                    for slot in lead {
                        {slot.paint()}
                    }
                }
            }
            if let Some(title) = title {
                div {
                    "data-bar-title": "",
                    {title.paint()}
                }
            }
            if spacer {
                div { class: "min-w-0 flex-1", "data-bar-spacer": "" }
            }
            if !trail.is_empty() {
                div {
                    "data-bar-trail": "",
                    for slot in trail {
                        {slot.paint()}
                    }
                }
            }
        }
    }
}
