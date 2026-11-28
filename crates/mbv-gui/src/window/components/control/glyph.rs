//! The glyphs a control paints (`gui-component-architecture` design D1, D2):
//! the icon is data, never a consumer's `Element`, so a control cannot be
//! handed its own markup. The glyph paints through the `window::icons` leaf
//! parts, which stay where they are.
//!
//! A glyph's box and stroke are the two numbers an icon writes as its svg's
//! `width`, `height`, and `stroke-width` attributes, which the window's icons
//! resolve before usvg sees the subtree; no stylesheet token can carry them.
//! Each look names its own [`GlyphPaint`], so the numbers live with the look
//! that paints them and the stylesheet carries every other value.

use dioxus_native::prelude::*;

use crate::window::icons::{
    Check, ChevronDown, ChevronUp, ChevronsDownUp, ChevronsUpDown, Play, Plus, RefreshCcw, Shuffle,
    X,
};

/// A glyph's box and stroke: the svg attributes an icon paints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GlyphPaint {
    /// The svg's width and height, in CSS pixels.
    pub size: u16,
    /// The svg's stroke width, in the 24-unit view box.
    pub stroke: f32,
}

/// The glyph a control paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlGlyph {
    /// The list header's refresh.
    Refresh,
    /// The tree's Expand all.
    ExpandAll,
    /// The tree's Collapse all.
    CollapseAll,
    /// A field's clear control.
    Close,
    /// A filled Play.
    Play,
    /// A Shuffle.
    Shuffle,
    /// An Enqueue.
    Plus,
    /// A checkbox's check mark.
    Check,
    /// A closed node's toggle, and a pick button's menu mark.
    ChevronDown,
    /// An open node's toggle.
    ChevronUp,
}

impl ControlGlyph {
    /// The glyph, at `paint`'s box and stroke, with `class` merged into its svg
    /// class list.
    pub(super) fn paint(self, paint: GlyphPaint, class: &'static str) -> Element {
        let GlyphPaint { size, stroke } = paint;
        match self {
            Self::Refresh => rsx! { RefreshCcw { size, stroke_width: stroke, class } },
            Self::ExpandAll => rsx! { ChevronsUpDown { size, stroke_width: stroke, class } },
            Self::CollapseAll => rsx! { ChevronsDownUp { size, stroke_width: stroke, class } },
            Self::Close => rsx! { X { size, stroke_width: stroke, class } },
            // A Play in this window is the filled triangle: its body takes the
            // control's ink and its stroke adds nothing.
            Self::Play => rsx! {
                Play { size, stroke_width: 0.0, fill: "currentColor".to_owned(), class }
            },
            Self::Shuffle => rsx! { Shuffle { size, stroke_width: stroke, class } },
            Self::Plus => rsx! { Plus { size, stroke_width: stroke, class } },
            Self::Check => rsx! { Check { size, stroke_width: stroke, class } },
            Self::ChevronDown => rsx! { ChevronDown { size, stroke_width: stroke, class } },
            Self::ChevronUp => rsx! { ChevronUp { size, stroke_width: stroke, class } },
        }
    }
}
