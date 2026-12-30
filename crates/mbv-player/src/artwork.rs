//! Stage artwork fetching backed by the Player's live Service credentials.
//!
//! Used by embedded receiver hosts (Android TV) to render the same artwork the
//! desktop Client shows in its stage for active audio items across Emby,
//! Audiobookshelf (including Queue credentials), and Subsonic (including Queue
//! credentials), without exposing credentials outside Rust.

use std::path::PathBuf;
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
        let cache_key = self.stage_cache_key(item)?;
        if let Some(cached) = mbv_config::read_image_disk_cache(&cache_key) {
            return Some(cached);
        }
        let bytes = match item {
            QueueItem::Emby(emby) => self.fetch_emby(emby),
            QueueItem::Audiobookshelf(abs) => self.fetch_audiobookshelf(abs),
            QueueItem::Subsonic(track) => self.fetch_subsonic(track),
            // A Filesystem track's art is read from the disk of the machine
            // that holds it, by the Client's own album cover rule
            // (`add-filesystem-service` design D4), never by an owner.
            QueueItem::Feed(_) | QueueItem::Twitch(_) | QueueItem::Filesystem(_) => None,
        }?;
        mbv_config::write_image_disk_cache(&cache_key, &bytes);
        Some(bytes)
    }

    /// The on-disk path of the image cache entry [`Self::fetch_for_item`] reads
    /// and writes for `item`, or `None` when nothing is cached for it yet.
    ///
    /// This is the read the Owner-side MPRIS publishers answer `mpris:artUrl`
    /// from: one stat, never a fetch (owner-publishes-remote-mpris design D8).
    #[must_use]
    pub fn cached_path_for_item(&self, item: &QueueItem) -> Option<PathBuf> {
        mbv_config::image_disk_cache_path(&self.stage_cache_key(item)?)
    }

    /// The image-cache key of `item`'s stage artwork: the one place each
    /// Service's key is derived, so a cache-path read can never drift from the
    /// entry a fetch writes. `None` when the item carries no stage artwork key,
    /// or needs a Service whose live context is gone.
    fn stage_cache_key(&self, item: &QueueItem) -> Option<String> {
        match item {
            QueueItem::Emby(emby) => emby_stage_cache_key(emby),
            QueueItem::Audiobookshelf(abs) => {
                let context = self.audiobookshelf.lock().ok()?.clone()?;
                audiobookshelf_stage_cache_key(&context, abs)
            }
            QueueItem::Subsonic(track) => {
                let context = self.subsonic.lock().ok()?.clone()?;
                subsonic_stage_cache_key(&context, track)
            }
            QueueItem::Feed(_) | QueueItem::Twitch(_) | QueueItem::Filesystem(_) => None,
        }
    }

    fn fetch_emby(&self, item: &EmbyItem) -> Option<Vec<u8>> {
        let (server_url, token) = self.emby.lock().ok()?.clone()?;
        fetch_emby_chain(&server_url, &token, item, item.artwork_item_id())
    }

    fn fetch_audiobookshelf(&self, item: &AudiobookshelfItem) -> Option<Vec<u8>> {
        let context = self.audiobookshelf.lock().ok()?.clone()?;
        let client = AudiobookshelfClient::new(context.server_url()).ok()?;
        client
            .cover_bounded(
                context.credential(),
                audiobookshelf_library_item_id(item),
                AudiobookshelfClient::REQUEST_HARD_BOUND,
            )
            .ok()
    }

    fn fetch_subsonic(&self, track: &SubsonicQueueItem) -> Option<Vec<u8>> {
        let cover_id = track.cover_id.as_deref().filter(|id| !id.is_empty())?;
        let context = self.subsonic.lock().ok()?.clone()?;
        let client = context.client()?;
        client.cover_art(cover_id, STAGE_IMAGE_MAX_SIDE).ok()
    }
}

/// The image-cache key of an Emby item's stage artwork: its artwork address,
/// which is the album id for a track whose art the album owns.
fn emby_stage_cache_key(item: &EmbyItem) -> Option<String> {
    let primary_id = item.artwork_item_id();
    (!primary_id.is_empty()).then(|| format!("stage:emby:{primary_id}"))
}

/// The library item id an Audiobookshelf item's cover hangs on.
fn audiobookshelf_library_item_id(item: &AudiobookshelfItem) -> &str {
    match item {
        AudiobookshelfItem::Episode(episode) => episode.library_item_id.as_str(),
        AudiobookshelfItem::Book(book) => book.library_item_id.as_str(),
    }
}

/// The image-cache key of an Audiobookshelf item's stage artwork, scoped to
/// its server so two setups never share one cover entry.
fn audiobookshelf_stage_cache_key(
    context: &AudiobookshelfPlayerContext,
    item: &AudiobookshelfItem,
) -> Option<String> {
    let library_item_id = audiobookshelf_library_item_id(item);
    (!library_item_id.is_empty())
        .then(|| format!("stage:abs:{}:{library_item_id}", context.server_url()))
}

/// The image-cache key of a `Subsonic` track's stage artwork, scoped to its
/// server. A track that declares no cover id has none.
fn subsonic_stage_cache_key(
    context: &SubsonicPlayerContext,
    track: &SubsonicQueueItem,
) -> Option<String> {
    let cover_id = track.cover_id.as_deref().filter(|id| !id.is_empty())?;
    Some(format!(
        "stage:subsonic:{}:{cover_id}",
        context.server_url()
    ))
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
