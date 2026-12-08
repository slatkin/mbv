//! The Hero's cast (`gui-library-first-layout` design D6): the people who are
//! not directors, in the old cast card's presentation (user direction
//! 2026-12-07), as a two-column table (user request 2026-12-08): one bordered,
//! rounded card of flush rows, each row the member's name and, when the item
//! credits one, the role at the row's right end. The rows alternate two opaque
//! fills. No photo and no initials — the core fetches no cast image — and a
//! director shows in the director fact row instead (`fact_rows.rs`).

use dioxus_native::prelude::*;

use crate::bridge::frame::hero::GuiCastMemberFrame;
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

/// A role's look: the name line's size in the muted tone, at the row's right
/// end.
const ROLE_STYLE: &str = "font-size: 13px; color: var(--canvas-muted);";

/// The props of the cast card (the `LibraryHeroCast` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroCastProps {
    /// The cast members, in Emby order.
    pub cast: Vec<GuiCastMemberFrame>,
    /// The destination's attribute prefix: empty for Music, as in `shows` or
    /// `emby` for the rest.
    pub attr: &'static str,
    /// The card's own attribute part, as in `cast`.
    pub hook: &'static str,
}

/// The Hero's cast: one bordered card of members, a row per member — the
/// name, then the role at its right end when the item credits one — the rows
/// alternating the artboard's two fills.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroCast(props: LibraryHeroCastProps) -> Element {
    rsx! {
        div {
            class: "flex flex-col",
            style: "{CARD_STYLE}",
            ..vec![Attribute::new(own(props.attr, props.hook), "", None, false)],
            for (index, member) in props.cast.iter().enumerate() {
                {
                    let fill = row_fill(index);
                    let name = member.name.clone();
                    let role = member.role.clone();
                    rsx! {
                        div {
                            key: "{index}",
                            class: "flex min-w-0 items-center justify-between gap-3",
                            style: "background: {fill}; {ROW_STYLE}",
                            ..vec![Attribute::new(own(props.attr, "cast-member"), "", None, false)],
                            span {
                                class: "min-w-0",
                                style: "{NAME_STYLE}",
                                ..vec![Attribute::new(own(props.attr, "cast-name"), "", None, false)],
                                "{name}"
                            }
                            if let Some(role) = role {
                                span {
                                    class: "min-w-0 text-right",
                                    style: "{ROLE_STYLE}",
                                    ..vec![Attribute::new(own(props.attr, "cast-role"), "", None, false)],
                                    "{role}"
                                }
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
