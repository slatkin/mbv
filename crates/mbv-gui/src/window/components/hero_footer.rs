//! The Hero footer (user request 2026-12-08): the Wide Hero pane's own
//! toolbar band, the pane's floor under the Hero frame — the pane's answer to
//! the Queue footer. It trails with the pane's collapse control, whose press
//! toggles the pane between its full width and its collapsed rail.
//!
//! The control sits at the band's trailing edge — the pane's inner edge, the
//! side the pane shares with the list — the mirror of the Queue footer, whose
//! control sits at the Queue column's inner edge (its left edge). The
//! relative side is the point (user request 2026-12-08): both columns carry
//! their collapse control on the inner side of the expanded column.
//!
//! The toggle is window state ([`LibraryUiState`]'s `hero_collapsed`, the
//! Library panel's own interaction state, ADR 0036), so the press sends no
//! core act and the band reports no region.
//!
//! The control reverses with the state: the expanded pane paints
//! `ChevronsLeft` — the collapse points toward the pane's left edge — and
//! the collapsed rail paints `ChevronsRight`. The collapsed rail keeps this
//! band, and the Library panel gives the band the room the collapsed pane
//! frees (`library.rs`), so the control keeps its exact height and location at
//! the pane's floor in both states.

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
    let (glyph, label, tooltip) = if props.collapsed {
        (
            ControlGlyph::ChevronLeft,
            "Expand the Hero pane",
            "Expand hero",
        )
    } else {
        (
            ControlGlyph::ChevronsRight,
            "Collapse the Hero pane",
            "Collapse hero",
        )
    };
    rsx! {
        Bar {
            look: BarLook::HeroFooter,
            lead: vec![BarSlot::Icon(BarIcon {
                glyph,
                label: label.to_owned(),
                tooltip: tooltip.to_owned(),
                look: IconButtonLook::Collapse,
                tone: IconButtonTone::Muted,
                disabled: false,
                spin: false,
                onpress: Some(Callback::new(move |()| {
                    library.toggle_library_hero_collapse();
                })),
                onsecondary: None,
                attrs: vec![Attribute::new("data-hero-footer-collapse", "", None, false)],
            })],
            attrs: vec![Attribute::new("data-hero-footer", "", None, false)],
        }
    }
}
