//! The Hero's meta line (`gui-library-first-layout` design D3): one entry per
//! `GuiHeroMetaFrame`, in paint order, as the fine row of short facts under the
//! title — the item's own facts, and the larger unit's name first. The row
//! replaces the former fact pills.
//!
//! An entry with an external URL opens it when pressed, through the core's
//! open-url command, as the former link pill did — the core scheme-gates the
//! URL. An entry the frame marks as the item's place sends
//! [`GuiHeroAct::Title`], so the core opens the item's place in its library.
//! Every other entry is plain text. The entry's segments paint through
//! `TypedText`, so a value's type colour stays as today.

use dioxus_native::prelude::*;

use crate::bridge::frame::hero::GuiHeroMetaFrame;
use crate::bridge::intent::GuiHeroAct;
use crate::bridge::library::GuiLibraryCommand;
use crate::window::components::hero::frame::own;
use crate::window::components::typed_text::TypedText;
use crate::window::library::state::LibraryState;

/// The meta line's look: the artboard's fine fact row in the mono face,
/// muted, so the facts sit under the title as one line and never as a second
/// heading.
const META_STYLE: &str = "font-family: var(--font-mono); font-size: 12px; letter-spacing: 0.02em; color: var(--canvas-muted);";

/// The look a pressable entry adds: the date hue of a link and the dotted
/// underline the former `IMDb` action painted.
const META_LINK_STYLE: &str =
    "cursor: pointer; color: var(--canvas-source); text-decoration: underline dotted;
     text-decoration-thickness: 1px; text-underline-offset: 3px;
     background: none; border: 0; padding: 0; font: inherit;";

/// The word between two entries.
const SEPARATOR: &str = "\u{00b7}";

/// The props of the meta line (the `LibraryHeroMeta` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroMetaProps {
    /// The entries, in paint order.
    pub entries: Vec<GuiHeroMetaFrame>,
    /// The destination's attribute prefix: empty for Music, as in `shows` or
    /// `emby` for the rest.
    pub attr: &'static str,
    /// The level's intent sink: the place entry sends [`GuiHeroAct::Title`].
    pub send: Callback<GuiHeroAct>,
}

/// One entry's wire name, as the data hook spells it.
fn entry_wire(entry: &GuiHeroMetaFrame) -> &'static str {
    if entry.link.is_some() {
        "link"
    } else if entry.place {
        "place"
    } else {
        "text"
    }
}

/// One entry's press (design D3, D6): the entry's external URL opens through
/// `open_url`, the place entry sends [`GuiHeroAct::Title`], and plain text
/// carries no press at all.
pub(in crate::window::components::hero) fn entry_press(
    entry: &GuiHeroMetaFrame,
    open_url: Callback<String>,
    send: Callback<GuiHeroAct>,
) -> Option<Callback<()>> {
    if let Some(url) = entry.link.clone() {
        return Some(Callback::new(move |()| open_url.call(url.clone())));
    }
    entry
        .place
        .then(|| Callback::new(move |()| send.call(GuiHeroAct::Title)))
}

/// The Hero's meta line: one entry per fact, the linked and place entries
/// pressable.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroMeta(props: LibraryHeroMetaProps) -> Element {
    let library = consume_context::<LibraryState>();
    let open_url = Callback::new(move |url: String| {
        library.link.library(GuiLibraryCommand::OpenUrl { url });
    });
    rsx! {
        div {
            class: "flex flex-wrap items-center",
            style: "{META_STYLE} gap: 6px;",
            ..vec![Attribute::new(own(props.attr, "meta"), "", None, false)],
            for (index, entry) in props.entries.iter().enumerate() {
                {
                    let press = entry_press(entry, open_url, props.send);
                    let attrs = vec![Attribute::new(
                        own(props.attr, "meta-entry"),
                        entry_wire(entry),
                        None,
                        false,
                    )];
                    let segments = entry.segments.clone();
                    rsx! {
                        if index > 0 {
                            span { key: "{index}-separator", style: "{META_STYLE}", "{SEPARATOR}" }
                        }
                        if let Some(press) = press {
                            button {
                                key: "{index}",
                                "type": "button",
                                style: "{META_LINK_STYLE}",
                                onclick: move |_| press.call(()),
                                ..attrs,
                                TypedText { segments }
                            }
                        } else {
                            span {
                                key: "{index}",
                                style: "{META_STYLE}",
                                ..attrs,
                                TypedText { segments }
                            }
                        }
                    }
                }
            }
        }
    }
}
