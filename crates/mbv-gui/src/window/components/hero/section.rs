//! The Hero's list band (gui-hero-design-polish design D2): a titled header —
//! the artboard's small caps word with the rule that fills the rest of the
//! line — over the body's WORKSPACE list. Every Hero that paints a titled list
//! band paints it through this level, under its own title (the Chapters and
//! Entries bands).
//!
//! The band takes the body's frame and its intent sink as data, never rsx
//! (invariant 38 rule 4). It paints the table's look (`WorkspaceLook::Table`):
//! a titled band is never the artist page's Tracklist body, which paints bare.
//! The Music track list and the Shows Episodes list pass
//! no title, so they paint bare under the frame without a label rule (user
//! directions 2026-11-26 and 2026-12-07): those destinations paint the
//! WORKSPACE list alone, as `hero/frame.rs` does.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiListFrame;
use crate::bridge::intent::GuiListIntent;
use crate::window::components::hero::frame::own;
use crate::window::components::list::WorkspaceView;
use crate::window::components::list::workspace::WorkspaceLook;

/// The section title's look: the label style (design D2), in the artboard's
/// small muted capitals.
pub(crate) const TITLE_STYLE: &str = "font-size: 12px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--canvas-muted);";

/// The props of the list band (the `LibraryHeroSection` props, in order).
#[derive(Props, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroSectionProps {
    /// The band's title word, as the header paints it.
    pub title: String,
    /// The destination's attribute prefix: empty for Music, as in `shows` or
    /// `emby` for the rest.
    pub attr: &'static str,
    /// The band's own attribute part, as in `list`.
    pub hook: &'static str,
    /// The body's WORKSPACE list.
    pub frame: GuiListFrame,
    /// The body band's sink: a body act carries the body list's own identity
    /// (design D7).
    pub send: Callback<GuiListIntent>,
}

impl std::fmt::Debug for LibraryHeroSectionProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryHeroSectionProps")
            .field("title", &self.title)
            .field("attr", &self.attr)
            .field("hook", &self.hook)
            .field("frame", &self.frame)
            .finish_non_exhaustive()
    }
}

/// The Hero's titled list band: the header with its rule over the body's
/// WORKSPACE list.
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
            WorkspaceView { frame: props.frame, send: props.send, look: WorkspaceLook::Table }
        }
    }
}
