//! The Library summary panel's one frame builder (change
//! `library-summary-panel` design D1, D4, D6): the tabs a destination offers,
//! the tab and mode and Hide played state its store holds, the shared Hide
//! played rule, and — for a `Recent` that covers a rolling window — its
//! `7d` / `14d` / `30d` switch, assembled into the neutral
//! [`GuiSummaryFrame`](crate::bridge::frame::summary::GuiSummaryFrame) the
//! window paints above the destination's main list or tree.
//!
//! Nothing here names a destination. A destination builds the rows of each tab
//! it offers — its own items, in its own order, with its own row art at
//! [`row_layout`] — and hands them over; this module reads the destination's
//! stored panel state, filters and counts each tab, and mints the frame. Emby
//! Shows is the first destination to paint one (design D4), and the other
//! eligible destinations build theirs from the same two entries.

use std::sync::Arc;

use mbv_ui_model::feed::IncomingWindow;

use crate::bridge::frame::list::{
    GuiChoiceKey, GuiHomeRowStateFrame, GuiListId, GuiListRowFrame, GuiRowKey, GuiRowSwitchFrame,
    GuiRowSwitchOptionFrame,
};
use crate::bridge::frame::summary::{
    GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryMode, GuiSummaryStep, GuiSummaryTab,
    GuiSummaryTabFrame,
};
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_config::TabIdentity;

use super::list_layout::{GuiListLayout, summary_row_layout};
use super::neutral_common::WINDOW_CHOICES;

/// The accessible name of a `Recent` tab's rolling-window switch (design D4).
const WINDOW_SWITCH_LABEL: &str = "Recent window";

/// The summary panel state one destination holds (design D6): the tab it
/// paints, the presentation mode its rows are laid out in, and whether Hide
/// played is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::gui_core::gui_library) struct State {
    /// The tab the destination stored, which its panel paints while it still
    /// offers it.
    pub tab: GuiSummaryTab,
    /// The panel's presentation mode, which its rows' row art is read at.
    pub mode: GuiSummaryMode,
    /// Whether the panel hides its played rows.
    pub hide_played: bool,
    /// The latest carousel step the one Keyboard Router resolved over the
    /// strip, `None` until the first. It names no destination on its own: a
    /// strip reads the request once and never steps on a request it has
    /// applied.
    pub step: Option<GuiSummaryStep>,
}

/// The panel state `destination` holds (design D6): every store keyed by the
/// destination's stable identity, so two libraries of one kind keep their own
/// panel and a destination the session does not present keeps what the launch
/// file saved.
pub(in crate::gui_core::gui_library) fn state(
    gui: &GuiClientState,
    destination: &TabIdentity,
) -> State {
    State {
        tab: gui.summary_tab(destination),
        mode: gui.summary_mode(destination),
        hide_played: gui.summary_hide_played(destination),
        step: gui.summary_carousel_step(),
    }
}

/// The List layout the panel's rows read their row art at (design D5): the
/// same size class the panel's own in-view fetches take for the destination's
/// mode, so a card's read and its fetch address one image cache key.
pub(in crate::gui_core::gui_library) const fn row_layout(state: State) -> Option<GuiListLayout> {
    summary_row_layout(state.mode)
}

/// One summary category a destination offers as a tab (design D4): the
/// category, the rows it holds before Hide played, the card art shape its
/// carousel paints, and whether it offers the Hide played toggle.
pub(in crate::gui_core::gui_library) struct Category {
    /// The summary category the tab opens.
    pub tab: GuiSummaryTab,
    /// The card art shape the panel paints while this tab is the active one.
    pub art_shape: GuiSummaryArtShape,
    /// Whether the tab offers Hide played. A tab whose items hold no played
    /// state — the Shows premieres — offers none.
    pub supports_hide_played: bool,
    /// The tab's items in paint order, before the Hide played filter.
    pub rows: Vec<GuiListRowFrame>,
}

/// The tabs a plain library's panel offers (design D4), from its row sources:
/// `Recent` always, and `Favourites` only while the library holds one. The
/// counts, the tab order, and the active tab are [`build`]'s, so a destination
/// whose panel offers exactly these two hands over its rows and nothing else.
pub(in crate::gui_core::gui_library) fn recent_and_favourites(
    art_shape: GuiSummaryArtShape,
    recent: Vec<GuiListRowFrame>,
    favourites: Vec<GuiListRowFrame>,
) -> Vec<Category> {
    let mut tabs = vec![Category {
        tab: GuiSummaryTab::Recent,
        art_shape,
        supports_hide_played: true,
        rows: recent,
    }];
    if !favourites.is_empty() {
        tabs.push(Category {
            tab: GuiSummaryTab::Favourites,
            art_shape,
            supports_hide_played: true,
            rows: favourites,
        });
    }
    tabs
}

