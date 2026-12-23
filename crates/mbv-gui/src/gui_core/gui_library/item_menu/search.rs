//! A Global Search hit's row menu target (change
//! `expand-global-search-services`): the same menu the item paints in its own
//! library list, resolved from the identity the hit carries.
//!
//! A hit is a row of no destination, so nothing here reads a destination
//! store: the Service ids the hit's `target` already names resolve the menu,
//! and the one item whose builder reads the item itself — an Emby item's —
//! rides the hit as `menu_item`. The two kinds whose own list paints no row
//! menu (an Audiobookshelf show, a Feeds subscription) resolve no target, so
//! their right press opens nothing.

use mbv_client_core::App;
use mbv_queue::FeedEntry;
use mbv_ui_model::context_menu::{AudiobookshelfMenuTarget, FindInLibraryRequest};

use super::super::item_actions::GuiLibraryMenuTarget;
use super::super::music::MusicRowTarget;
use super::super::tabs::MusicDestination;
use crate::gui_core::gui_client_state::GuiClientState;

/// The menu target the hit `key` names, or `None` for a hit the Search store
/// no longer holds and for a kind whose own list paints no row menu.
pub(super) fn search_menu_target(
    app: &App,
    gui: &GuiClientState,
    key: &str,
) -> Option<GuiLibraryMenuTarget> {
    let hit = gui.search.hit_by_key(key)?;
    match &hit.target {
        // An Emby hit is a row of a library no press names, so it runs the
        // library-less Emby row's target: the entries are the ones its
        // destination row paints, and the row never arms the TUI's cursor.
        FindInLibraryRequest::Emby { .. } => Some(GuiLibraryMenuTarget::Home {
            item: hit.menu_item.as_deref()?.clone(),
            continue_watching: false,
        }),
        FindInLibraryRequest::Subsonic {
            library_id,
            artist_name,
            album_id,
            track_id,
            ..
        } => {
            let target = subsonic_row(
                app,
                library_id,
                artist_name.as_deref(),
                album_id.as_deref(),
                track_id.as_deref(),
            )?;
            Some(GuiLibraryMenuTarget::Music {
                dest: MusicDestination::subsonic(subsonic_folder_index(app, library_id)?),
                target,
            })
        }
        FindInLibraryRequest::AudiobookshelfBook {
            library_item_id, ..
        } => Some(GuiLibraryMenuTarget::Audiobookshelf(
            AudiobookshelfMenuTarget::Book {
                library_item_id: library_item_id.clone(),
            },
        )),
        FindInLibraryRequest::AudiobookshelfPodcast {
            library_item_id,
            episode_id: Some(episode_id),
            ..
        } => Some(GuiLibraryMenuTarget::Audiobookshelf(
            AudiobookshelfMenuTarget::Episode {
                library_item_id: library_item_id.clone(),
                episode_id: episode_id.clone(),
            },
        )),
        // A podcast-level hit names a show, whose Podcasts tree row is an
        // expandable row with no menu, and a subscription paints no row menu in
        // the Feeds list either.
        FindInLibraryRequest::AudiobookshelfPodcast {
            episode_id: None, ..
        }
        | FindInLibraryRequest::FeedSubscription { .. } => None,
        FindInLibraryRequest::Feed { feed_url, guid } => {
            Some(GuiLibraryMenuTarget::Feed(feed_entry(app, feed_url, guid)?))
        }
    }
}

/// The Subsonic Music folder `folder_id` sits at, in the server's own order:
/// the library index the destination addresses it by.
fn subsonic_folder_index(app: &App, folder_id: &str) -> Option<usize> {
    app.subsonic_music_folder_ids()
        .iter()
        .position(|listed| listed == folder_id)
}

/// The Music row a Subsonic hit names: the album or the track its ids give, or
/// the albums the folder's Music cache votes for its artist, which is the
/// grouping its artist row makes. An artist no album votes for names no row,
/// as the tree's artist row names no target while its collection holds none.
fn subsonic_row(
    app: &App,
    folder_id: &str,
    artist_name: Option<&str>,
    album_id: Option<&str>,
    track_id: Option<&str>,
) -> Option<MusicRowTarget> {
    match (album_id, track_id, artist_name) {
        (Some(album_id), Some(track_id), _) => Some(MusicRowTarget::Track {
            album_id: album_id.to_owned(),
            track_id: track_id.to_owned(),
        }),
        (Some(album_id), None, _) => Some(MusicRowTarget::Album(album_id.to_owned())),
        (None, _, Some(name)) => {
            let album_ids = app.subsonic_artist_album_ids(folder_id, name);
            (!album_ids.is_empty()).then_some(MusicRowTarget::Artist(album_ids))
        }
        (None, _, None) => None,
    }
}

/// The Feeds entry one subscription's list holds under `guid`: the entry the
/// hit's own search answer read, from the same state.
fn feed_entry(app: &App, feed_url: &str, guid: &str) -> Option<FeedEntry> {
    let feeds = app.feeds_state();
    let index = feeds
        .subscriptions
        .iter()
        .position(|subscription| subscription.url == feed_url)?;
    feeds
        .entries
        .get(index)?
        .iter()
        .find(|entry| entry.guid == guid)
        .cloned()
}
