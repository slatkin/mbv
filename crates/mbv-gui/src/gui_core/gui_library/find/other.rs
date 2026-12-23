//! Find in Library settlement for Audiobooks, Podcasts, and Feeds destinations.

use crate::bridge::frame::list::GuiRowKey;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::collection::GuiCollectionSet;
use crate::gui_core::gui_library::feeds_projection::GuiFeedEntryId;
use crate::gui_core::gui_library::launch::podcasts::PodcastTree;
use crate::gui_core::gui_library::podcasts_projection::GuiPodcastEpisodeId;
use crate::gui_core::gui_library::podcasts_projection::keys::{PodcastGroupKey, PodcastRowKey};
use crate::gui_core::gui_library::podcasts_projection::neutral::effective_count;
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

    // A show-level target lands on the show's band, and a show whose landed
    // cache holds no episode paints no band — the tree filters it out (design
    // D3 of `podcasts-grouped-tree-view`) — so the find reports that instead of
    // revealing a row that cannot paint.
    if episode_id.is_none()
        && state
            .shows
            .iter()
            .find(|show| show.library_item_id == show_id)
            .and_then(|show| effective_count(state, show))
            == Some(0)
    {
        return FindStep::Failed("This podcast has no downloaded episodes".into());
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
    let Some(episode_id) = episode_id else {
        return FindStep::Ready {
            key: GuiRowKey::new(PodcastGroupKey::row_of(&show_id)),
            expand: true,
        };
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

/// Settle a Feeds target: one entry of a subscription, or the subscription
/// itself (change `expand-global-search-services` row 4.1).
pub(super) fn settle_feeds(
    app: &App,
    gui: &mut GuiClientState,
    pending: &mut PendingFind,
) -> FindStep {
    match pending.target.clone() {
        LibraryFindTarget::FeedEntry { feed_url, guid } => {
            settle_feed_entry(app, gui, feed_url, guid)
        }
        LibraryFindTarget::FeedSubscription { feed_url } => {
            settle_feed_subscription(app, gui, &feed_url)
        }
        _ => FindStep::Failed("Item does not belong to Feeds".into()),
    }
}

/// Settle one feed entry against the Feeds destination.
fn settle_feed_entry(
    app: &App,
    gui: &mut GuiClientState,
    feed_url: String,
    guid: String,
) -> FindStep {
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

/// Settle a whole subscription (change `expand-global-search-services` row 4.1):
/// the selection narrows to it, and the find lands on the entry its list paints
/// first in the active sort. A subscription that holds no entry settles the
/// request without a reveal, because no row names what the selection shows.
fn settle_feed_subscription(app: &App, gui: &mut GuiClientState, feed_url: &str) -> FindStep {
    let state = app.feeds_state();
    if !state.subscriptions.iter().any(|sub| sub.url == feed_url) {
        return FindStep::Failed("The feed subscription is no longer configured".into());
    }
    let loading = state.loading;
    gui.feeds_selection.selection.set = GuiCollectionSet::Checked(vec![feed_url.to_owned()]);
    // A fetch in flight over a subscription that holds no entry yet is the
    // load the target's own entries are coming with, so the find waits for it
    // instead of landing on the nothing it shows meanwhile.
    let listed = crate::gui_core::gui_library::feeds_projection::first_listed_feed_entry(app, gui);
    let Some(row_key) = listed else {
        if loading {
            return FindStep::Waiting;
        }
        gui.feeds_selection.picked_entry.clear();
        return FindStep::Settled;
    };
    gui.feeds_selection.picked_entry.set(row_key.clone());
    FindStep::Ready {
        key: GuiRowKey::new(row_key),
        expand: false,
    }
}
