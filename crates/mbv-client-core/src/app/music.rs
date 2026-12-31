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
pub mod filesystem;
mod fill;
pub(crate) mod intents;
mod reads;
pub(crate) mod shape;
#[cfg(test)]
mod tests;

use crate::app::App;
use mbv_music_model::{MusicKey, MusicLibraryRef, MusicService};

/// Why a Music listing fetch failed (change `add-subsonic-service`, design D2):
/// the Service's own error, under the one result type the group album fetch
/// reports. Each arm answers its own Service's error, so no arm reports
/// another Service's failure and no Service's error type becomes the shared
/// vocabulary of the seam.
#[derive(Debug)]
pub enum MusicFetchError {
    /// The Emby listing failed.
    Emby(mbv_emby::EmbyError),
    /// The Subsonic listing failed.
    Subsonic(mbv_subsonic::SubsonicError),
    /// The Filesystem folder read failed.
    Filesystem(mbv_filesystem::FilesystemError),
}

impl std::fmt::Display for MusicFetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Emby(error) => write!(f, "{error}"),
            Self::Subsonic(error) => write!(f, "{error}"),
            Self::Filesystem(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for MusicFetchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Emby(error) => Some(error),
            Self::Subsonic(error) => Some(error),
            Self::Filesystem(error) => Some(error),
        }
    }
}

impl From<mbv_emby::EmbyError> for MusicFetchError {
    fn from(error: mbv_emby::EmbyError) -> Self {
        Self::Emby(error)
    }
}

impl From<mbv_subsonic::SubsonicError> for MusicFetchError {
    fn from(error: mbv_subsonic::SubsonicError) -> Self {
        Self::Subsonic(error)
    }
}

impl From<mbv_filesystem::FilesystemError> for MusicFetchError {
    fn from(error: mbv_filesystem::FilesystemError) -> Self {
        Self::Filesystem(error)
    }
}

/// The neutral key of one Music row of `service`: the Service that owns the
/// row qualifies the key, so equal ids of two Services never share one cached
/// album artist or level fill state (design D3).
pub(in crate::app) fn music_key(service: MusicService, id: &str) -> MusicKey {
    MusicKey {
        service,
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
    /// The neutral identity of the Subsonic Music folder at `folder_idx`, or
    /// `None` when the server lists no folder there. The folder id is the
    /// library id the folder's cache keys and its queue items carry.
    #[must_use]
    pub fn subsonic_music_library_ref(&self, folder_idx: usize) -> Option<MusicLibraryRef> {
        Some(MusicLibraryRef {
            service: MusicService::Subsonic,
            library_id: self.subsonic_runtime.folders.get(folder_idx)?.id.clone(),
        })
    }

    /// The neutral identity of the Emby library tab at `lib_idx`, or `None`
    /// when no tab sits there. Audiobookshelf libraries hold no Music, so only
    /// an Emby tab resolves.
    #[must_use]
    pub fn emby_music_library_ref(&self, lib_idx: usize) -> Option<MusicLibraryRef> {
        let lib = self.libs.get(lib_idx)?;
        Some(MusicLibraryRef {
            service: MusicService::Emby,
            library_id: lib.library.id.clone(),
        })
    }

    /// Whether `generation` is still the setup generation of the Service that
    /// owns `service`'s Music rows: a fill result the replaced setup outlived
    /// lands nothing (design D3). The Service dispatch is exhaustive, so a
    /// Service added later states what its results are checked against.
    #[must_use]
    pub(in crate::app) fn music_generation_accepts(
        &self,
        service: MusicService,
        generation: mbv_core::service_runtime::SetupGeneration,
    ) -> bool {
        match service {
            MusicService::Emby => self.emby_runtime.accepts(generation),
            MusicService::Subsonic => self.subsonic_runtime.accepts(generation),
            // The Filesystem generation guards its folder reads, and the Music
            // listings come from those folders.
            MusicService::Filesystem => self.filesystem_runtime.accepts(generation),
        }
    }
}
