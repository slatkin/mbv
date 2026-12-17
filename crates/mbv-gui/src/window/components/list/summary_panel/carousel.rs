//! The summary panel's Carousel body (design D3 of `library-summary-panel`):
//! the horizontal strip of media-shaped cards inside the panel's fixed `220 px`
//! body, with its `<` and `>` stepping controls and its wheel stepping.
//!
//! The card strip is a later dispatch of `library-summary-panel`; today the body
//! paints the same fixed box empty, so the panel's height is the one height in
//! both modes and the mount can land on its own.

use dioxus_native::prelude::*;

/// The Carousel body: the fixed body box the card strip will paint in.
pub(super) fn summary_carousel() -> Element {
    // Carousel body: dispatch D-b
    rsx! {
        div {
            "data-summary-carousel": "",
            style: "height: 100%;",
        }
    }
}
