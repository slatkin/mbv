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
#[cfg(test)]
mod tests;

use crate::app::App;
use mbv_music_model::{MusicKey, MusicLibraryRef};
use mbv_queue::ServiceKind;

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
pub(in crate::app) fn music_key(service: ServiceKind, id: &str) -> MusicKey {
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
    /// Whether the configured Subsonic shape is the album-only one, before any
    /// Client override of one folder (design D6, D7): the level warm-up reads
    /// it to decide how a folder names its groups, and the per-library rule
    /// starts from it.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    #[must_use]
    pub(in crate::app) fn subsonic_shape_album_only(&self) -> bool {
        let levels = self.config.lock().unwrap().subsonic_music.levels.clone();
        matches!(levels.as_slice(), [only] if only == "album")
    }

    /// The `[filesystem.music] levels` list the Filesystem folder shape is read
    /// with (change `add-filesystem-service`, design D2, D4).
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    #[must_use]
    pub(in crate::app) fn filesystem_music_levels(&self) -> Vec<String> {
        self.config.lock().unwrap().filesystem.music.levels.clone()
    }

    /// Whether the Filesystem shape is the album-only one, `["album"]`: the
    /// folder's own sub-folders are then the albums of one implicit group,
    /// which is the library folder itself (change `add-filesystem-service`,
    /// design D4). Two or more readable folders with aggregation on take the
    /// same shape, because an aggregate's members are its collections and their
    /// own sub-folders are its albums (spec `filesystem-music-library`,
    /// *Filesystem folders aggregate on their own*).
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    #[must_use]
    pub(in crate::app) fn filesystem_album_only(&self) -> bool {
        let (album_only, aggregate_libraries) = {
            let config = self.config.lock().unwrap();
            let settings = &config.filesystem.music;
            (
                matches!(settings.levels.as_slice(), [only] if only == "album"),
                settings.aggregate_libraries,
            )
        };
        album_only || (aggregate_libraries && self.filesystem_music_folder_count() >= 2)
    }

    /// Whether the Filesystem folder `library_id` presents its own children as
    /// the albums of one implicit group (change `add-filesystem-service`, design
    /// D4): the configured album-only shape, or a Client's album-only override
    /// of that folder. An aggregate destination's members take the override, so
    /// their shape stays the album-only shape its collections report.
    #[must_use]
    pub(in crate::app) fn filesystem_album_only_for(&self, library_id: &str) -> bool {
        self.album_only_music_libraries.contains(library_id) || self.filesystem_album_only()
    }

    /// Whether the Subsonic library `library_id` presents its folder's own
    /// children as the albums of one implicit group (design D6 of
    /// `add-subsonic-service`): the default `["album"]` shape, or a Client's
    /// album-only override of that folder. An aggregate destination's members
    /// take the override, so their shape stays the album-only shape its groups
    /// report. The configuration parser answers only `["album"]` or `["group",
    /// "album"]`, so any other value here is the group shape.
    #[must_use]
    pub(in crate::app) fn subsonic_album_only_for(&self, library_id: &str) -> bool {
        self.album_only_music_libraries.contains(library_id) || self.subsonic_shape_album_only()
    }

    /// The neutral identity of the Subsonic Music folder at `folder_idx`, or
    /// `None` when the server lists no folder there. The folder id is the
    /// library id the folder's cache keys and its queue items carry.
    #[must_use]
    pub fn subsonic_music_library_ref(&self, folder_idx: usize) -> Option<MusicLibraryRef> {
        Some(MusicLibraryRef {
            service: ServiceKind::Subsonic,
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
            service: ServiceKind::Emby,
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
        service: ServiceKind,
        generation: mbv_core::service_runtime::SetupGeneration,
    ) -> bool {
        match service {
            ServiceKind::Emby => self.emby_runtime.accepts(generation),
            ServiceKind::Subsonic => self.subsonic_runtime.accepts(generation),
            // The Filesystem generation guards its folder reads, and the Music
            // listings come from those folders.
            ServiceKind::Filesystem => self.filesystem_runtime.accepts(generation),
            // Audiobookshelf fills no Music level, so it accepts no result.
            ServiceKind::Audiobookshelf => false,
        }
    }
}
