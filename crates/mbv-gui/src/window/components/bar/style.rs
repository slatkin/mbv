//! The bar's shared band paint (`gui-component-architecture` design D10): the
//! inline style every bar reads and the attributes that key its look in the
//! stylesheet. The level's internals are private to the level, so only a bar
//! paints them.

use dioxus_native::prelude::*;

use crate::window::components::bar::BarLook;

/// The band's inline style: every value is one of the stylesheet's bar tokens,
/// and `assets/app.css` sets their values per look at the band's own root.
pub(super) fn band_style() -> &'static str {
    concat!(
        "height: var(--bar-height); ",
        "padding: var(--bar-padding); ",
        "gap: var(--bar-gap); ",
        "background: var(--bar-fill); ",
        "border-top: var(--bar-border-top); ",
        "border-bottom: var(--bar-border-bottom); ",
        "font-family: var(--bar-font-family); ",
        "font-size: var(--bar-font-size); ",
        "color: var(--bar-ink); ",
    )
}

/// The band's own attributes: the look's marker, before the consumer's hooks.
pub(super) fn band_attrs(look: BarLook) -> Vec<Attribute> {
    vec![Attribute::new("data-bar", look.name(), None, false)]
}
