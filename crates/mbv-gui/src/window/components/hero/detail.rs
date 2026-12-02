//! The Library Hero's detail block: the one box that holds a Hero's artwork
//! and, beside it, its text column. Every destination's Hero paints its art
//! through this block — the Music, Shows, Emby, Audiobooks, Podcasts, and
//! Feeds Heroes through `LibraryHeroFrame` — so the art's container, and with
//! it the art's size and placement, cannot differ between destinations.
//!
//! The block wraps: the text sits beside the art when 320 px or more is free
//! and drops below it when the Hero is narrower, for every art shape.
//!
//! The text column is the block's own (invariant 38 rule 4): it takes the
//! neutral `GuiHeroDetailFrame` and the level's intent sink, and paints the
//! eyebrow, the name, the block pills, the labelled fact rows, and the actions
//! row through CONTROL BASE. No destination hands it rsx.

use dioxus_native::prelude::*;

use crate::art::GuiArtRef;
use crate::bridge::frame::hero::{GuiHeroActionFrame, GuiHeroDetailFrame, GuiHeroMenuEntryFrame};
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::bridge::frame::list::{GuiListId, GuiMetaSegmentFrame};
use crate::bridge::intent::GuiHeroAct;
use crate::window::components::hero::actions::actions_row;
use crate::window::components::hero::art::LibraryHeroArt;
use crate::window::components::hero::fact_rows::LibraryHeroFactRows;
use crate::window::components::hero::frame::own;
use crate::window::components::hero::pills::LibraryHeroPills;
use crate::window::components::typed_text::TypedText;

/// The Hero's heading look (user request 2026-11-24, revised 2026-11-25): the
/// queue now-playing block's bold mono face, so a Hero's title and the name
/// line under it read as one heading. Both keep their own case: the capitals
/// read too loud, so no `text-transform` applies.
const HERO_HEADING_STYLE: &str = "margin: 0; font-family: var(--font-mono); font-weight: 400; letter-spacing: 0.14em; color: var(--canvas-heading);";

/// The name line's size, in CSS pixels, while it names the series-level item:
/// a season, an album, a book (user request 2026-12-02): the app heading
/// size, shared with the top bar's tabs and the Settings title.
const HERO_NAME_PX: f32 = 14.0;

/// The name line's size, in CSS pixels, while it names an episode
/// (user request 2026-12-02): one step under the app heading size.
const HERO_EPISODE_NAME_PX: f32 = 13.0;

/// The props of the detail block.
#[derive(Props, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroDetailProps {
    /// The destination's attribute prefix: empty for Music, as in `shows` or
    /// `home` for the rest.
    pub attr: &'static str,
    /// The block's own attribute name, the hook the destination's tests take.
    pub block_attr: &'static str,
    /// The text column's lines: the label, the eyebrow, the selected item's
    /// name, the block pills, and the labelled fact rows.
    pub block: GuiHeroDetailFrame,
    /// The artwork box's shape and its fetched art.
    pub art_shape: GuiArtShapeFrame,
    pub art: Option<GuiArtRef>,
    /// The alternative text of the artwork.
    pub art_title: String,
    /// The artwork box's placeholder while no art is carried.
    #[props(default)]
    pub art_placeholder: Option<String>,
    /// The block's action row (design D5, D7): one CONTROL BASE pill per
    /// action, painted in the frame's order.
    pub actions: Vec<GuiHeroActionFrame>,
    /// The picked item's More actions entries, painted beside the actions.
    pub menu: Vec<GuiHeroMenuEntryFrame>,
    /// The list the Hero paints for: the identity the More actions menu's open
    /// fact is keyed by (design D11).
    pub list: GuiListId,
    /// The level's intent sink: every press goes back as one `GuiHeroAct`.
    pub send: Callback<GuiHeroAct>,
}

