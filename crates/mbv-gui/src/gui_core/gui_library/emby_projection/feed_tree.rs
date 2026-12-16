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
//! The pick is the branch-scoped row key of the row the user pressed (design
//! D2), so a video listed under both `Incoming` and its folder keeps the exact
//! row that was pressed, and the Hero describes the video that key names. The
//! tree resolves the stored pick against the rows it paints, so a row a band or
//! a window no longer lists hides the Hero without clearing the pick.
//!
//! The resolver is [`resolve`]'s, one module down (design D4, D5): the band a
//! user opens, the window a switch selects, and the row a press, a menu, a hover
//! control, or the Hero names.

mod keys;
pub(super) mod resolve;
mod rows;

use std::collections::HashMap;
use std::sync::Arc;

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;
use mbv_ui_model::feed::{FeedHomeVideoState, FeedHomeVideoTarget, IncomingWindow};
use mbv_ui_model::feed_age::current_time_secs;
use mbv_ui_model::home_latest::emby_date_added_secs;

use self::rows::{VideoBranch, band_row, video_key, video_row, window_switch};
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
use crate::gui_core::gui_library::list_sort::GuiListSort;
use crate::gui_core::gui_library::log_stale_library_item;
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::gui_library::neutral_common::spacer_row;
use crate::gui_core::gui_library::request::GuiSectionRequest;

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
    /// The rows in paint order: each band followed by its own video rows.
    rows: Vec<GuiListRowFrame>,
    /// Every video row's branch-scoped key and the video it names, in paint
    /// order: the rows the pick resolves against, and the order the Hero's
    /// neighbour warm reads.
    pub(super) videos: Vec<(String, String)>,
    /// Whether a list the tree still wants has not landed yet.
    loading: bool,
    /// The picked video's row key: the stored pick, while the tree still
    /// paints the row it names.
    pub(super) selected: Option<String>,
    /// The band the window opens one time: the user's open group.
    open_seed: Option<String>,
}

impl GuiEmbyFeedTree {
    /// The picked video's stable Service id, which the Hero describes.
    fn picked(&self) -> Option<&str> {
        let selected = self.selected.as_ref()?;
        self.videos
            .iter()
            .find(|(key, _)| key == selected)
            .map(|(_, item_id)| item_id.as_str())
    }
}

/// The feed-view library's section frames (design D1): its tree and the picked
/// video's Hero. The section's chrome is the Library's, not one destination's,
/// so the caller fills it.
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
    GuiLibrarySection {
        list: list_frame(lib_idx, tree, label),
        hero: hero.as_ref().map(super::neutral::emby_hero_frame),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
    }
}

/// Warm the Hero artwork of the videos neighbouring the picked one in the
/// tree's paint order, through the shared navigation-idle gate (design D2): the
/// flat feed list's own rule, read over the rows this tree paints instead of a
/// separate list. The pick's own art is the Hero's fetch, so no warm repeats it.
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

/// Store the pick a press on the tree's video row names (design D2): the
/// branch-scoped row key, which the tree maps back to the video it names, so a
/// video listed under two bands keeps the row that was pressed. A key the tree
/// paints no video row for — a category band, the spacer, a row a repaint
/// dropped — is stale and changes nothing.
pub(in crate::gui_core::gui_library) fn select_row(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    row: &str,
) {
    if !tree(app, gui, lib_idx)
        .videos
        .iter()
        .any(|(key, _)| key == row)
    {
        log_stale_library_item("embySelect", row);
        return;
    }
    let unchanged = gui.emby_libs.get(&lib_idx).is_some_and(|selection| {
        selection
            .picked_row
            .resolve(|picked| picked == row)
            .is_some()
    });
    if unchanged {
        return;
    }
    gui.emby_libs
        .entry(lib_idx)
        .or_default()
        .picked_row
        .set(row.to_owned());
    // A pick move is library navigation: it closes the image warm gate, so fast
    // arrow traffic warms no neighbour art (the TUI's own rule).
    app.stamp_navigation();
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
            placeholder: FILTER_TEXT.to_owned(),
            label: FILTER_TEXT.to_owned(),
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
        GuiEmbyFeedGroup::Incoming.row_key(),
        "Incoming",
        &incoming,
        "video",
        Some(window_switch(window)),
    );
    built.push_videos(app, layout, &incoming, VideoBranch::Incoming, &programmes);
    let favourites = favourites_items(app, gui, lib_idx);
    built.push_band(
        GuiEmbyFeedGroup::Favourites.row_key(),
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
    // The stored pick is the row key the user pressed (design D2), so it
    // resolves only while the tree still paints that row: a band it closed, a
    // window that dropped the video, or a group it lost hides the Hero and
    // keeps the pick.
    let selected = gui
        .emby_libs
        .get(&lib_idx)
        .and_then(|selection| {
            selection
                .picked_row
                .resolve(|picked| videos.iter().any(|(key, _)| key == picked))
        })
        .cloned();
    GuiEmbyFeedTree {
        rows,
        videos,
        loading: loading(app, gui, lib_idx),
        selected,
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
        self.rows.push(spacer_row(keys::spacer()));
        for (id, name, count) in nonempty {
            let items = folder_items(state, id);
            self.rows.push(band_row(
                GuiEmbyFeedGroup::Folder(id.to_owned()).row_key(),
                name,
                count,
                "video",
                None,
            ));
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
    newest_first(
        gui.favourites
            .get(library_id)
            .into_iter()
            .flat_map(GuiSectionRequest::items),
    )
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
    items.sort_by(|left, right| {
        GuiListSort::Newest
            .compare_date(emby_date_added_secs(left), emby_date_added_secs(right))
            .then_with(|| left.id.cmp(&right.id))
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
