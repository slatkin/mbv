//! Stage artwork fetching backed by the Player's live Service credentials.
//!
//! Used by embedded receiver hosts (Android TV) to render the same artwork the
//! desktop Client shows in its stage for active audio items across Emby,
//! Audiobookshelf (including Queue credentials), and Subsonic (including Queue
//! credentials), without exposing credentials outside Rust.

use std::sync::{Arc, Mutex};

use mbv_audiobookshelf::AudiobookshelfClient;
use mbv_emby_model::EmbyItem;
use mbv_queue::{AudiobookshelfItem, QueueItem, SubsonicQueueItem};

use crate::sources::{AudiobookshelfPlayerContext, SubsonicPlayerContext};

/// Long-side pixel cap for stage artwork fetches (matches desktop Hero art).
const STAGE_IMAGE_MAX_SIDE: u32 = 1280;

/// JPEG quality for Emby stage artwork fetches (matches desktop Hero art).
const STAGE_IMAGE_QUALITY: u8 = 90;

/// Cloneable handle to the Player's live Service credential cells for fetching
/// stage artwork of queue items.
#[derive(Clone)]
pub struct PlayerArtworkHandle {
    emby: Arc<Mutex<Option<(String, String)>>>,
    audiobookshelf: Arc<Mutex<Option<AudiobookshelfPlayerContext>>>,
    subsonic: Arc<Mutex<Option<SubsonicPlayerContext>>>,
}

impl std::fmt::Debug for PlayerArtworkHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlayerArtworkHandle")
            .field(
                "emby_configured",
                &self.emby.lock().is_ok_and(|guard| guard.is_some()),
            )
            .field(
                "audiobookshelf_configured",
                &self
                    .audiobookshelf
                    .lock()
                    .is_ok_and(|guard| guard.is_some()),
            )
            .field(
                "subsonic_configured",
                &self.subsonic.lock().is_ok_and(|guard| guard.is_some()),
            )
            .finish()
    }
}

impl PlayerArtworkHandle {
    pub(crate) const fn new(
        emby: Arc<Mutex<Option<(String, String)>>>,
        audiobookshelf: Arc<Mutex<Option<AudiobookshelfPlayerContext>>>,
        subsonic: Arc<Mutex<Option<SubsonicPlayerContext>>>,
    ) -> Self {
        Self {
            emby,
            audiobookshelf,
            subsonic,
        }
    }

    /// Fetches raw image bytes for `item`'s stage artwork using the live
    /// Service credentials and the on-disk image cache.
    #[must_use]
    pub fn fetch_for_item(&self, item: &QueueItem) -> Option<Vec<u8>> {
        match item {
            QueueItem::Emby(emby) => self.fetch_emby(emby),
            QueueItem::Audiobookshelf(abs) => self.fetch_audiobookshelf(abs),
            QueueItem::Subsonic(track) => self.fetch_subsonic(track),
            QueueItem::Feed(_) | QueueItem::Twitch(_) => None,
        }
    }

    fn fetch_emby(&self, item: &EmbyItem) -> Option<Vec<u8>> {
        let (server_url, token) = self.emby.lock().ok()?.clone()?;
        let primary_id = item.artwork_item_id();
        if primary_id.is_empty() {
            return None;
        }
        let cache_key = format!("stage:emby:{primary_id}");
        if let Some(cached) = mbv_config::read_image_disk_cache(&cache_key) {
            return Some(cached);
        }
        let bytes = fetch_emby_chain(&server_url, &token, item, primary_id)?;
        mbv_config::write_image_disk_cache(&cache_key, &bytes);
        Some(bytes)
    }

    fn fetch_audiobookshelf(&self, item: &AudiobookshelfItem) -> Option<Vec<u8>> {
        let context = self.audiobookshelf.lock().ok()?.clone()?;
        let library_item_id = match item {
            AudiobookshelfItem::Episode(ep) => ep.library_item_id.as_str(),
            AudiobookshelfItem::Book(book) => book.library_item_id.as_str(),
        };
        if library_item_id.is_empty() {
            return None;
        }
        let cache_key = format!("stage:abs:{}:{library_item_id}", context.server_url());
        if let Some(cached) = mbv_config::read_image_disk_cache(&cache_key) {
            return Some(cached);
        }
        let client = AudiobookshelfClient::new(context.server_url()).ok()?;
        let bytes = client
            .cover_bounded(
                context.credential(),
                library_item_id,
                AudiobookshelfClient::REQUEST_HARD_BOUND,
            )
            .ok()?;
        mbv_config::write_image_disk_cache(&cache_key, &bytes);
        Some(bytes)
    }

    fn fetch_subsonic(&self, track: &SubsonicQueueItem) -> Option<Vec<u8>> {
        let cover_id = track.cover_id.as_deref().filter(|id| !id.is_empty())?;
        let context = self.subsonic.lock().ok()?.clone()?;
        let cache_key = format!("stage:subsonic:{}:{cover_id}", context.server_url());
        if let Some(cached) = mbv_config::read_image_disk_cache(&cache_key) {
            return Some(cached);
        }
        let client = context.client()?;
        let bytes = client.cover_art(cover_id, STAGE_IMAGE_MAX_SIDE).ok()?;
        mbv_config::write_image_disk_cache(&cache_key, &bytes);
        Some(bytes)
    }
}

fn fetch_emby_chain(
    server_url: &str,
    token: &str,
    item: &EmbyItem,
    primary_id: &str,
) -> Option<Vec<u8>> {
    let mut attempts: Vec<(&str, &str)> = Vec::new();
    match item.item_type.as_str() {
        "Audio" | "MusicAlbum" => {
            attempts.push((primary_id, "Primary"));
            if item.id != primary_id && !item.id.is_empty() {
                attempts.push((item.id.as_str(), "Primary"));
            }
            attempts.push((primary_id, "Thumb"));
            attempts.push((primary_id, "Backdrop"));
        }
        "Movie" => {
            attempts.push((primary_id, "Backdrop"));
            attempts.push((primary_id, "Primary"));
        }
        _ => {
            attempts.push((primary_id, "Primary"));
            attempts.push((primary_id, "Thumb"));
            attempts.push((primary_id, "Backdrop"));
        }
    }
    attempts.into_iter().find_map(|(id, kind)| {
        mbv_emby::fetch_item_image(
            server_url,
            token,
            id,
            kind,
            STAGE_IMAGE_MAX_SIDE,
            STAGE_IMAGE_QUALITY,
        )
    })
}
