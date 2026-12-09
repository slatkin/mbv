//! LIBRARY LIST's A to Z rail (design D4, D6, D10): the letters beside a
//! name-sorted list, one 22 px letter a row. A letter no painted row carries is
//! disabled, so it cannot scroll; a press scrolls the list to the row the
//! entry names — the letter's heading, or its first item row in the Thumbnails
//! layout (gui-library-first-layout design D9). The rail marks no letter: the
//! lists that paint it keep no cursor.
//!
//! The rail's data is the frame's rail crossed with the painted rows
//! ([`super::rows::rail_entries`]), so the level owns no letter of its own. Its
//! look is the level's tokens (design D10): the letter's face, size, and tone,
//! and the disabled letter's tone as a second value of the same token, so no
//! component names a colour.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowKey;

use super::rows::RailEntry;

/// The rail's width, in logical pixels: one 28 px column beside the list. The
/// pinned band stops at it (`tree-accordion-library-roots` design D3), so a
/// letter stays pressable.
pub(super) const RAIL_WIDTH_PX: f32 = 28.0;

/// The rail's props (design D6): its letters, and what a press does.
#[derive(Props, Debug, Clone, PartialEq)]
pub(super) struct LibraryLetterRailProps {
    /// The A to Z letters and the first painted row under each.
    pub letters: Vec<RailEntry>,
    /// The press on an enabled letter: it scrolls to that letter's first row.
    pub jump: Callback<GuiRowKey>,
}

/// One letter's box: the rail's geometry, and the disabled tone through the one
/// tone token where the letter cannot scroll (design D10).
fn letter_style(disabled: bool) -> String {
    let tone = if disabled {
        "--list-rail-letter-tone: var(--list-rail-letter-tone-disabled);"
    } else {
        ""
    };
    format!(
        "width: 24px; height: 22px; padding: 0; border: 0; border-radius: 3px; font-family: var(--list-rail-letter-family); font-size: var(--list-rail-letter-size); color: var(--list-rail-letter-tone); {tone}"
    )
}

/// The letter rail.
#[component]
pub(super) fn LibraryLetterRail(props: LibraryLetterRailProps) -> Element {
    let jump = props.jump;
    rsx! {
        nav {
            class: "flex flex-none flex-col items-center",
            "aria-label": "Jump to letter",
            style: "width: {RAIL_WIDTH_PX}px; padding-top: 4px;",
            "data-library-region": "rail",
            for entry in props.letters.iter() {
                {
                    let letter = entry.letter;
                    let target = entry.first.clone();
                    let disabled = target.is_none();
                    let cursor = if disabled { "default" } else { "pointer" };
                    let style = letter_style(disabled);
                    let mut marks = Vec::new();
                    if disabled {
                        marks.push(Attribute::new("disabled", "true", None, false));
                    }
                    rsx! {
                        button {
                            "type": "button",
                            class: "flex items-center justify-center",
                            style: "{style} cursor: {cursor};",
                            "data-library-rail-letter": "{letter}",
                            onclick: move |_| {
                                if let Some(target) = target.clone() {
                                    jump.call(target);
                                }
                            },
                            ..marks,
                            "{letter}"
                        }
                    }
                }
            }
        }
    }
}
