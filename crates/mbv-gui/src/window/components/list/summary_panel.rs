//! The Library summary panel (design D2, D3 of `library-summary-panel`): the
//! always-open, fixed-height panel a destination that offers summary categories
//! mounts between its list header and its main list or tree.
//!
//! The panel paints one neutral [`GuiSummaryFrame`]: a `32 px` band-styled
//! header carrying the destination's summary tabs and toolbar, and a body under
//! it whose height the mode alone fixes: `220 px` in LIST mode and the shorter
//! [`carousel::CAROUSEL_BODY_HEIGHT_PX`] in CAROUSEL mode, never the item
//! count's and never the panel's width's (spec "The summary panel keeps one
//! height per mode").
//!
//! The body is painted by the frame's mode: LIST mode paints five `44 px` rows
//! through LIST BASE, so the panel's rows keep the one hover, mark, context-menu,
//! and drag mechanics every other row has ([`list_mode`]); CAROUSEL mode paints
//! the strip of shape-sized cards between its two stepping controls
//! ([`carousel`]).
//!
//! The panel names no destination: a tab is one summary category, the toolbar's
//! facts are the frame's own, and every header press is a [`GuiSummaryIntent`]
//! the core resolves against the destination the window shows. The rows send
//! `GuiListIntent` acts on the frame's own list id, which the core admits beside
//! the main list's.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::summary::{GuiSummaryFrame, GuiSummaryMode};
use crate::bridge::intent::GuiListIntent;
use crate::window::channel::CoreLink;
use crate::window::components::list::ListSink;
use crate::window::components::list::geometry::{TREE_BAND_ROW_HEIGHT, TREE_ROOT_ROW_HEIGHT};
use crate::window::sections::SectionRef;
use crate::window::theme::{EfToken, ef_var};

mod carousel;
mod header;
mod list_mode;

#[cfg(test)]
mod tests;

/// The panel header's height, in logical pixels (design D3): the tree band's
/// own height, so the panel's tab bar reads as the band it sits under.
pub const SUMMARY_HEADER_HEIGHT_PX: f32 = TREE_BAND_ROW_HEIGHT;

/// One summary row's height, in logical pixels (design D3): the tree's root row
/// geometry, which the panel's List mode reuses.
pub const SUMMARY_ROW_HEIGHT_PX: f32 = TREE_ROOT_ROW_HEIGHT;

/// The rows List mode shows at once (design D3, spec "List mode displays five
/// scrollable rows inside the fixed height").
const ROWS_IN_VIEW: f32 = 5.0;

/// The List mode body's height, in logical pixels (design D3): the five rows it
/// shows.
pub const SUMMARY_BODY_HEIGHT_PX: f32 = ROWS_IN_VIEW * SUMMARY_ROW_HEIGHT_PX;

/// The summary panel's own list fill tokens: every resting row and card face
/// sits on the panel's `--ef-bg-dim` (`#1e2326`) surface, while selected and
/// hovered rows keep `--ef-bg2`.
pub(super) const SUMMARY_LIST_TOKENS: &str = "--list-frame-divider: 0; --list-row-fill: var(--ef-bg-dim); --list-row-fill-nested: var(--ef-bg-dim); --list-row-fill-selected: var(--ef-bg2);";

/// The props of the summary panel.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibrarySummaryPanelProps {
    /// The neutral summary frame the core minted for the shown destination.
    pub section: SectionRef<GuiSummaryFrame>,
    /// Whether the panel's rows arm the window's one `Enqueue` drag, as the
    /// Library panel's main list does (`gui-native-drag-and-drop` design D3).
    #[props(default)]
    pub drag: bool,
}

/// The panel's mode as the painted structure names it.
#[must_use]
fn mode_name(mode: GuiSummaryMode) -> &'static str {
    match mode {
        GuiSummaryMode::Carousel => "carousel",
        GuiSummaryMode::List => "list",
    }
}

/// The panel's act sink (design D1, D7): one core link and the panel's own list
/// identity, which the core mints beside the main list's. The List mode rows and
/// the Carousel's cards both send through it, so neither builds its own, and a
/// row's key is already the core's.
fn summary_sink(frame: &GuiSummaryFrame) -> ListSink<GuiRowKey> {
    let link = consume_context::<CoreLink>();
    ListSink::new(
        frame.id.clone(),
        use_callback(move |intent: GuiListIntent| link.list(intent)),
        use_callback(|key: GuiRowKey| key),
    )
}

/// The Library summary panel (design D2, D3): the fixed header band over the
/// fixed body, in the mode the frame carries.
///
/// The panel reads its frame through the section handle, so a repaint that
/// leaves the section alone paints nothing new, and it takes no state of its
/// own: the active tab, the mode, Hide played, and the rolling window are the
/// core's, and its rows and their pick come from the frame.
#[component]
pub fn LibrarySummaryPanel(props: LibrarySummaryPanelProps) -> Element {
    let section = props.section;
    let drag = props.drag;
    let mode = section.mode;
    // The body box's own fill: the dim `#1e2326` surface (`--ef-bg-dim`) below
    // the tab row's bottom rule in both Carousel and List modes.
    let bg_dim = ef_var(EfToken::BgDim);
    let body_height = match mode {
        GuiSummaryMode::Carousel => carousel::CAROUSEL_BODY_HEIGHT_PX,
        GuiSummaryMode::List => SUMMARY_BODY_HEIGHT_PX,
    };
    let body = match mode {
        GuiSummaryMode::Carousel => {
            rsx! { carousel::SummaryCarousel { section: SectionRef::clone(&section) } }
        }
        GuiSummaryMode::List => rsx! {
            list_mode::SummaryList { section: SectionRef::clone(&section), drag }
        },
    };
    rsx! {
        div {
            class: "flex flex-none flex-col",
            "data-library-summary": "",
            "data-summary-mode": mode_name(mode),
            header::SummaryHeader { section }
            div {
                "data-summary-body": "",
                // The body carries its mode's fixed height (design D3): a height
                // of its own, no flex growth, and no scroll of its own — the
                // list body under it scrolls inside this box.
                style: "height: {body_height}px; flex: none; overflow: hidden; background: {bg_dim};",
                {body}
            }
        }
    }
}
