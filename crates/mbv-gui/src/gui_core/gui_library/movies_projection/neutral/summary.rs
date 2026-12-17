//! The Movies destination's summary panel (change `library-summary-panel`
//! design D4): the Recent and non-empty Favourites tabs as one
//! [`GuiSummaryFrame`]. Recent holds the newest dated movies of the library's
//! catalog, and Favourites the favourited movies in the catalog's Title order.
//! Every row is a flat `Leaf` at depth zero, because the panel holds movies
//! rather than tree nodes.
//!
//! The destination paints the panel in both its modes — the grouped tree and
//! the flat list — so switching the view switch keeps the panel, its active
//! tab, and its pick.
//!
//! The tabs, their counts, the Hide played filter, the active tab, and the pick
//! are the shared summary module's ([`super::super::super::summary`]); this file
//! mints the rows each tab hands it, at the layout the panel's stored mode names
//! so a card's read and its in-flight fetch address one image cache key (design
//! D5).

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;
use mbv_ui_model::home_latest::emby_date_added_secs;

use crate::bridge::frame::list::{GuiListRowFrame, GuiRowKey};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryTab};
use crate::gui_core::GuiCore;
use crate::gui_core::GuiDestinationKind;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::emby_projection::neutral::{PLAIN_COLUMNS, item_row};
use crate::gui_core::gui_library::emby_projection::rows::plain_row;
use crate::gui_core::gui_library::launch::destinations::destination_identity;
use crate::gui_core::gui_library::list_layout::GuiListLayout;
use crate::gui_core::gui_library::list_sort::GuiListSort;
use crate::gui_core::gui_library::summary::{self, Category};

use super::super::keys::{favourite_row_id, recent_row_id};
use super::super::movie_catalog;

/// How many movies the Recent tab holds at most: the newest dated ones.
const RECENT_LIMIT: usize = 20;

/// The Movies summary panel (design D4): Recent and, while the library holds
/// one, Favourites. `None` while the destination names no library, which
/// presents no panel. The grouped tree and the flat list both attach this one
/// frame, so a mode switch paints the same panel state.
pub(in crate::gui_core::gui_library) fn frame(
    core: &GuiCore,
    lib_idx: usize,
) -> Option<GuiSummaryFrame> {
    let identity = destination_identity(&core.app, GuiDestinationKind::Library { lib_idx })?;
    let state = summary::state(&core.gui, &identity);
    let layout = summary::row_layout(state);
    let catalog = movie_catalog(&core.app, &core.gui, lib_idx);
    let mut tabs = vec![Category {
        tab: GuiSummaryTab::Recent,
        art_shape: GuiSummaryArtShape::Portrait,
        supports_hide_played: true,
        rows: recent_items(&catalog.items)
            .into_iter()
            .map(|item| movie_row(&core.app, layout, recent_row_id(&item.id), item))
            .collect(),
    }];
    let favourites: Vec<GuiListRowFrame> = catalog
        .items
        .iter()
        .copied()
        .filter(|item| item.is_favorite)
        .map(|item| movie_row(&core.app, layout, favourite_row_id(&item.id), item))
        .collect();
    if !favourites.is_empty() {
        tabs.push(Category {
            tab: GuiSummaryTab::Favourites,
            art_shape: GuiSummaryArtShape::Portrait,
            supports_hide_played: true,
            rows: favourites,
        });
    }
    Some(summary::frame(
        summary::list_id("movies", lib_idx),
        state,
        tabs,
        pressed_band(&core.gui, lib_idx),
    ))
}

/// The Recent tab's items (design D4): the library's newest dated movies, up to
/// [`RECENT_LIMIT`] of them, newest first, with undated movies excluded and the
/// item id as the tie-break.
fn recent_items<'a>(items: &[&'a EmbyItem]) -> Vec<&'a EmbyItem> {
    let mut dated: Vec<(u64, &EmbyItem)> = items
        .iter()
        .filter_map(|item| emby_date_added_secs(item).map(|added| (added, *item)))
        .collect();
    dated.sort_by(|(a, left), (b, right)| {
        GuiListSort::Newest
            .compare_date(Some(*a), Some(*b))
            .then_with(|| left.id.cmp(&right.id))
    });
    dated.truncate(RECENT_LIMIT);
    dated.into_iter().map(|(_, item)| item).collect()
}

/// One movie card of the panel (design D4): the flat movie row's own content,
/// with its art read at the panel's layout and its key scoped to the tab that
/// paints it. It selects into the movie's Hero and plays as the tree's row does.
fn movie_row(
    app: &App,
    layout: Option<GuiListLayout>,
    key: String,
    item: &EmbyItem,
) -> GuiListRowFrame {
    let mut frame = item_row(&plain_row(app, layout, item, None), &PLAIN_COLUMNS);
    frame.key = GuiRowKey::new(key);
    frame
}

/// The row the user pressed in the panel or the tree (design D7), which the
/// panel highlights while its active tab paints that row and the tree ignores
/// otherwise.
fn pressed_band(gui: &GuiClientState, lib_idx: usize) -> Option<GuiRowKey> {
    gui.emby_libs
        .get(&lib_idx)
        .and_then(|selection| selection.picked_band.as_deref())
        .map(GuiRowKey::new)
}
