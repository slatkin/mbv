//! The folder-backed Music landings (change `add-subsonic-service`, tasks 9.2 to
//! 9.4; change `add-filesystem-service`, task 8.2): the folder listing the
//! collection selector shows, the startup warm-up's group entries, one album's
//! assembled tracks, and the album rows the play and enqueue arms name. They sit in their own child module so
//! `event.rs` stays within its line ceiling, as the Audiobookshelf landings
//! do.
//!
//! Every landing drops a result the replaced setup outlived, so no row of an
//! old server survives the swap.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use mbv_core::service_runtime::SetupGeneration;
use mbv_music_model::MusicLibraryRef;

impl App {
    /// Land one Subsonic folder listing (task 9.2 of `add-subsonic-service`):
    /// the collection selector's rows in the `["group", "album"]` shape. A
    /// failed listing caches nothing, so the next load asks again, and a result
    /// the replaced setup outlived lands nothing.
    ///
    /// The in-flight mark retires before the generation check: a listing the
    /// replacement outlived (a setup submit or cancel bumps the generation
    /// without clearing the catalog) would otherwise leave the folder marked
    /// loading for the rest of the session, and every later load would wait on
    /// a landing that already arrived.
    pub(in crate::app) fn handle_subsonic_groups_fetched(
        &mut self,
        generation: SetupGeneration,
        library: &MusicLibraryRef,
        result: Result<Vec<mbv_subsonic::IndexChild>, mbv_subsonic::SubsonicError>,
    ) {
        self.subsonic_music.clear_loading_roots(&library.library_id);
        if !self.subsonic_runtime.accepts(generation) {
            return;
        }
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
    /// and frees the in-flight mark, so a later load may ask again. The mark
    /// retires before the generation check, for the reason the folder landing
    /// states: a stale album landing must never leave the album marked loading.
    pub(in crate::app) fn handle_subsonic_album_tracks_fetched(
        &mut self,
        generation: SetupGeneration,
        album_id: &str,
        result: Result<Vec<mbv_subsonic::SubsonicTrack>, mbv_subsonic::SubsonicError>,
    ) {
        self.subsonic_music.clear_loading(album_id);
        if !self.subsonic_runtime.accepts(generation) {
            return;
        }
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
    /// play or an enqueue names the album its queue items carry. `listing` is
    /// the key the cache files the rows under, and `group` is the group the
    /// listing's queue items name, absent in the album-only shape. A listing
    /// the replaced setup outlived lands nothing.
    pub(in crate::app) fn handle_subsonic_album_rows_fetched(
        &mut self,
        generation: SetupGeneration,
        listing: String,
        group: Option<String>,
        albums: Vec<mbv_music_model::MusicAlbum>,
    ) {
        if !self.subsonic_runtime.accepts(generation) {
            return;
        }
        self.subsonic_music.store_album_rows(listing, group, albums);
    }

    /// Land one Filesystem library folder's group rows (change
    /// `add-filesystem-service`, task 8.2): the collection selector's rows. A
    /// failed read keeps any rows the cache holds and stays marked, so no frame
    /// retries it until a refresh of the destination clears it, and a read the
    /// folder list change outlived lands nothing. A failed read that Refresh
    /// started reports itself with an error toast (PR 1174 review; spec
    /// `filesystem-music-library` *Refresh rereads the shown content*).
    ///
    /// The in-flight mark retires before the generation check, so a read the
    /// folder list change outlived never leaves the folder marked loading for
    /// the rest of the session.
    pub(in crate::app) fn handle_filesystem_groups_fetched(
        &mut self,
        generation: SetupGeneration,
        library: &MusicLibraryRef,
        refresh: bool,
        result: Result<Vec<mbv_music_model::MusicGroup>, mbv_filesystem::FilesystemError>,
    ) {
        self.filesystem_music
            .clear_loading_groups(&library.library_id);
        if !self.filesystem_runtime.accepts(generation) {
            return;
        }
        match result {
            Ok(rows) => {
                self.filesystem_music
                    .clear_groups_failed(&library.library_id);
                // Each group is one level of the folder, so the landing queues
                // one level fill per group: the album artists of a browsed folder
                // resolve without a second read of the folder (change
                // `add-filesystem-service`, design D4).
                for group in &rows {
                    self.enqueue_level_artist_warmup(library, &group.id);
                }
                self.filesystem_music
                    .store_groups(library.library_id.clone(), rows);
            }
            Err(error) => {
                self.filesystem_music
                    .mark_groups_failed(&library.library_id);
                tracing::info!(
                    name: "music.filesystem_groups.failed",
                    target: "music",
                    library_id = %library.library_id,
                    error = %error,
                    "the folder read failed, so the collection selector keeps the rows it held"
                );
                if refresh {
                    self.flash("Refresh failed".to_string(), ToastSeverity::Error);
                }
            }
        }
    }

    /// Land one Filesystem album folder's track rows (change
    /// `add-filesystem-service`, task 8.2). A failed read keeps the rows the
    /// cache holds, so a refresh never blanks a painted tracklist, and marks
    /// the album failed, so no frame retries the read until a refresh of the
    /// album clears the mark. A failed read that Refresh started reports itself
    /// with an error toast (PR 1174 review; spec `filesystem-music-library`
    /// *Refresh rereads the shown content*). The in-flight mark retires before
    /// the generation check for the reason the group landing states: a stale
    /// read must never leave the album marked loading.
    pub(in crate::app) fn handle_filesystem_album_tracks_fetched(
        &mut self,
        generation: SetupGeneration,
        album: &str,
        refresh: bool,
        result: Result<Vec<mbv_music_model::MusicTrack>, mbv_filesystem::FilesystemError>,
    ) {
        self.filesystem_music.clear_loading(album);
        if !self.filesystem_runtime.accepts(generation) {
            return;
        }
        match result {
            Ok(rows) => {
                self.filesystem_music.clear_failed(album);
                self.filesystem_music.store_album(album.to_owned(), rows);
            }
            Err(error) => {
                self.filesystem_music.mark_failed(album);
                tracing::info!(
                    name: "music.filesystem_album_tracks.failed",
                    target: "music",
                    album,
                    error = %error,
                    "the album read failed, so the album keeps the rows it held and is not retried until its refresh"
                );
                if refresh {
                    self.flash("Refresh failed".to_string(), ToastSeverity::Error);
                }
            }
        }
    }

    /// Land one directory's plain-folder listing and cover (change
    /// `add-filesystem-service`, task 8.9).
    pub(in crate::app) fn handle_filesystem_folder_entries_fetched(
        &mut self,
        generation: SetupGeneration,
        dir: &str,
        refresh: bool,
        result: Result<
            (mbv_filesystem::FolderListing, Option<mbv_filesystem::Cover>),
            mbv_filesystem::FilesystemError,
        >,
    ) {
        self.filesystem_music.clear_folder_loading(dir);
        if !self.filesystem_runtime.accepts(generation) {
            return;
        }
        match result {
            Ok((listing, cover)) => {
                self.filesystem_music.clear_folder_failed(dir);
                self.filesystem_music
                    .store_folder_listing(dir.to_owned(), listing);
                self.filesystem_music
                    .store_covers(vec![(dir.to_owned(), cover)]);
            }
            Err(error) => {
                self.filesystem_music.mark_folder_failed(dir);
                tracing::info!(
                    name: "music.filesystem_folder_entries.failed",
                    target: "music",
                    dir,
                    error = %error,
                    "the folder read failed, so it keeps the entries it held until refreshed"
                );
                if refresh {
                    self.flash("Refresh failed".to_string(), ToastSeverity::Error);
                }
            }
        }
    }
}