impl std::fmt::Debug for LibraryHeroDetailProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryHeroDetailProps")
            .field("attr", &self.attr)
            .field("block_attr", &self.block_attr)
            .field("block", &self.block)
            .field("art_shape", &self.art_shape)
            .field("art", &self.art)
            .field("art_title", &self.art_title)
            .field("art_placeholder", &self.art_placeholder)
            .field("actions", &self.actions)
            .field("menu", &self.menu)
            .field("list", &self.list)
            .finish_non_exhaustive()
    }
}

/// Whether a line has anything to paint: the line
/// carries at least one segment.
fn painted(segments: Option<&[GuiMetaSegmentFrame]>) -> bool {
    segments.is_some_and(|segments| !segments.is_empty())
}

/// Whether a line has a name to paint: the selected item's name, only when a
/// parent took the header (the former client `(block.name ?? '') !== ''`).
fn named(name: Option<&str>) -> bool {
    name.is_some_and(|name| !name.is_empty())
}

/// The detail block: the artwork box and the text column beside it.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroDetail(
    props: LibraryHeroDetailProps,
) -> Element {
    let LibraryHeroDetailProps {
        attr,
        block_attr,
        block,
        art_shape,
        art,
        art_title,
        art_placeholder,
        actions,
        menu,
        list,
        send,
    } = props;
    let band = art_shape == GuiArtShapeFrame::Landscape;
    let block_attrs = vec![Attribute::new(block_attr, "", None, false)];
    // The name line's size (user request 2026-11-24): an episode's name paints
    // one step under a series-level item's.
    let name_px = if block.name_episode {
        HERO_EPISODE_NAME_PX
    } else {
        HERO_NAME_PX
    };
    let texts = painted(block.eyebrow.as_deref())
        || named(block.name.as_deref())
        || !block.pills.is_empty()
        || !block.rows.is_empty();

    rsx! {
        section {
            // Every art shape wraps: the text drops under the art when the
            // Hero is too narrow to hold both side by side (the text's
            // 320 px basis), not only for a landscape still.
            class: "flex flex-wrap items-start",
            style: "gap: 18px 32px;",
            "aria-label": "{block.label}",
            ..block_attrs,
            LibraryHeroArt {
                shape: art_shape,
                art,
                title: art_title,
                attr,
                placeholder: art_placeholder,
            }
            div {
                class: "flex min-w-0 flex-1 flex-col",
                // A landscape still lines up level with the text; a square
                // or portrait shape takes the 8 px top pad.
                style: format!(
                    "gap: 18px; flex-basis: 320px; padding-top: {}px;",
                    if band { 0 } else { 8 }
                ),
                if texts {
                    div {
                        class: "flex flex-col",
                        style: "gap: 6px;",
                        if let Some(eyebrow) = block.eyebrow.as_ref().filter(|eyebrow| !eyebrow.is_empty()) {
                            span {
                                class: "font-mono",
                                style: "font-size: 12px; letter-spacing: 0.08em; color: var(--canvas-muted);",
                                TypedText { segments: eyebrow.clone() }
                            }
                        }
                        if let Some(name) = block.name.as_ref().filter(|name| !name.is_empty()) {
                            h2 {
                                style: format!(
                                    "{HERO_HEADING_STYLE} font-size: {name_px}px;"
                                ),
                                ..vec![Attribute::new(
                                    own(attr, "block-name"),
                                    "",
                                    None,
                                    false,
                                )],
                                "{name}"
                            }
                        }
                        if !block.pills.is_empty() {
                            LibraryHeroPills { attr, hook: "block-pills", pills: block.pills.clone() }
                        }
                        if !block.rows.is_empty() {
                            div {
                                style: "margin-top: 8px;",
                                LibraryHeroFactRows { attr, hook: "rows", rows: block.rows.clone() }
                            }
                        }
                    }
                }
                if !actions.is_empty() || !menu.is_empty() {
                    div {
                        class: "relative flex flex-wrap items-center",
                        style: "gap: 8px;",
                        { actions_row(&actions, &menu, &list, send) }
                    }
                }
            }
        }
    }
}
