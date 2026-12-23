//! The feed-view `homevideos` library's tree projection (change
//! `homevideos-grouped-tree-view` design D1, D2, D3; change
//! `library-summary-panel` design D4): one band for each non-empty root folder,
//! each band opening onto its newest-first video rows, above it the summary
//! panel's categories.
//!
//! The tree replaces the library's flat feed-group list: its list is
//! `GuiListShape::Tree`, its id `emby:{lib_idx}:tree` so its window state (the
//! open set, the scroll, the filter) is the tree's own, and its header offers
//! the filter field, the Service mark, and Refresh — no sort, no List layout,
//! and no column, because a band's rows carry their date as a trail and their
//! facts as a second line.
//!
//! The projection loads nothing. It reads the root folder listing and its
//! `folder_counts` (which the closed bands paint) and the cached list of the
//! one open group, and it paints a load line only for a list that is still
//! coming: a target the tree no longer wants, and a target whose fetch failed,
//! paint none, so no band shows a load line that never ends.
//!
//! The pick is the row key the user pressed (design D2), so a video listed
//! under a folder band and on a summary card keeps the exact row that was
//! pressed, and the Hero describes the video that key names. The tree resolves
//! the stored pick against the video rows it paints, so a row a folder no
//! longer lists — and a summary card's, which the panel paints rather than the
//! tree — hides the tree's own highlight without clearing the pick (design D7).
//!
//! The resolver is [`resolve`]'s, one module down (design D4, D5): the band a
//! user opens, and the row a press, a menu, a hover control, or the Hero names
//! — under a folder band or on the summary panel's cards.

pub(in crate::gui_core::gui_library) mod keys;
pub(super) mod resolve;
mod rows;
mod summary;

use std::sync::Arc;

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;
use mbv_ui_model::feed::{FeedHomeVideoState, FeedHomeVideoTarget};

use self::rows::{band_row, video_key, video_row};
use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListId, GuiListNoticeFrame,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiRowKey, GuiServiceMarkFrame,
};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::emby::{
    emby_feed_wants_target_in_set, feed_target_failed, set_emby_pick,
};
use crate::gui_core::gui_library::emby_feed::{GuiEmbyFeedGroup, open_group};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, GuiListLayout, list_layout};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::list_sort::GuiListSort;
use crate::gui_core::gui_library::log_stale_library_item;
use crate::gui_core::gui_library::neutral_common::heading_mark;

/// The filter field's placeholder and accessible label (design D2): the tree
/// lists videos alone.
const FILTER_TEXT: &str = "Filter videos";

/// The word the list paints while the root listing has not landed.
const LOADING_TEXT: &str = "Loading…";

/// The words the tree paints: the load line alone. The projection carries no
/// failure and no empty fact — a failed group paints no row rather than a line,
/// and a tree always paints its bands — so the other two never paint.
const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: "",
    empty: "",
};

/// One feed-view library's tree, as its section frame carries it (design D1,
/// D2): the rows in paint order, the load line's one fact, the pick, and the
/// band the window opens one time.
struct GuiEmbyFeedTree {
    /// The rows in paint order: each folder band followed by its own video
    /// rows.
    rows: Vec<GuiListRowFrame>,
    /// Every video row's branch-scoped key and the video it names, in paint
    /// order: the rows the tree's own highlight resolves against, and the order
    /// the Hero's neighbour warm reads.
    videos: Vec<(String, String)>,
    /// The row keys the summary panel's cards paint (design D4, D7): the rows
    /// the destination paints above the tree, whose acts name their videos.
    cards: Vec<String>,
    /// Whether a list the tree still wants has not landed yet.
    loading: bool,
    /// The picked video's row key while the tree paints that row: the stored
    /// pick, narrowed to the folder bands' rows, so a summary card's pick marks
    /// the panel alone (design D7).
    selected: Option<String>,
    /// The picked video's stable Service id, which the Hero describes: the
    /// pressed row under a folder band or on a summary card.
    picked: Option<String>,
    /// The band the window opens one time: the user's open group.
    open_seed: Option<String>,
}

impl GuiEmbyFeedTree {
    /// The stable Service id of the video the row `key` names (design D4, D7):
    /// a row under one of the tree's folder bands, or one of the summary
    /// panel's cards, and `None` for a key that names no video either paints.
    fn video_id<'a>(&'a self, key: &'a str) -> Option<&'a str> {
        painted_video(&self.videos, &self.cards, key)
    }

    /// The picked video's stable Service id, which the Hero describes.
    fn picked(&self) -> Option<&str> {
        self.picked.as_deref()
    }
}

