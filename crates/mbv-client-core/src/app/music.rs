//! The Music seam (add-subsonic-service D2): the Service-neutral reads the
//! shared Music flow makes, and the keys of the caches both Services share
//! (design D3).
//!
//! Each Service keeps its own concrete items — Emby keeps `EmbyItem`s in
//! `album_tracks_cache`, because its queue items are built from them — and a
//! read here maps them to `mbv-music-model` rows at read time. The dispatch on
//! the owning Service is an exhaustive `match`, never a wildcard arm, so a
//! Service added later must state what each read answers.

pub(crate) mod fetch;
mod fill;
pub(crate) mod intents;
mod reads;
#[cfg(test)]
mod tests;

use crate::app::App;
use mbv_music_model::{MusicKey, MusicLibraryRef};
use mbv_queue::ServiceKind;

/// The neutral key of one Emby Music row: Emby is the only Service that holds
/// Music today, so every cached album artist, level fill state, and queued
/// fill names it.
pub(in crate::app) fn emby_music_key(id: &str) -> MusicKey {
    MusicKey {
        service: ServiceKind::Emby,
        id: id.to_owned(),
    }
}

/// The neutral key of the fill of `level` in `library`: the Service that owns
/// the library qualifies the key, so equal level ids of two Services never
/// share one fill state, queued warm-up, or in-flight slot (design D3).
pub(in crate::app) fn music_level_key(library: &MusicLibraryRef, level: &str) -> MusicKey {
    MusicKey {
        service: library.service,
        id: level.to_owned(),
    }
}

impl App {
    /// The neutral identity of the Emby library tab at `lib_idx`, or `None`
    /// when no tab sits there. Audiobookshelf libraries hold no Music, so only
    /// an Emby tab resolves.
    #[must_use]
    pub fn emby_music_library_ref(&self, lib_idx: usize) -> Option<MusicLibraryRef> {
        let lib = self.libs.get(lib_idx)?;
        Some(MusicLibraryRef {
            service: ServiceKind::Emby,
            library_id: lib.library.id.clone(),
        })
    }
}
