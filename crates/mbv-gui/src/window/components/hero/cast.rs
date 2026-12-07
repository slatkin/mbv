//! The Hero's cast (`gui-library-first-layout` design D6): the people who are
//! not directors, by name only, in the old cast card's presentation (user
//! direction 2026-12-07): one bordered, rounded card of flush rows, each row a
//! name, the rows alternating two opaque fills. No photo, no initials, and no
//! role — the core fetches no cast image — and a director shows in the
//! director fact row instead (`fact_rows.rs`). The card paints one column: the
//! Hero pane is narrower than the two columns the artboard's card split at.

use dioxus_native::prelude::*;

use crate::window::components::hero::frame::own;

/// The card's look: one bordered, rounded frame that clips its flush rows.
const CARD_STYLE: &str =
    "border: 1px solid var(--canvas-border); border-radius: 10px; overflow: hidden;";

/// A row's look: the old card's row padding around the name.
const ROW_STYLE: &str = "padding: 8px 12px;";

/// A name's look: the artboard's name line.
const NAME_STYLE: &str = "font-size: 13px; color: var(--canvas-text);";

/// The two row fills of the zebra: the light row over the dark one, both
/// opaque and both away from the pane, so the card reads as one box.
const CAST_LIGHT_ROW: &str = "#2e383c";
const CAST_DARK_ROW: &str = "#232a2e";

/// The props of the cast card (the `LibraryHeroCast` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroCastProps {
    /// The cast members' names, in Emby order.
    pub names: Vec<String>,
    /// The destination's attribute prefix: empty for Music, as in `shows` or
    /// `emby` for the rest.
    pub attr: &'static str,
    /// The card's own attribute part, as in `cast`.
    pub hook: &'static str,
}

/// The Hero's cast: one bordered card of names, a row per member, the rows
/// alternating the artboard's two fills.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroCast(props: LibraryHeroCastProps) -> Element {
    rsx! {
        div {
            class: "flex flex-col",
            style: "{CARD_STYLE}",
            ..vec![Attribute::new(own(props.attr, props.hook), "", None, false)],
            for (index, name) in props.names.iter().enumerate() {
                {
                    let fill = row_fill(index);
                    rsx! {
                        div {
                            key: "{index}",
                            class: "flex min-w-0 items-center",
                            style: "background: {fill}; {ROW_STYLE}",
                            ..vec![Attribute::new(own(props.attr, "cast-member"), "", None, false)],
                            span {
                                class: "min-w-0",
                                style: "{NAME_STYLE}",
                                ..vec![Attribute::new(own(props.attr, "cast-name"), "", None, false)],
                                "{name}"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The fill of the member at `index`: the rows alternate from the light one.
fn row_fill(index: usize) -> &'static str {
    if index.is_multiple_of(2) {
        CAST_LIGHT_ROW
    } else {
        CAST_DARK_ROW
    }
}