/// The feed-view library's section frames (design D1): its tree, the summary
/// panel above it, and the picked video's Hero. The section's chrome is the
/// Library's, not one destination's, so the caller fills it.
pub(super) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> GuiLibrarySection {
    let tree = tree(&core.app, &core.gui, lib_idx);
    let picked = tree.picked();
    if let Some(picked) = picked {
        warm_hero_neighbours(core, lib_idx, &tree.videos, picked);
    }
    let hero = core.emby_hero_for(lib_idx, picked);
    let summary = summary::frame(&core.app, &core.gui, lib_idx);
    GuiLibrarySection {
        list: list_frame(lib_idx, tree, label),
        hero: hero.as_ref().map(super::neutral::emby_hero_frame),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        summary,
        reveal_panel: 0,
        searchable_services: Vec::new(),
        search_reset_epoch: 0,
        find_clear_filter_id: 0,
        rail_pins: Vec::new(),
    }
}

/// Warm the Hero artwork of the videos neighbouring the picked one in the
/// tree's paint order, through the shared navigation-idle gate (design D2): the
/// flat feed list's own rule, read over the rows this tree paints instead of a
/// separate list. The pick's own art is the Hero's fetch, so no warm repeats it,
/// and a summary card's pick warms nothing here: the panel reports its own rows
/// in view.
fn warm_hero_neighbours(
    core: &mut GuiCore,
    lib_idx: usize,
    videos: &[(String, String)],
    picked: &str,
) {
    let ids: Vec<&str> = videos.iter().map(|(_, item_id)| item_id.as_str()).collect();
    let Some(picked_index) = ids.iter().position(|item_id| *item_id == picked) else {
        return;
    };
    let gui = &core.gui;
    super::super::artwork::warm_hero_neighbours(&mut core.app, &ids, picked_index, |app, id| {
        super::emby_hero_source(app, gui, lib_idx, id)
    });
}

/// Store the pick a press on one of the destination's video rows names (design
/// D2, D7): the row key, which the tree maps back to the video it names, so a
/// video listed under two places keeps the row that was pressed. A key the
/// destination paints no video row for — a folder band, a key a repaint dropped
/// — is stale and changes nothing.
pub(in crate::gui_core::gui_library) fn select_row(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    row: &str,
) {
    if tree(app, gui, lib_idx).video_id(row).is_none() {
        log_stale_library_item("embySelect", row);
        return;
    }
    set_emby_pick(app, gui, lib_idx, row);
}

/// The tree's neutral list frame (design D2): the folder bands and their video
/// rows, the header facts, and the one notice.
fn list_frame(lib_idx: usize, tree: GuiEmbyFeedTree, label: Option<&str>) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new(format!("emby:{lib_idx}:tree")),
        shape: GuiListShape::Tree,
        selected: tree.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(label)),
        rows: Arc::from(tree.rows),
        letters: None,
        notice: list_notice(tree.loading),
        open_seed: tree.open_seed.as_deref().map(GuiRowKey::new),
        reveal: None,
    }
}

/// The list header's facts (design D2): the Emby mark, the `/` filter field,
/// and Refresh. The tree offers no sort, no List layout, and no column.
fn list_header(label: Option<&str>) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Emby, label),
        sort: None,
        layout: None,
        columns: Vec::new(),
        choices: Vec::new(),
        filter: Some(GuiListFilterFrame {
            placeholder: FILTER_TEXT.to_owned(),
            label: FILTER_TEXT.to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        view_switch: None,
    }
}

/// The one notice the tree paints (design D5): the load line while a list the
/// tree still wants has not landed.
fn list_notice(loading: bool) -> Option<GuiListNoticeFrame> {
    notice(loading, false, false, &TEXTS)
}

/// The library's tree (design D2, D4): one band per non-empty root folder, each
/// followed by its own video rows. The summary panel paints the library's
/// recent and favourite videos above it.
fn tree(app: &App, gui: &GuiClientState, lib_idx: usize) -> GuiEmbyFeedTree {
    let layout = list_layout(app, gui, GuiLayoutList::Library(lib_idx));
    let state = app.emby_library_feed_home_video(lib_idx);
    let mut built = Built::default();
    built.push_folders(app, layout, state, lib_idx);
    let Built { rows, videos } = built;
    let cards = summary::painted_keys(app, gui, lib_idx);
    // The stored pick is a row key the user pressed (design D2), so the tree's
    // own highlight resolves only while a folder band still paints that row: a
    // summary card's key marks the panel instead (design D7), and the Hero
    // follows either place while the destination still paints the row.
    let stored = gui.emby_libs.get(&lib_idx).and_then(|selection| {
        selection
            .picked_row
            .resolve(|row| painted_video(&videos, &cards, row).is_some())
    });
    let picked = stored
        .and_then(|row| painted_video(&videos, &cards, row))
        .map(str::to_owned);
    let selected = stored
        .filter(|row| videos.iter().any(|(key, _)| key == *row))
        .cloned();
    GuiEmbyFeedTree {
        rows,
        videos,
        cards,
        loading: loading(app, gui, lib_idx),
        selected,
        picked,
        open_seed: open_group(gui, lib_idx).map(GuiEmbyFeedGroup::row_key),
    }
}