/// The panel `id` names (design D1): its tabs in paint order with their counts,
/// the destination's stored mode, the active tab's Hide played state, art
/// shape, and pick, and the active tab's rows.
///
/// `pick` is the destination's picked row key. The panel carries it while the
/// active tab paints that row, so a pick the main list or another tab holds
/// highlights nothing here (design D7).
///
/// The panel paints no rolling-window switch and no loading or empty line of
/// its own: a destination whose `Recent` covers a rolling window brings the
/// switch with [`frame_with_window`], and a destination's own loading paints in
/// its main list.
pub(in crate::gui_core::gui_library) fn frame(
    id: GuiListId,
    state: State,
    tabs: Vec<Category>,
    pick: Option<GuiRowKey>,
) -> GuiSummaryFrame {
    build(id, state, tabs, pick, None)
}

/// The panel `id` names, painting `window` as its `Recent` tab's rolling-window
/// switch (design D4): Homevideos' and Podcasts' `Recent` covers a rolling
/// window, so their panel carries the `7d` / `14d` / `30d` switch, and every
/// other tab paints none.
pub(in crate::gui_core::gui_library) fn frame_with_window(
    id: GuiListId,
    state: State,
    tabs: Vec<Category>,
    pick: Option<GuiRowKey>,
    window: GuiRowSwitchFrame,
) -> GuiSummaryFrame {
    build(id, state, tabs, pick, Some(window))
}

/// The one panel build (design D1, D4): the shared Hide played filter, the
/// active tab, its counts, its art shape, its pick, and its own control row.
fn build(
    id: GuiListId,
    state: State,
    tabs: Vec<Category>,
    pick: Option<GuiRowKey>,
    window: Option<GuiRowSwitchFrame>,
) -> GuiSummaryFrame {
    let mut tabs: Vec<Category> = tabs
        .into_iter()
        .map(|mut tab| {
            if tab.supports_hide_played && state.hide_played {
                tab.rows.retain(|row| !is_played(row));
            }
            tab
        })
        .collect();
    // A destination paints the tab it stored while it still offers it, and
    // Recent otherwise: every panel offers Recent, and the stored Favourites
    // tab is gone while the destination holds no favourite (design D4).
    let active = tabs
        .iter()
        .position(|tab| tab.tab == state.tab)
        .or_else(|| tabs.iter().position(|tab| tab.tab == GuiSummaryTab::Recent))
        .unwrap_or(0);
    let tab_frames = tabs
        .iter()
        .enumerate()
        .map(|(position, tab)| GuiSummaryTabFrame {
            tab: tab.tab,
            count: tab.rows.len(),
            active: position == active,
        })
        .collect();
    let active_tab = &tabs[active];
    let hide_played = active_tab.supports_hide_played.then_some(state.hide_played);
    let art_shape = active_tab.art_shape;
    // Only `Recent` carries a rolling-window switch (design D4).
    let window_switch = window.filter(|_| active_tab.tab == GuiSummaryTab::Recent);
    let rows: Arc<[GuiListRowFrame]> = Arc::from(std::mem::take(&mut tabs[active].rows));
    let selected = pick.filter(|key| rows.iter().any(|row| row.key == *key));
    GuiSummaryFrame {
        id,
        tabs: tab_frames,
        mode: state.mode,
        hide_played,
        window_switch,
        art_shape,
        selected,
        rows,
        notice: None,
        step: state.step,
    }
}

/// The panel's stable list id (design D1): `destination`'s noun and the
/// library position, distinct from the main list's id so the window's scroll,
/// width, and drag state never collide.
pub(in crate::gui_core::gui_library) fn list_id(destination: &str, lib_idx: usize) -> GuiListId {
    GuiListId::new(format!("summary:{destination}:{lib_idx}"))
}

/// A `Recent` tab's rolling-window switch (design D4): one option per window of
/// the shared vocabulary, the active one marked, each option's key the string a
/// window act names. Homevideos and Podcasts paint the one switch through
/// [`frame_with_window`], so both read this one builder.
pub(in crate::gui_core::gui_library) fn window_switch(window: IncomingWindow) -> GuiRowSwitchFrame {
    GuiRowSwitchFrame {
        label: WINDOW_SWITCH_LABEL.to_owned(),
        options: WINDOW_CHOICES
            .iter()
            .map(|(key, choice)| GuiRowSwitchOptionFrame {
                key: GuiChoiceKey::new(*key),
                label: (*key).to_owned(),
                active: *choice == window,
            })
            .collect(),
    }
}

/// The shared Hide played rule (design D4): a row is played when its mark is
/// the frame's `Played` state, so a resume in progress stays visible.
fn is_played(row: &GuiListRowFrame) -> bool {
    row.play == Some(GuiHomeRowStateFrame::Played)
}

#[cfg(test)]
mod tests;
