//! HERO BASE's favourite heart (design D5, D7): the one toggle in the Hero
//! header band's upper right that shows the item's favourite state and flips
//! it. Every Hero whose frame carries the favourite's facts paints it, so the
//! control has one look and one press path across every destination. The
//! filled state is the rose over the Lucide heart's own fill, and only the
//! heart glyph turns the accent green on hover; the empty state is the muted
//! outline. A press names the state the item does not yet have, and the
//! level's act carries it to the core (design D7).

use dioxus_native::prelude::*;

use crate::window::icons::Heart;

/// The heart's size in CSS pixels: the header band's control is a step over
/// the title line's own buttons, so it reads as the band's one action.
const HEART_ICON_SIZE: u16 = 20;

/// The props of the heart control.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct HeroHeartProps {
    /// Whether the item is a favourite: the state the control shows.
    pub favourite: bool,
    /// The toggle's press, with the state the item takes: `true` favourites
    /// the item, `false` unfavourites it.
    pub on_toggle: Callback<bool>,
}

/// The Hero's heart: the favourite toggle in the header band's upper right.
#[component]
pub fn HeroHeart(props: HeroHeartProps) -> Element {
    let favourite = props.favourite;
    // The svg paints from its own `color` attribute, which a CSS `:hover` on
    // the button does not re-resolve, so the hover state is a signal that
    // names the glyph's colour: rose when favourited, muted when not, accent
    // green under the pointer.
    let mut hovered = use_signal(|| false);
    let (label, tooltip, fill) = if favourite {
        (
            "Remove from Favourites",
            "Unfavourite",
            "currentColor".to_owned(),
        )
    } else {
        ("Add to Favourites", "Favourite", "none".to_owned())
    };
    let color = if hovered() {
        "#a7c080"
    } else if favourite {
        "#e57e80"
    } else {
        "var(--canvas-muted)"
    };
    let on_toggle = props.on_toggle;
    rsx! {
        button {
            "type": "button",
            class: "flex flex-none items-center justify-center",
            style: "width: 32px; height: 32px; padding: 0; --hover-veil: transparent; background: none; border: none; color: {color}; cursor: pointer;",
            "aria-label": label,
            "aria-pressed": if favourite { "true" } else { "false" },
            // The heart is an icon-only control, so it names its short action
            // label for the shared tooltip framework (design D5 of
            // `gui-tooltips`) while its accessible name says what the press
            // does to the item.
            "data-tooltip": tooltip,
            "data-hero-heart": "",
            onpointerenter: move |_| hovered.set(true),
            onpointerleave: move |_| hovered.set(false),
            onclick: move |_| on_toggle.call(!favourite),
            Heart {
                size: HEART_ICON_SIZE,
                fill,
                color: color.to_owned(),
            }
        }
    }
}