/// The video the row `key` names while the destination paints it (design D2,
/// D7): a row under one of the tree's folder bands, or one of the summary
/// panel's cards. A key neither place paints — a folder band, a card the window
/// or the favourites store dropped — names no video.
fn painted_video<'a>(
    videos: &'a [(String, String)],
    cards: &'a [String],
    key: &'a str,
) -> Option<&'a str> {
    videos
        .iter()
        .find(|(row, _)| row == key)
        .map(|(_, item_id)| item_id.as_str())
        .or_else(|| {
            cards
                .iter()
                .any(|card| card == key)
                .then(|| keys::summary_video(key))
                .flatten()
        })
}

/// The rows one build has painted so far, with the `(row key, item id)` of each
/// video row in paint order, which the pick resolves onto.
#[derive(Default)]
struct Built {
    rows: Vec<GuiListRowFrame>,
    videos: Vec<(String, String)>,
}

impl Built {
    /// One band per non-empty root folder, in the listing's order (design D2):
    /// a folder whose count is zero, or whose count has not landed, gets no
    /// band, so an empty folder never flashes.
    fn push_folders(
        &mut self,
        app: &App,
        layout: Option<GuiListLayout>,
        state: Option<&FeedHomeVideoState>,
        lib_idx: usize,
    ) {
        let folders: Vec<&EmbyItem> = app.counted_folder_iter(lib_idx).collect();
        for folder in folders {
            let id = folder.id.as_str();
            let count = state
                .and_then(|state| state.folder_counts.get(id))
                .copied()
                .unwrap_or_default();
            self.rows.push(band_row(
                GuiEmbyFeedGroup::Folder(id.to_owned()).row_key(),
                &folder.name,
                count,
                "video",
            ));
            for item in folder_items(state, id) {
                self.videos.push((video_key(id, &item.id), item.id.clone()));
                self.rows.push(video_row(app, layout, item, id));
            }
        }
    }
}

/// One folder band's cached videos (design D2, D5): that folder's own list, and
/// none while it has not been fetched.
fn folder_items<'a>(state: Option<&'a FeedHomeVideoState>, folder_id: &str) -> Vec<&'a EmbyItem> {
    let items = state.and_then(|state| state.items_for(FeedHomeVideoTarget::Folder(folder_id)));
    newest_first(items.into_iter().flatten())
}

/// The rows newest first (design D2): by `date_added` descending, an undated
/// video last, and the video's stable id the tie-break.
fn newest_first<'a>(items: impl IntoIterator<Item = &'a EmbyItem>) -> Vec<&'a EmbyItem> {
    let mut items: Vec<&EmbyItem> = items.into_iter().collect();
    GuiListSort::Newest.sort_by_added(&mut items);
    items
}

/// Whether the tree still paints a load line (design D5): the root listing has
/// not landed, or the open group's own list has not.
fn loading(app: &App, gui: &GuiClientState, lib_idx: usize) -> bool {
    super::emby_root_loading(app, lib_idx) || open_group_landing(app, gui, lib_idx)
}

/// Whether the open group's own list has not landed yet (design D5): nothing is
/// coming for a list the tree no longer wants, and nothing is coming for a list
/// whose fetch failed, so neither paints a load line that would never end.
fn open_group_landing(app: &App, gui: &GuiClientState, lib_idx: usize) -> bool {
    let Some(target) = open_group(gui, lib_idx).map(GuiEmbyFeedGroup::target) else {
        return false;
    };
    let Some(state) = app.emby_library_feed_home_video(lib_idx) else {
        return false;
    };
    if state.items.contains_key(&target) {
        return false;
    }
    !feed_target_failed(gui, lib_idx, &target)
        && emby_feed_wants_target_in_set(app, gui, lib_idx, &target)
}

#[cfg(test)]
mod tests;
