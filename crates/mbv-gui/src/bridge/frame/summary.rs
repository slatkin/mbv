//! The Library summary panel's neutral frame (design D1 of
//! `library-summary-panel`): the tabbed panel mounted above the list in the
//! destinations that offer one, and its tabs, its presentation mode, its
//! toolbar facts, its pick, and its rows.
//!
//! The frame names no destination: a tab is one summary category, a row is the
//! shared neutral [`GuiListRowFrame`], and the core has already filtered the
//! rows by Hide played. The panel's own list identity keeps the surface's
//! scroll and width away from the main list's state.

use std::sync::Arc;

use super::list::{GuiListId, GuiListNoticeFrame, GuiListRowFrame, GuiRowKey, GuiRowSwitchFrame};

/// The summary panel's frame (design D1): one destination's summary surface,
/// the fixed panel the window paints between the list header and the main list
/// or tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSummaryFrame {
    /// Stable list id for the summary surface (e.g. `summary:shows:{lib_idx}`),
    /// distinct from the main list's [`GuiListId`](super::list::GuiListId) so
    /// the window's scroll/width state and the drag-source specs never collide.
    pub id: GuiListId,
    /// Tabs in paint order; exactly one has `active == true`.
    pub tabs: Vec<GuiSummaryTabFrame>,
    /// The library's active presentation mode.
    pub mode: GuiSummaryMode,
    /// `Some(bool)` when the active tab supports Hide played; `None` on Shows
    /// Upcoming.
    pub hide_played: Option<bool>,
    /// The tab-specific segmented switch (the `7d` / `14d` / `30d` window on
    /// Homevideos and Podcasts Recent), `None` on every other tab.
    pub window_switch: Option<GuiRowSwitchFrame>,
    /// The card art shape the panel's cards paint in Carousel mode.
    pub art_shape: GuiSummaryArtShape,
    /// The destination's one pick while the active tab paints that item's row:
    /// the list frame's `selected` names the same key, so the panel and the list
    /// under it mark one pressed surface.
    pub selected: Option<GuiRowKey>,
    /// The active tab's items in paint order, already filtered by `hide_played`
    /// on the core.
    pub rows: Arc<[GuiListRowFrame]>,
    /// The optional loading or empty notice, painted while `rows` is empty.
    pub notice: Option<GuiListNoticeFrame>,
    /// The latest step the one Keyboard Router resolved over the strip: a bare
    /// `Left` or `Right` the pointer rested on the carousel for. `None` until
    /// the strip's first step. The strip applies each request it has not
    /// applied, and its offset stays the window's.
    pub step: Option<GuiSummaryStep>,
}

/// One carousel step request on the frame (see [`GuiSummaryFrame::step`]): the
/// request's ordinal and the direction it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiSummaryStep {
    /// The request's ordinal, rising by one per request: a strip applies a
    /// request whose ordinal it has not applied, so a repaint of the same
    /// request steps nothing and one request is never two steps.
    pub seq: u64,
    /// The direction: `true` steps forward, one card later — the `>` control's
    /// step and the bare `Right`; `false` steps back.
    pub forward: bool,
}

/// One tab of the panel's tab bar (design D3): the category the tab opens, the
/// count its label trails, and whether it is the active tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiSummaryTabFrame {
    /// The summary category the tab opens.
    pub tab: GuiSummaryTab,
    /// The tab's item count: the items the tab paints, so a Hidden played tab
    /// counts only the rows the panel shows.
    pub count: usize,
    /// Whether this tab is the active one. Exactly one tab of a frame sets it.
    pub active: bool,
}

/// The panel's presentation mode (design D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuiSummaryMode {
    /// The horizontal strip of media-shaped cards.
    #[default]
    Carousel,
    /// The vertical five-row list.
    List,
}

/// The card art shape the panel paints in Carousel mode (design D3), which
/// picks the card's target slot width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiSummaryArtShape {
    Portrait,
    Square,
    Landscape,
}

/// One summary category a destination offers as a tab (D4 of
/// `library-summary-panel`): Recent and Upcoming always paint, and Favourites
/// is absent while the destination holds no favourite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuiSummaryTab {
    /// The newest items, or the rolling-window items on Homevideos and
    /// Podcasts.
    Recent,
    /// The premieres Shows holds next, painted display-only.
    Upcoming,
    /// The destination's favourites, flat.
    Favourites,
}
