//! The popup card's shared paint (`gui-component-architecture` design D10): the
//! inline style every card reads, the placement custom properties a measured
//! anchor overrides, and the tokens the stylesheet sets per look. The level's
//! internals are private to the level, so only MENU and DIALOG paint them.

use std::fmt::Write as _;

use crate::window::components::popup::PopupPlacement;

/// The card's inline style: every value is one of the stylesheet's popup
/// tokens, and `assets/app.css` sets their values per look at the card's own
/// `data-popup` root.
const CARD_STYLE: &str = concat!(
    "position: var(--popup-position); ",
    "z-index: var(--popup-z); ",
    "top: var(--popup-top); ",
    "right: var(--popup-right); ",
    "bottom: var(--popup-bottom); ",
    "left: var(--popup-left); ",
    "margin-top: var(--popup-margin-top); ",
    "width: var(--popup-width); ",
    "min-width: var(--popup-min-width); ",
    "max-width: var(--popup-max-width); ",
    "height: var(--popup-height); ",
    "display: flex; ",
    "flex-direction: var(--popup-direction); ",
    "align-items: var(--popup-align); ",
    "justify-content: var(--popup-justify); ",
    "padding: var(--popup-padding); ",
    "gap: var(--popup-gap); ",
    "background: var(--popup-fill); ",
    "border: var(--popup-border); ",
    "border-radius: var(--popup-radius); ",
    "box-shadow: var(--popup-shadow); ",
    "--hover-veil: var(--popup-veil); ",
);

/// The card's style: the placement's inline custom properties, then the token
/// reads. An inline property wins over the look's stylesheet value, so a
/// measured anchor moves the card and a look's placement stands where the anchor
/// measures nothing.
pub(in crate::window::components::popup) fn card_style(placement: &PopupPlacement) -> String {
    let mut style = String::new();
    let values = [
        ("--popup-top", placement.top.as_deref()),
        ("--popup-right", placement.right.as_deref()),
        ("--popup-bottom", placement.bottom.as_deref()),
        ("--popup-left", placement.left.as_deref()),
        ("--popup-width", placement.width.as_deref()),
    ];
    for (name, value) in values {
        if let Some(value) = value {
            let _ = write!(style, "{name}: {value}; ");
        }
    }
    style.push_str(CARD_STYLE);
    style
}
