//! The feed-view `homevideos` destination's summary panel (change
//! `library-summary-panel` design D4): the `Recent` and non-empty `Favourites`
//! tabs as one [`GuiSummaryFrame`]. `Recent` holds every video of the
//! library's `All` list inside the destination's rolling window, newest first,
//! and `Favourites` the library's favourited videos in the same order. Every
//! row is a flat `Leaf` at depth zero, because the panel holds videos rather
//! than tree nodes.
//!
//! The tabs, their counts, the Hide played filter, the active tab, the pick,
//! and the window switch are the shared summary module's
//! ([`super::super::super::summary`]); this file mints the rows each tab hands
//! it, at the layout the panel's stored mode names so a card's read and its
//! in-flight fetch address one image cache key (design D5).
//!
//! The tab is `Recent` rather than the tree's old `Incoming` band (design D4),
//! and its cards keep that band's row prefix, so a pick saved before the band
//! moved still names its video (design D6).

use std::collections::HashMap;

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;
use mbv_ui_model::feed::{FeedHomeVideoState, FeedHomeVideoTarget, IncomingWindow};
use mbv_ui_model::feed_age::current_time_secs;
use mbv_ui_model::home_latest::emby_date_added_secs;

use crate::bridge::frame::list::{
    GuiChoiceKey, GuiListRowFrame, GuiRowKey, GuiRowSwitchFrame, GuiRowSwitchOptionFrame,
};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryTab};
use crate::gui_core::GuiDestinationKind;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::emby_feed::incoming_window;
use crate::gui_core::gui_library::launch::destinations::destination_identity;
use crate::gui_core::gui_library::list_layout::GuiListLayout;
use crate::gui_core::gui_library::list_sort::GuiListSort;
use crate::gui_core::gui_library::neutral_common::WINDOW_CHOICES;
use crate::gui_core::gui_library::request::GuiSectionRequest;
use crate::gui_core::gui_library::summary::{self, Category};

use super::super::neutral::item_row;
use super::super::root_folder_names;
use super::super::rows::{emby_row, programme_of};
use super::keys;
use super::rows::date_segment;

/// The accessible name of the `Recent` tab's rolling-window switch.
const WINDOW_SWITCH_LABEL: &str = "Recent window";

/// The feed-view destination's summary panel (design D4): `Recent` and, while
/// the library holds a favourite, `Favourites`. `None` while the destination
/// names no library, which presents no panel.
pub(super) fn frame(app: &App, gui: &GuiClientState, lib_idx: usize) -> Option<GuiSummaryFrame> {
    let identity = destination_identity(app, GuiDestinationKind::Library { lib_idx })?;
    let state = summary::state(gui, &identity);
    let layout = summary::row_layout(state);
    let window = incoming_window(app, gui, lib_idx);
    let feed = app.emby_library_feed_home_video(lib_idx);
    let programmes: HashMap<&str, &str> = root_folder_names(app, lib_idx).into_iter().collect();
    let mut tabs = vec![Category {
        tab: GuiSummaryTab::Recent,
        art_shape: GuiSummaryArtShape::Landscape,
        supports_hide_played: true,
        rows: recent_items(feed, window)
            .into_iter()
            .map(|item| card_row(app, layout, item, &programmes, keys::recent_video(&item.id)))
            .collect(),
    }];
    let favourites: Vec<GuiListRowFrame> = favourites_items(app, gui, lib_idx)
        .into_iter()
        .map(|item| {
            card_row(
                app,
                layout,
                item,
                &programmes,
                keys::favourites_video(&item.id),
            )
        })
        .collect();
    if !favourites.is_empty() {
        tabs.push(Category {
            tab: GuiSummaryTab::Favourites,
            art_shape: GuiSummaryArtShape::Landscape,
            supports_hide_played: true,
            rows: favourites,
        });
    }
    Some(summary::frame_with_window(
        summary::list_id("feed", lib_idx),
        state,
        tabs,
        pressed_card(gui, lib_idx),
        window_switch(window),
    ))
}

/// The card keys the panel's two tabs paint (design D4, D7): the videos the
/// destination's `Recent` window and its favourites store hold, which the tree's
/// pick and every act on a card resolve onto. A card key the panel paints no row
/// for names no video, exactly as a video row a folder band no longer lists
/// does.
pub(super) fn painted_keys(app: &App, gui: &GuiClientState, lib_idx: usize) -> Vec<String> {
    let window = incoming_window(app, gui, lib_idx);
    let feed = app.emby_library_feed_home_video(lib_idx);
    let mut keys: Vec<String> = recent_items(feed, window)
        .into_iter()
        .map(|item| keys::recent_video(&item.id))
        .collect();
    keys.extend(
        favourites_items(app, gui, lib_idx)
            .into_iter()
            .map(|item| keys::favourites_video(&item.id)),
    );
    keys
}

/// `Recent`'s videos (design D4): the library's `All` list narrowed to the
/// rolling window, newest first, and no undated video — an item with no
/// parseable `date_added` has no place on a timeline.
fn recent_items(state: Option<&FeedHomeVideoState>, window: IncomingWindow) -> Vec<&EmbyItem> {
    let now = current_time_secs();
    let items = state.and_then(|state| state.items_for(FeedHomeVideoTarget::All));
    newest_first(items.into_iter().flatten().filter(|item| {
        emby_date_added_secs(item).is_some_and(|added| window.is_within_window(now, added))
    }))
}

/// The `Favourites` tab's videos (design D4): the favourites store's landed
/// rows, and none while that store is absent or still fetching.
fn favourites_items<'a>(app: &App, gui: &'a GuiClientState, lib_idx: usize) -> Vec<&'a EmbyItem> {
    let Some(library_id) = app.emby_library_id(lib_idx) else {
        return Vec::new();
    };
    newest_first(
        gui.favourites
            .get(library_id)
            .into_iter()
            .flat_map(GuiSectionRequest::items),
    )
}

/// The videos newest first (design D2, D4): by `date_added` descending, an
/// undated video last, and the video's stable id the tie-break.
fn newest_first<'a>(items: impl IntoIterator<Item = &'a EmbyItem>) -> Vec<&'a EmbyItem> {
    let mut items: Vec<&EmbyItem> = items.into_iter().collect();
    GuiListSort::Newest.sort_by_added(&mut items);
    items
}

/// One panel card (design D4): the video's own row facts at the panel's
/// layout, with its date as the trail, its channel as the subtitle, and its key
/// the one the tab that paints it mints.
fn card_row(
    app: &App,
    layout: Option<GuiListLayout>,
    item: &EmbyItem,
    programmes: &HashMap<&str, &str>,
    key: String,
) -> GuiListRowFrame {
    let row = emby_row(app, layout, item, programme_of(item, programmes), None);
    let trailing = date_segment(row.date.clone());
    let mut frame = item_row(&row, &[]);
    frame.key = GuiRowKey::new(key);
    frame.cells.trailing = trailing;
    frame
}

/// `Recent`'s rolling-window switch (design D4): one option per window of the
/// shared vocabulary, the active one marked, each option's key the string the
/// panel's window act names.
fn window_switch(window: IncomingWindow) -> GuiRowSwitchFrame {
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

/// The card the user pressed (design D7), which the panel highlights while its
/// active tab paints that card and the folder tree ignores otherwise.
fn pressed_card(gui: &GuiClientState, lib_idx: usize) -> Option<GuiRowKey> {
    gui.emby_libs
        .get(&lib_idx)
        .and_then(|selection| {
            selection
                .picked_row
                .resolve(|row| keys::summary_video(row).is_some())
        })
        .map(|row| GuiRowKey::new(row.clone()))
}
