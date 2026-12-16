//! The feed-view `homevideos` library's tree projection (change
//! `homevideos-grouped-tree-view` design D1, D2, D3): one `Incoming` band
//! narrowed by a rolling window, one `Favourites` band, and one band for each
//! non-empty root folder, each band opening onto its newest-first video rows.
//!
//! The tree replaces the library's flat feed-group list: its list is
//! `GuiListShape::Tree`, its id `emby:{lib_idx}:tree` so its window state (the
//! open set, the scroll, the filter) is the tree's own, and its header offers
//! the filter field, the Service mark, and Refresh — no sort, no List layout,
//! and no column, because a band's rows carry their date as a trail and their
//! facts as a second line.
//!
//! The projection loads nothing. It reads the root folder listing and its
//! `folder_counts` (which the closed bands paint), the cached list of the one
//! open group, and the Favourites store, and it paints a load line only for a
//! list that is still coming: a target the tree no longer wants, and a target
//! whose fetch failed, paint none, so no band shows a load line that never ends.
//!
//! Until row 4.2 stores a branch-scoped row key, the pick is the video's stable
//! Service id: the tree resolves it onto the first row that carries that video,
//! which is the row the Hero describes.

mod keys;
mod rows;

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::Arc;

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;
use mbv_ui_model::feed::{FeedHomeVideoState, FeedHomeVideoTarget, IncomingWindow};
use mbv_ui_model::feed_age::current_time_secs;
use mbv_ui_model::home_latest::emby_date_added_secs;

use self::rows::{VideoBranch, band_row, spacer_row, video_key, video_row, window_switch};
use super::root_folder_names;
use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListId, GuiListNoticeFrame,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiRowKey, GuiRowSwitchFrame,
    GuiServiceMarkFrame,
};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::emby::emby_feed_wants_target_in_set;
use crate::gui_core::gui_library::emby_feed::{GuiEmbyFeedGroup, open_group};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, GuiListLayout, list_layout};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::gui_library::request::GuiSectionRequest;

/// The filter field's placeholder (design D2): the tree lists videos alone.
const FILTER_PLACEHOLDER: &str = "Filter videos";

/// The filter field's accessible label.
const FILTER_LABEL: &str = "Filter videos";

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
    /// The rows in paint order: each band followed by its own video rows.
    rows: Vec<GuiListRowFrame>,
    /// Whether a list the tree still wants has not landed yet.
    loading: bool,
    /// The picked video's row key.
    selected: Option<String>,
    /// The picked video's stable Service id, which the Hero describes.
    picked: Option<String>,
    /// The band the window opens one time: the user's open group.
    open_seed: Option<String>,
}

/// The feed-view library's section frames (design D1): its tree and the picked
/// video's Hero. The section's chrome is the Library's, not one destination's,
/// so the caller fills it.
pub(super) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> GuiLibrarySection {
    let mut tree = tree(&core.app, &core.gui, lib_idx);
    let picked = tree.picked.take();
    let hero = core.emby_hero_for(lib_idx, picked.as_deref());
    GuiLibrarySection {
        list: list_frame(lib_idx, tree, label),
        hero: hero.as_ref().map(super::neutral::emby_hero_frame),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
    }
}

/// The tree's neutral list frame (design D2): the bands and their video rows,
/// the header facts, and the one notice.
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
            placeholder: FILTER_PLACEHOLDER.to_owned(),
            label: FILTER_LABEL.to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
    }
}

/// The one notice the tree paints (design D5): the load line while a list the
/// tree still wants has not landed.
fn list_notice(loading: bool) -> Option<GuiListNoticeFrame> {
    notice(loading, false, false, &TEXTS)
}

/// The library's tree (design D2): `Incoming`, `Favourites`, the spacer, and
/// each non-empty root folder band, every band followed by its own video rows.
fn tree(app: &App, gui: &GuiClientState, lib_idx: usize) -> GuiEmbyFeedTree {
    let layout = list_layout(app, gui, GuiLayoutList::Library(lib_idx));
    let folders = root_folder_names(app, lib_idx);
    let programmes: HashMap<&str, &str> = folders.iter().copied().collect();
    let state = app.emby_library_feed_home_video(lib_idx);
    let window = gui
        .emby_feed_windows
        .get(&lib_idx)
        .copied()
        .unwrap_or_default();
    let mut built = Built::default();
    let incoming = incoming_items(state, window);
    built.push_band(
        keys::incoming(),
        "Incoming",
        &incoming,
        "video",
        Some(window_switch(window)),
    );
    built.push_videos(app, layout, &incoming, VideoBranch::Incoming, &programmes);
    let favourites = favourites_items(app, gui, lib_idx);
    built.push_band(
        keys::favourites(),
        "Favourites",
        &favourites,
        "favourite",
        None,
    );
    built.push_videos(
        app,
        layout,
        &favourites,
        VideoBranch::Favourites,
        &programmes,
    );
    built.push_folders(app, layout, state, &folders, &programmes);
    let Built { rows, videos } = built;
    let picked = gui
        .emby_libs
        .get(&lib_idx)
        .and_then(|selection| {
            selection
                .picked_row
                .resolve(|picked| videos.iter().any(|(_, item)| item == picked))
        })
        .cloned();
    let selected = picked
        .as_ref()
        .and_then(|picked| videos.iter().find(|(_, item)| item == picked))
        .map(|(key, _)| key.clone());
    GuiEmbyFeedTree {
        rows,
        loading: loading(app, gui, lib_idx),
        selected,
        picked,
        open_seed: open_group(gui, lib_idx).map(GuiEmbyFeedGroup::row_key),
    }
}

