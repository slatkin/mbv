//! The plain Emby library's summary panel (change `library-summary-panel`
//! design D4): the `Recent` and non-empty `Favourites` tabs as one
//! [`GuiSummaryFrame`]. `Recent` holds the library's newest dated items — the
//! whole library on a plain destination, the checked members' union on an
//! aggregate — and `Favourites` the library's favourites, collections first in
//! Title order and then the media items in Title order. Every row is a flat
//! `Leaf` at depth zero, because the panel holds items rather than tree nodes.
//!
//! The tabs, their counts, the Hide played filter, the active tab, and the pick
//! are the shared summary module's ([`super::super::summary`]); this file mints
//! the rows each tab hands it, at the layout the panel's stored mode names so a
//! card's read and its in-flight fetch address one image cache key (design D5).
//!
//! A card's key is branch-scoped — the tab that paints it, then the item's
//! stable Service id — so the flat list's own row for the same item is another
//! row, and only the surface the user pressed carries the highlight (design D7).

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;
use mbv_ui_model::home_latest::emby_date_added_secs;

use crate::bridge::frame::list::{GuiListRowFrame, GuiRowKey};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryTab};
use crate::gui_core::GuiCore;
use crate::gui_core::GuiDestinationKind;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::launch::destinations::destination_identity;
use crate::gui_core::gui_library::list_layout::GuiListLayout;
use crate::gui_core::gui_library::list_sort::GuiListSort;
use crate::gui_core::gui_library::summary::{self, Category};

use super::neutral::{PLAIN_COLUMNS, item_row};
use super::rows::plain_row;

/// The prefix a `Recent` card's key carries.
const RECENT_PREFIX: &str = "emby-recent:";

/// The prefix a `Favourites` card's key carries.
const FAVOURITE_PREFIX: &str = "emby-fav:";

/// How many items the `Recent` tab holds at most: the newest dated ones.
const RECENT_LIMIT: usize = 20;

/// The plain Emby library's summary panel (design D4): `Recent` and, while the
/// library holds a favourite, `Favourites`. `None` while the destination names
/// no library, which presents no panel.
pub(in crate::gui_core::gui_library) fn frame(
    core: &GuiCore,
    lib_idx: usize,
) -> Option<GuiSummaryFrame> {
    let identity = destination_identity(&core.app, GuiDestinationKind::Library { lib_idx })?;
    let state = summary::state(&core.gui, &identity);
    let layout = summary::row_layout(state);
    let mut tabs = vec![Category {
        tab: GuiSummaryTab::Recent,
        art_shape: GuiSummaryArtShape::Landscape,
        supports_hide_played: true,
        rows: recent_items(&library_items(&core.app, &core.gui, lib_idx))
            .into_iter()
            .map(|item| card_row(&core.app, layout, recent_row_id(&item.id), item))
            .collect(),
    }];
    let favourites: Vec<GuiListRowFrame> = favourite_items(&core.app, &core.gui, lib_idx)
        .into_iter()
        .map(|item| card_row(&core.app, layout, favourite_row_id(&item.id), item))
        .collect();
    if !favourites.is_empty() {
        tabs.push(Category {
            tab: GuiSummaryTab::Favourites,
            art_shape: GuiSummaryArtShape::Landscape,
            supports_hide_played: true,
            rows: favourites,
        });
    }
    Some(summary::frame(
        summary::list_id("emby", lib_idx),
        state,
        tabs,
        pressed_card(&core.gui, lib_idx),
    ))
}

/// Whether `lib_idx`'s destination paints the panel's `Favourites` tab (design
/// D4): a plain Emby library's flat list, which lists the library's favourites
/// store. A feed-view tree paints its own favourites list, and a Movies library's
/// panel reads its catalog instead.
pub(in crate::gui_core::gui_library) fn panel_offers_favourites(app: &App, lib_idx: usize) -> bool {
    super::super::emby::emby_library(app, lib_idx)
        && !app.is_feed_home_video_library(lib_idx)
        && !super::super::movies_projection::is_movies_library(app, lib_idx)
}

/// The `Recent` tab's items (design D4): the newest dated items, up to
/// [`RECENT_LIMIT`] of them, newest first, with undated items excluded and the
/// item id the tie-break. The Movies destination orders its catalog's `Recent`
/// tab the same way, so the one rule lives here.
pub(in crate::gui_core::gui_library) fn recent_items<'a>(
    items: &[&'a EmbyItem],
) -> Vec<&'a EmbyItem> {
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

/// The card the user pressed (design D7), which the panel highlights while its
/// active tab paints that card and the flat list ignores otherwise.
pub(in crate::gui_core::gui_library) fn pressed_card(
    gui: &GuiClientState,
    lib_idx: usize,
) -> Option<GuiRowKey> {
    gui.emby_libs
        .get(&lib_idx)
        .and_then(|selection| selection.picked_band.clone())
        .map(GuiRowKey::new)
}

/// The library's items the `Recent` tab orders (design D4): the plain
/// destination's root-list store, or the checked members' union on an
/// aggregate.
fn library_items<'a>(app: &App, gui: &'a GuiClientState, lib_idx: usize) -> Vec<&'a EmbyItem> {
    if super::super::emby_aggregate::is_member_aggregate(app, lib_idx) {
        return super::super::emby_aggregate::root_union(app, gui, lib_idx).items;
    }
    super::super::emby::stored_emby_root_items(gui, lib_idx).collect()
}

/// The `Favourites` tab's items (design D4): the library's landed favourites in
/// the list's own order, and none while that store is absent or still fetching.
fn favourite_items<'a>(app: &App, gui: &'a GuiClientState, lib_idx: usize) -> Vec<&'a EmbyItem> {
    app.emby_library_id(lib_idx)
        .map(|library_id| super::super::favourites::ordered_favourites(gui, library_id))
        .unwrap_or_default()
}

/// One panel card (design D4): the flat list's own row facts at the panel's
/// layout, with its key the one the tab that paints it mints.
fn card_row(
    app: &App,
    layout: Option<GuiListLayout>,
    key: String,
    item: &EmbyItem,
) -> GuiListRowFrame {
    let mut frame = item_row(&plain_row(app, layout, item, None), &PLAIN_COLUMNS);
    frame.key = GuiRowKey::new(key);
    frame
}

/// The row key of one item on the panel's `Recent` card.
fn recent_row_id(item_id: &str) -> String {
    format!("{RECENT_PREFIX}{item_id}")
}

/// The row key of one item on the panel's `Favourites` card.
fn favourite_row_id(item_id: &str) -> String {
    format!("{FAVOURITE_PREFIX}{item_id}")
}

/// The item a summary panel card's key names, `None` for every other row key:
/// the bridge that keeps the Hero pick stable across the panel and the flat
/// list, and that lets a card's press, menu, hover control, and in-view report
/// name the item the panel paints.
#[must_use]
pub(in crate::gui_core::gui_library) fn item_id(row: &str) -> Option<&str> {
    row.strip_prefix(RECENT_PREFIX)
        .or_else(|| row.strip_prefix(FAVOURITE_PREFIX))
}
