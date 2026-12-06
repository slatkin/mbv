//! The Subsonic Music landings (change `add-subsonic-service`, tasks 9.2 to
//! 9.4): the folder listing the collection selector shows, the startup
//! warm-up's group entries, one album's assembled tracks, and the album rows
//! the play and enqueue arms name. They sit in their own child module so
//! `event.rs` stays within its line ceiling, as the Audiobookshelf landings
//! do.
//!
//! Every landing drops a result the replaced setup outlived, so no row of an
//! old server survives the swap.

use crate::app::App;
use mbv_core::service_runtime::SetupGeneration;
use mbv_music_model::MusicLibraryRef;

impl App {
    /// Land one Subsonic folder listing (task 9.2 of `add-subsonic-service`):
    /// the collection selector's rows in the `["group", "album"]` shape. A
    /// failed listing caches nothing, so the next load asks again, and a result
    /// the replaced setup outlived lands nothing.
    pub(in crate::app) fn handle_subsonic_groups_fetched(
        &mut self,
        generation: SetupGeneration,
        library: &MusicLibraryRef,
        result: Result<Vec<mbv_subsonic::IndexChild>, mbv_subsonic::SubsonicError>,
    ) {
        if !self.subsonic_runtime.accepts(generation) {
            return;
        }
        self.subsonic_music.clear_loading_roots(&library.library_id);
        match result {
            Ok(roots) => {
                self.subsonic_music.clear_roots_failed(&library.library_id);
                self.subsonic_music
                    .store_roots(library.library_id.clone(), roots);
            }
            Err(error) => {
                // The failure stays marked, so no frame retries it until a
                // refresh of the destination clears it.
                self.subsonic_music.mark_roots_failed(&library.library_id);
                tracing::info!(
                    name: "music.subsonic_groups.failed",
                    target: "music",
                    library_id = %library.library_id,
                    error = %error,
                    "the folder listing failed, so the collection selector keeps no rows"
                );
            }
        }
    }

    /// Queue the Subsonic startup warm-up's level fills (design D7): one fill
    /// per listing entry that is a group, deduped through the shared
    /// level-fill state and drained through the same bounded queue the Emby
    /// warm-up uses. An entry that reports no child folder is not a group, so
    /// it queues nothing; a listing the replaced setup outlived lands nothing.
    pub(in crate::app) fn handle_subsonic_group_warmup_listed(
        &mut self,
        generation: SetupGeneration,
        library: &MusicLibraryRef,
        entries: &[mbv_subsonic::IndexChild],
    ) {
        if !self.subsonic_runtime.accepts(generation) {
            return;
        }
        for entry in entries
            .iter()
            .filter(|entry| mbv_subsonic::music_group(entry).is_some())
        {
            self.enqueue_level_artist_warmup(library, &entry.id);
        }
    }

    /// Land one Subsonic album listing (design D6): the assembled tracks, in
    /// disc and track order. A failed listing keeps the tracks the cache holds
    /// and frees the in-flight mark, so a later load may ask again.
    pub(in crate::app) fn handle_subsonic_album_tracks_fetched(
        &mut self,
        generation: SetupGeneration,
        album_id: &str,
        result: Result<Vec<mbv_subsonic::SubsonicTrack>, mbv_subsonic::SubsonicError>,
    ) {
        if !self.subsonic_runtime.accepts(generation) {
            return;
        }
        self.subsonic_music.clear_loading(album_id);
        match result {
            Ok(tracks) => self.subsonic_music.store_album(album_id.to_owned(), tracks),
            Err(error) => tracing::info!(
                name: "music.subsonic_album_tracks.failed",
                target: "music",
                album_id,
                error = %error,
                "the album listing failed, so the album keeps the tracks it held"
            ),
        }
    }

    /// Land one Subsonic album-level listing's rows (design D12): the album
    /// folders of a group, or the library folder's own entries in the
    /// album-only shape. The cache keys each row by its album folder id, so a
    /// play or an enqueue names the album its queue items carry, and `group` is
    /// the group the listing was read for, absent in the album-only shape. A
    /// listing the replaced setup outlived lands nothing.
    pub(in crate::app) fn handle_subsonic_album_rows_fetched(
        &mut self,
        generation: SetupGeneration,
        group: Option<String>,
        albums: Vec<mbv_music_model::MusicAlbum>,
    ) {
        if !self.subsonic_runtime.accepts(generation) {
            return;
        }
        self.subsonic_music.store_album_rows(group, albums);
    }
}
