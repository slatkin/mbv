//! The Library summary panel (design D2, D3 of `library-summary-panel`): the
//! always-open, fixed-height panel a destination that offers summary categories
//! mounts between its list header and its main list or tree.
//!
//! The panel paints one neutral [`GuiSummaryFrame`]: a `34 px` header carrying
//! the destination's summary tabs and toolbar, `14 px` of space under it, and a
//! fixed `152 px` body. The height is the frame's own, never the item count's
//! and never the panel's width's (spec "The summary panel's content area SHALL
//! maintain one fixed height"), so switching Carousel and List modes moves
//! nothing above or below the panel.
//!
//! The body is painted by the frame's mode: LIST mode paints three `48 px` rows
//! through LIST BASE, so the panel's rows keep the one hover, mark, context-menu,
//! and drag mechanics every other row has ([`list_mode`]); CAROUSEL mode paints
//! the strip of shape-sized cards ([`carousel`]).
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
use crate::window::components::list::geometry::TREE_ROOT_ROW_HEIGHT;
use crate::window::sections::SectionRef;
use crate::window::theme::{EfToken, ef_var};

mod carousel;
mod header;
mod list_mode;

#[cfg(test)]
mod tests;

/// The panel header's height, in logical pixels (design D6): its own row, which
/// no tree geometry names.
pub const SUMMARY_HEADER_HEIGHT_PX: f32 = 34.0;

/// The space under the panel header, in logical pixels (design D6): the band
/// sits this far above the body it heads.
const SUMMARY_HEADER_GAP_PX: f32 = 14.0;

/// One summary row's height, in logical pixels (design D6): the tree's root row
/// geometry, which the panel's List mode reuses.
pub const SUMMARY_ROW_HEIGHT_PX: f32 = TREE_ROOT_ROW_HEIGHT;

/// The rows List mode shows at once (design D6, spec "List mode displays three
/// scrollable rows inside the fixed height").
const ROWS_IN_VIEW: f32 = 3.0;

/// The List body's padding above and below its viewport, in logical pixels
/// (design D6): the panel's own inset, which leaves the viewport its three rows.
pub const SUMMARY_LIST_PAD_PX: f32 = 4.0;

/// The panel body's height, in logical pixels (design D6): the three rows List
/// mode shows inside their padding, which is the Carousel's `136 px` card
/// inside its `8 px` either side, so the mode switch moves nothing.
pub const SUMMARY_BODY_HEIGHT_PX: f32 =
    ROWS_IN_VIEW * SUMMARY_ROW_HEIGHT_PX + 2.0 * SUMMARY_LIST_PAD_PX;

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
    // The strip's own state (design D6): the header's previous and next controls
    // and the body's cards and wheel move one offset, so the panel holds it here
    // and hands it to both.
    let strip = carousel::use_strip(&section);
    // The body box's own fill (design D3): the recessed surface the cards and
    // the rows sit on, so the panel reads as one block under the raised header.
    let bg0 = ef_var(EfToken::Bg0);
    let body = match mode {
        GuiSummaryMode::Carousel => rsx! {
            carousel::SummaryCarousel { section: SectionRef::clone(&section), strip }
        },
        GuiSummaryMode::List => rsx! {
            list_mode::SummaryList { section: SectionRef::clone(&section), drag }
        },
    };
    rsx! {
        div {
            class: "flex flex-none flex-col",
            // The header's own band ends this far above the body (design D6).
            style: "gap: {SUMMARY_HEADER_GAP_PX}px;",
            "data-library-summary": "",
            "data-summary-mode": mode_name(mode),
            header::SummaryHeader { section, strip }
            div {
                "data-summary-body": "",
                // The body carries the fixed height in both modes (design D6):
                // a height of its own, no flex growth, and no scroll of its
                // own — the list body under it scrolls inside this box.
                style: "height: {SUMMARY_BODY_HEIGHT_PX}px; flex: none; overflow: hidden; background: {bg0};",
                {body}
            }
        }
    }
}
