//! Find in Library settlement for plain Emby, Movies (Grouped & Flat), and
//! feed-view Homevideos libraries.

use crate::bridge::frame::list::GuiRowKey;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::FeedTree;
use crate::gui_core::gui_library::emby::GuiEmbyRootItems;
use crate::gui_core::gui_library::emby_feed::GuiEmbyFeedGroup;
use crate::gui_core::gui_library::emby_projection;
use crate::gui_core::gui_library::letter_group::GuiLetterGroup;
use crate::gui_core::gui_library::library_presentation::{
    LibraryPresentation, library_presentation,
};
use crate::gui_core::gui_library::movies_projection::{self, GuiMoviesSection};
use crate::gui_core::gui_library::projection::sort_letter;
use crate::gui_core::gui_library::tree_group::TreeGroupKind;
use mbv_client_core::App;
use mbv_client_core::state::events::LibraryFindTarget;
use mbv_ui_model::feed::FeedHomeVideoSelection;
use mbv_ui_model::sort_filter::effective_sort_str;

use super::{FindStep, PendingFind};

/// Settle a plain Emby, Movies, or Homevideos target against `lead`.
pub(super) fn settle(
    app: &mut App,
    gui: &mut GuiClientState,
    lead: usize,
    pending: &mut PendingFind,
) -> FindStep {
    match pending.target.clone() {
        LibraryFindTarget::EmbyItem { lib_idx, item_id } => {
            settle_plain_or_movies(app, gui, lead, lib_idx, &item_id)
        }
        LibraryFindTarget::EmbyHomevideo {
            lib_idx,
            folder_id,
            item_id,
        } => settle_homevideo(app, gui, lib_idx, folder_id.as_deref(), &item_id, pending),
        _ => FindStep::Failed("Item does not belong to this library".into()),
    }
}

fn settle_plain_or_movies(
    app: &mut App,
    gui: &mut GuiClientState,
    lead: usize,
    member: usize,
    item_id: &str,
) -> FindStep {
    let item = match gui.emby_roots.get(&member) {
        Some(GuiEmbyRootItems::Loaded(items)) => items.iter().find(|it| it.id == item_id).cloned(),
        Some(GuiEmbyRootItems::Loading) | None => return FindStep::Waiting,
        Some(GuiEmbyRootItems::Failed) => {
            return FindStep::Failed("Could not load this library".into());
        }
    };
    let Some(item) = item else {
        return FindStep::Failed("Item is no longer in this library".into());
    };

    let presentation = library_presentation(app, gui, lead);
    let selection = gui.emby_libs.entry(lead).or_default();
    selection.picked_row.set(item_id.to_owned());

    match presentation {
        LibraryPresentation::MoviesTree => {
            let group = GuiLetterGroup::of(sort_letter(effective_sort_str(&item)));
            let row_key = movies_projection::keys::letter_row_id(item_id);
            selection.picked_band = Some(row_key.clone());
            gui.movies_open
                .set(lead, Some(GuiMoviesSection::new(group)));
            FindStep::Ready {
                key: GuiRowKey::new(row_key),
                expand: false,
            }
        }
        LibraryPresentation::Flat
        | LibraryPresentation::MoviesFlat
        | LibraryPresentation::FeedTree => {
            selection.picked_band = None;
            FindStep::Ready {
                key: GuiRowKey::new(item_id.to_owned()),
                expand: false,
            }
        }
    }
}

fn settle_homevideo(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    folder_id: Option<&str>,
    item_id: &str,
    pending: &mut PendingFind,
) -> FindStep {
    let Some(folder) = folder_id else {
        return settle_homevideo_without_folder(app, gui, lib_idx, item_id);
    };
    let group = GuiEmbyFeedGroup::Folder(folder.to_owned());
    let selection_key = FeedHomeVideoSelection::Folder(folder.to_owned());
    FeedTree::store(gui, |groups| groups.set(lib_idx, Some(group)));
    if pending.started_loads.insert(format!("hv-folder:{folder}")) {
        if let Some(claim) = gui
            .emby_libs
            .get_mut(&lib_idx)
            .and_then(|sel| sel.feed_claim.as_mut())
        {
            claim.failed.remove(&selection_key);
        }
        crate::gui_core::gui_library::emby::ensure_emby_feed_fetch(app, gui, lib_idx);
    }
    let Some(state) = app.emby_library_feed_home_video(lib_idx) else {
        return FindStep::Waiting;
    };
    if crate::gui_core::gui_library::emby::feed_target_failed(gui, lib_idx, &selection_key) {
        return FindStep::Failed("Could not load this video's folder".into());
    }
    let Some(videos) = state.items.get(&selection_key) else {
        crate::gui_core::gui_library::emby::ensure_emby_feed_fetch(app, gui, lib_idx);
        return FindStep::Waiting;
    };
    if !videos.iter().any(|video| video.id == item_id) {
        return FindStep::Failed("Video is no longer in its folder".into());
    }
    let folder_counted = app.counted_folder_iter(lib_idx).any(|f| f.id == folder);
    if !folder_counted {
        if state.loading
            || state.fetching.is_some()
            || app
                .emby_library_level(lib_idx)
                .is_none_or(|level| level.loading)
        {
            return FindStep::Waiting;
        }
        return FindStep::Failed("Video's folder is no longer listed in this library".into());
    }
    let row_key = emby_projection::feed_tree::keys::folder_video(folder, item_id);
    gui.emby_libs
        .entry(lib_idx)
        .or_default()
        .picked_row
        .set(row_key.clone());
    FindStep::Ready {
        key: GuiRowKey::new(row_key),
        expand: false,
    }
}

fn settle_homevideo_without_folder(
    app: &App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> FindStep {
    let Some(state) = app.emby_library_feed_home_video(lib_idx) else {
        return FindStep::Waiting;
    };
    // The tree paints a video under its folder band alone: the rolling
    // `Incoming` window is the summary panel's `Recent` tab (change
    // `library-summary-panel` design D4), whose cards carry no tree row a
    // reveal could name. A target with no folder of its own lands on the
    // folder band that lists it, and reports a failure when none does.
    let folder = state.items.iter().find_map(|(selection, videos)| {
        let FeedHomeVideoSelection::Folder(folder) = selection else {
            return None;
        };
        videos
            .iter()
            .any(|video| video.id == item_id)
            .then(|| folder.clone())
    });
    let Some(folder) = folder else {
        return FindStep::Failed("This video's folder is no longer listed in this library".into());
    };
    let row_key = emby_projection::feed_tree::keys::folder_video(&folder, item_id);
    FeedTree::store(gui, |groups| {
        groups.set(lib_idx, Some(GuiEmbyFeedGroup::Folder(folder)));
    });
    gui.emby_libs
        .entry(lib_idx)
        .or_default()
        .picked_row
        .set(row_key.clone());
    FindStep::Ready {
        key: GuiRowKey::new(row_key),
        expand: false,
    }
}