/// The rows one build has painted so far, with the `(row key, item id)` of each
/// video row in paint order, which the pick resolves onto.
#[derive(Default)]
struct Built {
    rows: Vec<GuiListRowFrame>,
    videos: Vec<(String, String)>,
}

impl Built {
    /// One band and its count.
    fn push_band(
        &mut self,
        key: String,
        title: &str,
        items: &[&EmbyItem],
        noun: &str,
        switch: Option<GuiRowSwitchFrame>,
    ) {
        self.rows
            .push(band_row(key, title, items.len(), noun, switch));
    }

    /// One band's video rows, each recorded for the pick.
    fn push_videos(
        &mut self,
        app: &App,
        layout: Option<GuiListLayout>,
        items: &[&EmbyItem],
        branch: VideoBranch<'_>,
        programmes: &HashMap<&str, &str>,
    ) {
        for item in items {
            self.videos
                .push((video_key(&branch, &item.id), item.id.clone()));
            self.rows
                .push(video_row(app, layout, item, branch, programmes));
        }
    }

    /// The spacer and one band per non-empty root folder, in the listing's
    /// order (design D2): a folder whose count is zero, or whose count has not
    /// landed, gets no band, so an empty folder never flashes.
    fn push_folders(
        &mut self,
        app: &App,
        layout: Option<GuiListLayout>,
        state: Option<&FeedHomeVideoState>,
        folders: &[(&str, &str)],
        programmes: &HashMap<&str, &str>,
    ) {
        let nonempty: Vec<(&str, &str, usize)> = folders
            .iter()
            .filter_map(|(id, name)| {
                let count = state.and_then(|state| state.folder_counts.get(*id))?;
                (*count > 0).then_some((*id, *name, *count))
            })
            .collect();
        if nonempty.is_empty() {
            return;
        }
        self.rows.push(spacer_row());
        for (id, name, count) in nonempty {
            let items = folder_items(state, id);
            self.rows
                .push(band_row(keys::folder(id), name, count, "video", None));
            self.push_videos(app, layout, &items, VideoBranch::Folder(id), programmes);
        }
    }
}

/// `Incoming`'s videos (design D3): the library's `All` list narrowed to the
/// rolling window, and no undated video — an item with no parseable
/// `date_added` has no place on a timeline.
fn incoming_items(state: Option<&FeedHomeVideoState>, window: IncomingWindow) -> Vec<&EmbyItem> {
    let now = current_time_secs();
    let items = state.and_then(|state| state.items_for(FeedHomeVideoTarget::All));
    newest_first(items.into_iter().flatten().filter(|item| {
        emby_date_added_secs(item).is_some_and(|added| window.is_within_window(now, added))
    }))
}

/// The library's favourites (design D2): the Favourites store's landed rows,
/// and none while that store is absent or still fetching.
fn favourites_items<'a>(app: &App, gui: &'a GuiClientState, lib_idx: usize) -> Vec<&'a EmbyItem> {
    let Some(library_id) = app.emby_library_id(lib_idx) else {
        return Vec::new();
    };
    let items = match gui.favourites.get(library_id) {
        Some(GuiSectionRequest::Landed(items)) => items.as_slice(),
        Some(GuiSectionRequest::Requesting) | None => &[],
    };
    newest_first(items)
}

/// One folder band's cached videos (design D2, D5): that folder's own list, and
/// none while it has not been fetched.
fn folder_items<'a>(state: Option<&'a FeedHomeVideoState>, folder_id: &str) -> Vec<&'a EmbyItem> {
    let items = state.and_then(|state| state.items_for(FeedHomeVideoTarget::Folder(folder_id)));
    newest_first(items.into_iter().flatten())
}

/// The rows newest first (design D2): by `date_added` descending, the video's
/// stable id the tie-break, and an undated video last — it dates to the epoch,
/// so it sorts as the oldest row instead of leading the list.
fn newest_first<'a>(items: impl IntoIterator<Item = &'a EmbyItem>) -> Vec<&'a EmbyItem> {
    let mut items: Vec<&EmbyItem> = items.into_iter().collect();
    items.sort_by_cached_key(|item| {
        (
            Reverse(emby_date_added_secs(item).unwrap_or(0)),
            item.id.clone(),
        )
    });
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
    let Some(target) = open_group(gui, lib_idx).and_then(GuiEmbyFeedGroup::target) else {
        return false;
    };
    let Some(state) = app.emby_library_feed_home_video(lib_idx) else {
        return false;
    };
    if state.items.contains_key(&target) {
        return false;
    }
    let failed = gui
        .emby_libs
        .get(&lib_idx)
        .and_then(|selection| selection.feed_claim.as_ref())
        .is_some_and(|claim| claim.failed.contains(&target));
    !failed && emby_feed_wants_target_in_set(app, gui, lib_idx, &target)
}

#[cfg(test)]
mod tests;
