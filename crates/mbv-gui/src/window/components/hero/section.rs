//! The Hero's section band (gui-hero-design-polish design D2): a titled
//! header — the artboard's small caps word with the rule that fills the rest
//! of the line — over the section's content. The Overview, Cast, and list
//! bands (Episodes, Chapters, Entries) each paint through it, so one header
//! look carries every Hero section.
//!
//! The band takes the content as data (invariant 38 rule 4): the overview
//! text, the cast members, or the body's WORKSPACE list with its intent sink.
//! A destination hands it no rsx. The Music track list passes no title, so it
//! paints bare under the frame without a label rule (user direction
//! 2026-11-26).

use dioxus_native::prelude::*;

use crate::bridge::frame::hero::GuiHeroCastMemberFrame;
use crate::bridge::frame::list::GuiListFrame;
use crate::bridge::intent::GuiListIntent;
use crate::window::components::hero::cast::LibraryHeroCast;
use crate::window::components::hero::frame::own;
use crate::window::components::list::WorkspaceView;

/// The section title's look: the label style (design D2), in the artboard's
/// small muted capitals.
const TITLE_STYLE: &str = "font-size: 12px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--canvas-muted);";

/// The overview line's look (design D2): the artboard's body text.
const OVERVIEW_STYLE: &str =
    "margin: 0; font-size: 14px; line-height: 1.5; color: var(--canvas-muted);";

/// What a Hero section band paints under its header (design D2, D5): the
/// item's overview, its cast grid, or the body's WORKSPACE list.
#[derive(Clone, PartialEq)]
pub(in crate::window::components::hero) enum HeroSectionContent {
    /// The item's overview text.
    Overview(String),
    /// The movie's cast, in Emby order.
    Cast(Vec<GuiHeroCastMemberFrame>),
    /// The body's WORKSPACE list and the sink its acts ride.
    Body {
        frame: GuiListFrame,
        send: Callback<GuiListIntent>,
    },
}

/// The props of the section band (the `LibraryHeroSection` props, in order).
#[derive(Props, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroSectionProps {
    /// The section's title word, as the header paints it.
    pub title: String,
    /// The destination's attribute prefix: empty for Music, as in `shows` or
    /// `emby` for the rest.
    pub attr: &'static str,
    /// The section's own attribute part, as in `overview`, `cast`, or `list`.
    pub hook: &'static str,
    /// The section's content.
    pub content: HeroSectionContent,
}

impl std::fmt::Debug for LibraryHeroSectionProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryHeroSectionProps")
            .field("title", &self.title)
            .field("attr", &self.attr)
            .field("hook", &self.hook)
            .finish_non_exhaustive()
    }
}

/// The content under the section's header, painted from the band's data.
fn section_content(attr: &'static str, content: HeroSectionContent) -> Element {
    match content {
        HeroSectionContent::Overview(overview) => rsx! {
            p {
                class: "min-w-0",
                style: "{OVERVIEW_STYLE}",
                ..vec![Attribute::new(own(attr, "overview"), "", None, false)],
                "{overview}"
            }
        },
        HeroSectionContent::Cast(members) => rsx! {
            LibraryHeroCast { attr, hook: "cast-grid", members }
        },
        HeroSectionContent::Body { frame, send } => rsx! {
            WorkspaceView { frame, send }
        },
    }
}

/// The Hero's section: the titled header with a rule over its content.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroSection(
    props: LibraryHeroSectionProps,
) -> Element {
    rsx! {
        section {
            class: "flex flex-col",
            style: "gap: 14px;",
            "aria-label": "{props.title}",
            ..vec![Attribute::new(own(props.attr, props.hook), "", None, false)],
            div {
                class: "flex items-center",
                style: "gap: 12px;",
                span {
                    class: "font-mono",
                    style: "{TITLE_STYLE}",
                    "{props.title}"
                }
                div {
                    style: "flex: 1; height: 1px; background: var(--canvas-border);",
                }
            }
            { section_content(props.attr, props.content) }
        }
    }
}
