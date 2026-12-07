//! The Hero's cast (`gui-library-first-layout` design D6): the people who are
//! not directors, by name only, as one plain list. No photo, no initials, and
//! no role — the core fetches no cast image — and a director shows in the
//! director fact row instead (`fact_rows.rs`).

use dioxus_native::prelude::*;

use crate::window::components::hero::frame::own;

/// A name's look: the artboard's name line, under the fact rows.
const NAME_STYLE: &str = "font-size: 13px; color: var(--canvas-text);";

/// The props of the cast list (the `LibraryHeroCast` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroCastProps {
    /// The cast members' names, in Emby order.
    pub names: Vec<String>,
    /// The destination's attribute prefix: empty for Music, as in `shows` or
    /// `emby` for the rest.
    pub attr: &'static str,
    /// The list's own attribute part, as in `cast`.
    pub hook: &'static str,
}

/// The Hero's cast: one line per name, nothing beside it.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroCast(props: LibraryHeroCastProps) -> Element {
    rsx! {
        div {
            class: "flex flex-col",
            style: "gap: 4px;",
            ..vec![Attribute::new(own(props.attr, props.hook), "", None, false)],
            for (index, name) in props.names.iter().enumerate() {
                span {
                    key: "{index}",
                    class: "min-w-0",
                    style: "{NAME_STYLE}",
                    ..vec![Attribute::new(own(props.attr, "cast-name"), "", None, false)],
                    "{name}"
                }
            }
        }
    }
}
