//! The Books destination's browse band (change `add-opds-ebook-reader`, design
//! D4): the OPDS root feed's navigation entries as one pill each, the Back
//! control a drilled-down browse paints, and the placeholder a catalog that
//! cannot present shows instead of its book list.
//!
//! The band paints one neutral [`GuiOpdsBandFrame`] and sends the core's own
//! commands: a pill press names the mode's index in the root feed, and the Back
//! control pops one feed. It owns no state — the browse session lives in the
//! core — so a repaint paints what the last feed answered.

use dioxus_native::prelude::*;

use crate::bridge::frame::library::GuiOpdsBandFrame;
use crate::bridge::library::GuiLibraryCommand;
use crate::window::channel::CoreLink;
use crate::window::components::control::pill::{Pill, PillTone};

/// The band's wrapper: the column's own padding, so the pills stand on the
/// header band's line and the list below them keeps its rule.
const BAND_STYLE: &str = "padding: 5px 16px 5px 8px;";

/// The word the band paints over a catalog that cannot present a book list.
const PLACEHOLDER_STYLE: &str = "padding: 8px 0 10px; font-size: 13px; color: var(--canvas-muted);";

/// The props of the browse band.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct OpdsBandProps {
    /// The band the Books destination's section carries.
    pub band: GuiOpdsBandFrame,
}

/// The browse band: the mode pills, the Back control, and the placeholder.
///
/// Every control sends a [`GuiLibraryCommand`] for the catalog, so the band
/// names no destination behaviour: a pill names the mode it paints, and the
/// Back control names the one feed it pops.
#[component]
pub fn OpdsBand(props: OpdsBandProps) -> Element {
    let link = consume_context::<CoreLink>();
    let band = &props.band;
    let modes: Vec<Element> = band
        .modes
        .iter()
        .map(|mode| {
            let index = mode.index;
            let send = link.clone();
            rsx! {
                Pill {
                    label: mode.label.clone(),
                    tone: if mode.active { PillTone::Accent } else { PillTone::Neutral },
                    press: Some(Callback::new(move |()| {
                        send.library(GuiLibraryCommand::OpdsMode { index });
                    })),
                    attrs: if mode.active {
                        vec![
                            Attribute::new("data-opds-mode", mode.label.clone(), None, false),
                            Attribute::new("data-opds-mode-active", "", None, false),
                        ]
                    } else {
                        vec![Attribute::new("data-opds-mode", mode.label.clone(), None, false)]
                    },
                }
            }
        })
        .collect();
    let back = band.back.clone().map(|title| {
        let send = link.clone();
        rsx! {
            Pill {
                label: title,
                tone: PillTone::Raised,
                press: Some(Callback::new(move |()| {
                    send.library(GuiLibraryCommand::OpdsBack);
                })),
                attrs: vec![Attribute::new("data-opds-back", "", None, false)],
            }
        }
    });
    rsx! {
        div {
            class: "flex flex-none flex-row flex-wrap items-center gap-2",
            style: "{BAND_STYLE}",
            "data-opds-band": "",
            { back }
            { modes.into_iter() }
            if let Some(placeholder) = band.placeholder.clone() {
                div {
                    style: "{PLACEHOLDER_STYLE}",
                    "data-opds-placeholder": "",
                    "{placeholder}"
                }
            }
        }
    }
}
