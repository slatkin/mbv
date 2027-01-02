//! POPUP BASE (`gui-component-architecture` design D1, D2, D8, D10; invariant
//! 38): the window's one floating card. Every card the window anchors over a
//! surface — the row menu, a chooser, a Library dropdown, the track popover, a
//! confirmation modal, and the daemon-lost dialog — paints through this level's
//! card, so one placement, one chrome, one inside press, and one token family
//! serve them all.
//!
//! The card takes data: where it hangs as a [`PopupPlacement`], its look as a
//! [`look::PopupLook`], its accessible name, its own hooks as [`Attribute`]s,
//! and the press a press inside it runs. It takes no `Element`, no children, and
//! no closure that returns one (design D2); the two child levels, MENU and
//! DIALOG, own their content and paint the card's node themselves through
//! [`style::card_style`], as CONTROL BASE's variants paint `control/style.rs`'s
//! style.
//!
//! The look lives in `assets/app.css`, keyed by the `data-popup` attribute a
//! card paints (design D10): each look sets only the popup tokens' values at its
//! own root, and the card's inline style names no colour, size, or radius but
//! reads those tokens through [`style::card_style`]. A placement's measured
//! values (the row a menu opened on, a dropdown trigger's shift) arrive as data
//! and override the look's tokens on the node.
//!
//! Popups stack by DOM order (design D8): a press on a card reaches the card,
//! because Blitz hit-tests the topmost node, so no overlay ordering exists. A
//! card that closes on an outside press stops the press on itself and runs its
//! consumer's inside press ([`press::inside_press`]); the close itself belongs
//! to the consumer that owns the open fact (design D11).

pub mod dialog;
pub mod menu;

mod clamp;
pub(in crate::window::components) mod look;
mod press;
pub(in crate::window::components) mod style;

/// The measured placement a card takes (design D1, D10): the values the surface
/// that anchors it measures, which override the look's placement tokens. A
/// field a consumer leaves empty keeps the look's value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PopupPlacement {
    /// The card's top edge, when the anchor measures it.
    pub top: Option<String>,
    /// The card's right edge, when the anchor measures it.
    pub right: Option<String>,
    /// The card's bottom edge, when the anchor measures it.
    pub bottom: Option<String>,
    /// The card's left edge, when the anchor measures it.
    pub left: Option<String>,
    /// The card's width, when the anchor measures it.
    pub width: Option<String>,
}
