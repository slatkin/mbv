//! The root's one floating tooltip layer (design D4 of `gui-tooltips`): the
//! bubble for the tooltip the machine made visible, painted at the window's top
//! over every panel, scroll container, popup, and toast.
//!
//! The window root mounts it once, last, so nothing the window paints can clip
//! it and no scrolled box can carry it away with its anchor. It is the only
//! reader of the root's tooltip signal, so a hover that shows nothing — or one
//! that only moves within one anchor — re-renders nothing.
//!
//! It reads the window size from the root's `ViewportSize` signal and places
//! the bubble through [`place_tooltip`] on frame 1: the text is measured, never
//! read back from a paint, so the first frame shows the bubble in place rather
//! than moving it after a report. It paints nothing while no tooltip is
//! visible, and while the window size is not yet known.

use dioxus_native::prelude::*;

use crate::window::layout::ViewportSize;
use crate::window::tooltip::{TooltipPlacement, VisibleTooltip, place_tooltip};

/// The bubble's fixed placement in the window (design D4), in CSS pixels: the
/// layer is a fixed box, so the coordinates [`place_tooltip`] computed against
/// the window hold wherever the page is scrolled.
///
/// `max-width` is the widest the bubble may paint, which is what wraps a
/// two-word label inside the 72 px pinned collapsed rail; `pointer-events:
/// none` keeps the bubble out of the pointer's way, so a press or a hover on it
/// reaches the surface beneath.
fn bubble_style(placement: TooltipPlacement) -> String {
    format!(
        "position: fixed; left: {}px; top: {}px; max-width: {}px; pointer-events: none;",
        placement.x, placement.y, placement.max_width
    )
}

/// The window's tooltip bubble (design D4): the active tooltip's text, placed
/// against its anchor inside the window.
///
/// It paints `role="tooltip"` and `data-tooltip-bubble` so the stylesheet's
/// chrome finds it and a painted-structure test reads it, and its text child
/// carries the tooltip's own words.
#[component]
pub fn TooltipLayer() -> Element {
    // `consume_context` is a hook, so both contexts are read on every render,
    // before the early returns below.
    let visible = consume_context::<Signal<Option<VisibleTooltip>>>();
    let viewport = consume_context::<ViewportSize>();
    let Some(tooltip) = visible.cloned() else {
        return rsx! {};
    };
    // The window size the root's container measured. Only the tooltip's own
    // render reads it, so a resize re-renders this layer only while a bubble is
    // painted.
    let Some(size) = viewport.signal().map(|size| size.cloned()) else {
        return rsx! {};
    };
    let placement = place_tooltip(tooltip.anchor, &tooltip.text, size);
    let text = tooltip.text;
    rsx! {
        div {
            "data-tooltip-bubble": "",
            role: "tooltip",
            style: "{bubble_style(placement)}",
            "{text}"
        }
    }
}
