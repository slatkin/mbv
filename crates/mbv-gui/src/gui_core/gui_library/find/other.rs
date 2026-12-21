//! Find in Library settlement for Audiobooks, Podcasts, and Feeds destinations.

use crate::bridge::frame::list::GuiRowKey;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::collection::GuiCollectionSet;
use crate::gui_core::gui_library::feeds_projection::GuiFeedEntryId;
use crate::gui_core::gui_library::launch::podcasts::PodcastTree;
use crate::gui_core::gui_library::podcasts_projection::GuiPodcastEpisodeId;
use crate::gui_core::gui_library::podcasts_projection::keys::{PodcastGroupKey, PodcastRowKey};
use crate::gui_core::gui_library::tree_group::TreeGroupKind;
use mbv_client_core::App;
use mbv_client_core::state::events::LibraryFindTarget;

use super::{FindStep, PendingFind};

/// Settle an Audiobookshelf book target against `lib_idx`.
pub(super) fn settle_audiobooks(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    pending: &mut PendingFind,
) -> FindStep {
    let LibraryFindTarget::AudiobookshelfBook {
        library_item_id, ..
    } = pending.target.clone()
    else {
        return FindStep::Failed("Item does not belong to Audiobooks".into());
    };
    let Some(state) = app.audiobookshelf_book_browse_state(lib_idx) else {
        return FindStep::Waiting;
    };
    let present = state
        .books
        .iter()
        .any(|book| book.library_item_id == library_item_id);
    if !present {
        if !state.loading_pages.is_empty() || state.books.is_empty() && state.error.is_none() {
            return FindStep::Waiting;
        }
        return FindStep::Failed("Audiobook is no longer in this library".into());
    }
    gui.abs_libs
        .entry(lib_idx)
        .or_default()
        .picked_book
        .set(library_item_id.clone());
    app.start_audiobookshelf_book_detail(library_item_id.clone());
    FindStep::Ready {
        key: GuiRowKey::new(library_item_id),
        expand: false,
    }
}

/// Settle an Audiobookshelf podcast episode target against `lib_idx`.
pub(super) fn settle_podcasts(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    pending: &mut PendingFind,
) -> FindStep {
    let LibraryFindTarget::AudiobookshelfPodcast {
        show_id,
        episode_id,
        ..
    } = pending.target.clone()
    else {
        return FindStep::Failed("Item does not belong to Podcasts".into());
    };
    let Some(state) = app.audiobookshelf_browse_state(lib_idx) else {
        return FindStep::Waiting;
    };
    let show_present = state
        .shows
        .iter()
        .any(|show| show.library_item_id == show_id);
    if !show_present {
        if !state.loading_pages.is_empty() || state.shows.is_empty() && state.error.is_none() {
            return FindStep::Waiting;
        }
        return FindStep::Failed("Podcast show is no longer in this library".into());
    }

    // Open the show's band and trigger its episode load if uncached.
    PodcastTree::store(gui, |groups| {
        groups.set(lib_idx, Some(PodcastGroupKey::new(show_id.clone())));
    });
    if pending.started_loads.insert(format!("podcast:{show_id}")) {
        app.clear_audiobookshelf_detail_failed(lib_idx, Some(&show_id));
        crate::gui_core::gui_library::podcasts::commit_podcast_group_scope(app, gui, lib_idx);
        app.start_audiobookshelf_podcast_fan_out(lib_idx);
    }

    let Some(state) = app.audiobookshelf_browse_state(lib_idx) else {
        return FindStep::Waiting;
    };
    if let Some(episodes) = state.detail_cache.get(&show_id) {
        if !episodes.iter().any(|ep| ep.episode_id == episode_id) {
            return FindStep::Failed("Podcast episode is no longer in its show".into());
        }
        let row_key =
            PodcastRowKey::Show(GuiPodcastEpisodeId::new(show_id, episode_id)).to_string();
        gui.podcast_libs
            .entry(lib_idx)
            .or_default()
            .picked_row
            .set(row_key.clone());
        return FindStep::Ready {
            key: GuiRowKey::new(row_key),
            expand: false,
        };
    }
    if state.detail_failed_ids.contains(&show_id) {
        return FindStep::Failed("Could not load episodes for this podcast".into());
    }
    FindStep::Waiting
}

/// Settle a Feed entry target against the Feeds destination.
pub(super) fn settle_feeds(
    app: &mut App,
    gui: &mut GuiClientState,
    pending: &mut PendingFind,
) -> FindStep {
    let LibraryFindTarget::FeedEntry { feed_url, guid } = pending.target.clone() else {
        return FindStep::Failed("Item does not belong to Feeds".into());
    };
    // Ensure the subscription is visible in the checked set.
    if let GuiCollectionSet::Checked(ref mut urls) = gui.feeds_selection.selection.set
        && !urls.iter().any(|url| url == &feed_url)
    {
        urls.push(feed_url.clone());
    }
    let state = app.feeds_state();
    let Some(sub_idx) = state
        .subscriptions
        .iter()
        .position(|sub| sub.url == feed_url)
    else {
        return FindStep::Failed(
            "The feed subscription for this entry is no longer configured".into(),
        );
    };
    let present = state
        .entries
        .get(sub_idx)
        .is_some_and(|entries| entries.iter().any(|entry| entry.guid == guid));
    if !present {
        if state.loading {
            return FindStep::Waiting;
        }
        return FindStep::Failed("Feed entry is no longer listed".into());
    }
    let row_key = GuiFeedEntryId::new(feed_url, guid).encode();
    gui.feeds_selection.picked_entry.set(row_key.clone());
    FindStep::Ready {
        key: GuiRowKey::new(row_key),
        expand: false,
    }
}
