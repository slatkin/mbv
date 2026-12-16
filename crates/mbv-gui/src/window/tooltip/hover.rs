//! The hovered tooltip (design D2 of `gui-tooltips`): the nearest ancestor of
//! the node Blitz resolved that carries [`TOOLTIP_ATTRIBUTE`], its text, and the
//! box it anchors to.
//!
//! Blitz resolves the hovered node itself (`refresh_hover` re-resolves it from
//! the last pointer position after every layout and scroll), so the launch copy
//! reads the hover fact from the document rather than from an `onpointerenter`
//! handler that would go stale under a still pointer. The extraction is pure
//! over the document, so its contracts are unit tests.
//!
//! The node's own identity is part of the target: two icons with the same text
//! are two tooltips, so a move between them updates the anchor, while a move
//! inside one icon (a button to its glyph) is the same target.

use blitz_dom::{BaseDocument, LocalName, NodeId};

use crate::window::input::f32_from_f64;
use crate::window::tooltip::TOOLTIP_ATTRIBUTE;

/// The window-space rectangle a tooltip anchors to (design D2), in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TooltipRect {
    /// The left edge.
    pub x: f32,
    /// The top edge.
    pub y: f32,
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
}

/// The tooltip the pointer rests on (design D2): the anchor node's identity, its
/// text, and the box it is placed against.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipTarget {
    /// The anchor node's id, as Blitz mints it: the machine's identity for the
    /// target, and the node an interaction suppresses.
    pub node_id: usize,
    /// The text the anchor's attribute carries.
    pub text: String,
    /// The anchor's box, in window coordinates.
    pub anchor: TooltipRect,
}

/// The tooltip the pointer rests on (design D2), or `None` while no ancestor of
/// the hovered node carries one.
///
/// The walk starts at the hovered node and climbs its parent chain, so resting
/// on a button's icon reads the button's tooltip. The first node carrying
/// [`TOOLTIP_ATTRIBUTE`] decides: an empty value is an opt-out and answers
/// `None`, so a descendant can silence a container it sits in.
#[must_use]
pub fn hovered_tooltip(document: &BaseDocument) -> Option<TooltipTarget> {
    let mut candidate = document.get_hover_node_id();
    while let Some(id) = candidate {
        let node = document.get_node(id)?;
        if let Some(text) = node.attr(LocalName::from(TOOLTIP_ATTRIBUTE)) {
            return target_at(document, id, text);
        }
        candidate = node.parent;
    }
    None
}

/// The node Blitz resolved as hovered (design D2), as the id the machine
/// suppresses after an interaction, or `None` while the pointer is outside the
/// window or over no node.
#[must_use]
pub fn hovered_node(document: &BaseDocument) -> Option<usize> {
    node_id(document.get_hover_node_id()?)
}

/// The target `text` names on `node`, or `None` while the attribute opts out or
/// the node has no box.
fn target_at(document: &BaseDocument, node: NodeId, text: &str) -> Option<TooltipTarget> {
    if text.is_empty() {
        return None;
    }
    let node_id = node_id(node)?;
    let rect = document.get_client_bounding_rect(node)?;
    Some(TooltipTarget {
        node_id,
        text: text.to_owned(),
        anchor: TooltipRect {
            x: f32_from_f64(rect.x),
            y: f32_from_f64(rect.y),
            width: f32_from_f64(rect.width),
            height: f32_from_f64(rect.height),
        },
    })
}

/// A node's id as a `usize`: Blitz mints it as a `u64` (the slot index and its
/// version), and every target mbv runs on holds ids in a `usize`.
fn node_id(node: NodeId) -> Option<usize> {
    usize::try_from(node.as_u64()).ok()
}
