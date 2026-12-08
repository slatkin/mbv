//! The Hero footer (user request 2026-12-08): the Wide Hero pane's own
//! toolbar band, the pane's floor under the Hero frame — the pane's answer to
//! the Queue footer. It leads with the pane's collapse control, whose press
//! toggles the pane between its full width and its collapsed rail.
//!
//! The toggle is window state ([`LibraryUiState`]'s `hero_collapsed`, the
//! Library panel's own interaction state, ADR 0036), so the press sends no
//! core act and the band reports no region.
//!
//! The control reverses with the state: the expanded pane paints
//! `ChevronsLeft` — the collapse points toward the pane's left edge, the
//! mirror of the Queue footer's `ChevronsRight` — and the collapsed rail
//! paints `ChevronsRight`. The control sits in the band's floor in both
//! states, so its press target keeps its height and edge between them, as
//! the Queue's collapsed rail keeps the footer band's height for its expand
//! control (user request 2026-12-08).

use dioxus_native::prelude::*;

use crate::window::components::bar::{Bar, BarIcon, BarLook, BarSlot};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButtonLook, IconButtonTone};
use crate::window::library::state::LibraryState;

/// The props of the Hero footer (the `HeroFooter` props).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct HeroFooterProps {
    /// Whether the Hero pane is collapsed to its rail: the glyph and the
    /// names name the press's effect.
    pub collapsed: bool,
}

/// The Hero pane's footer band: the collapse control at the band's left edge.
#[component]
pub fn HeroFooter(props: HeroFooterProps) -> Element {
    let library = consume_context::<LibraryState>();
    let (glyph, label) = if props.collapsed {
        (ControlGlyph::ChevronsRight, "Expand the Hero pane")
    } else {
        (ControlGlyph::ChevronLeft, "Collapse the Hero pane")
    };
    rsx! {
        Bar {
            look: BarLook::HeroFooter,
            lead: vec![BarSlot::Icon(BarIcon {
                glyph,
                label: label.to_owned(),
                title: Some(label.to_owned()),
                look: IconButtonLook::Collapse,
                tone: IconButtonTone::Muted,
                disabled: false,
                spin: false,
                onpress: Some(Callback::new(move |()| {
                    library.toggle_library_hero_collapse();
                })),
                attrs: vec![Attribute::new("data-hero-footer-collapse", "", None, false)],
            })],
            attrs: vec![Attribute::new("data-hero-footer", "", None, false)],
        }
    }
}
