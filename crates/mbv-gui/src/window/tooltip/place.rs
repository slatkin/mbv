//! Tooltip placement (design D4 of `gui-tooltips`): where the bubble paints for
//! its anchor, clamped inside the window and flipped above an anchor near the
//! bottom edge.
//!
//! The bubble's size is measured on frame 1 rather than read back from a paint,
//! so the first frame shows it in place instead of moving it after a report: the
//! text is measured over the process Parley measure ([`measure_text_box`]) with
//! the tooltip face, and the bubble adds its own padding and border. On the
//! 72 px pinned collapsed rail the text wraps inside the rail instead of
//! overflowing it.
//!
//! The placement is a pure function of the anchor, the text, and the window, so
//! its contracts are unit tests.

use crate::bridge::layout::LayoutSize;
use crate::window::tokens::TypeRole;
use crate::window::tooltip::hover::TooltipRect;
use crate::window::truncate::{TextStyle, measure_text_box};

/// The gap between the anchor's edge and the bubble, in CSS pixels.
const GAP: f32 = 6.0;

/// The least distance the bubble keeps from the window's edges, in CSS pixels.
const EDGE_MARGIN: f32 = 6.0;

/// The least distance a narrow pinned rail keeps from its edges, in CSS pixels:
/// 6 px on either side of a 72 px rail leaves no room for a wrapped label.
const NARROW_EDGE_MARGIN: f32 = 4.0;

/// The width at or below which the window counts as a narrow rail (design D4):
/// the 72 px pinned collapsed rail, with room for its own border.
const NARROW_WIDTH: f32 = 80.0;

/// The bubble's horizontal chrome, in CSS pixels: 8 px padding a side and a 1 px
/// border a side.
const HORIZONTAL_CHROME: f32 = 2.0 * 8.0 + 2.0 * 1.0;

/// The bubble's vertical chrome, in CSS pixels: 4 px padding a side and a 1 px
/// border a side.
const VERTICAL_CHROME: f32 = 2.0 * 4.0 + 2.0 * 1.0;

/// The cushion the measured width leaves for the sub-pixel difference between
/// the Parley measure and Blitz's own box (design D4), in CSS pixels.
const WIDTH_CUSHION: f32 = 2.0;

/// The text's least content width, in CSS pixels, so a wide tooltip still
/// measures a box.
const LEAST_CONTENT_WIDTH: f32 = 1.0;

/// The width of one bubble's text, in CSS pixels: the small prose role, which
/// the bubble's rule paints too (design D4, and D1 of `gui-ui-refresh`).
#[must_use]
fn tooltip_style() -> TextStyle {
    TypeRole::SmallProse.text_style()
}

/// Where the root's layer paints the bubble (design D4), in window coordinates.
///
/// The layer paints `left: x`, `top: y`, and `max-width: max_width`, and the text
/// wraps inside those. `width` and `height` are the box the clamp and the flip
/// computed — the size the measure gives, capped by `max_width` — so the flip
/// and the clamping are checkable without a paint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TooltipPlacement {
    /// The bubble's left edge.
    pub x: f32,
    /// The bubble's top edge.
    pub y: f32,
    /// The bubble's measured width: its text plus its padding and border, capped
    /// by `max_width`.
    pub width: f32,
    /// The bubble's measured height: its text, wrapped at `max_width`, plus its
    /// padding and border.
    pub height: f32,
    /// The bubble's `max-width` (design D4): the widest the bubble may paint,
    /// which is what wraps a two-word label inside a narrow rail.
    pub max_width: f32,
}

/// Place `text`'s bubble against `anchor` inside `viewport` (design D4).
///
/// The bubble prefers the space below its anchor and flips above it when the
/// space below cannot hold it and the space above is the better of the two. It
/// centres on the anchor and then clamps inside the window's margins.
#[must_use]
pub fn place_tooltip(anchor: TooltipRect, text: &str, viewport: LayoutSize) -> TooltipPlacement {
    let margin = margin(viewport.width);
    let max_width = (viewport.width - 2.0 * margin).max(LEAST_CONTENT_WIDTH);
    let content_width = (max_width - HORIZONTAL_CHROME).max(LEAST_CONTENT_WIDTH);
    let (text_width, text_height) = measure_text_box(text, tooltip_style(), Some(content_width));
    let width = (text_width + HORIZONTAL_CHROME + WIDTH_CUSHION).min(max_width);
    let height = text_height + VERTICAL_CHROME;
    TooltipPlacement {
        x: left(anchor, width, viewport.width, margin),
        y: top(anchor, height, viewport.height, margin),
        width,
        height,
        max_width,
    }
}

/// The distance the bubble keeps from the window's edges: a narrow rail keeps
/// less, so a wrapped label has room.
#[must_use]
fn margin(viewport_width: f32) -> f32 {
    if viewport_width <= NARROW_WIDTH {
        NARROW_EDGE_MARGIN
    } else {
        EDGE_MARGIN
    }
}

/// The bubble's left edge: centred on the anchor, then clamped inside the
/// window's margins.
#[must_use]
fn left(anchor: TooltipRect, width: f32, viewport_width: f32, margin: f32) -> f32 {
    let centred = anchor.x + (anchor.width - width) / 2.0;
    let furthest = (viewport_width - width - margin).max(margin);
    centred.clamp(margin, furthest)
}

/// The bubble's top edge: below the anchor, flipped above it when the space
/// below cannot hold the bubble and the space above is the better of the two.
#[must_use]
fn top(anchor: TooltipRect, height: f32, viewport_height: f32, margin: f32) -> f32 {
    let below = anchor.y + anchor.height + GAP;
    let above = anchor.y - GAP - height;
    let overflows_below = below + height + margin > viewport_height;
    let more_room_above = anchor.y > viewport_height - (anchor.y + anchor.height);
    if overflows_below && (above >= margin || more_room_above) {
        return above.max(margin);
    }
    below
}
