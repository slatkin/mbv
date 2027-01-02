//! The folder-backed Music landings (change `add-subsonic-service`, tasks 9.2 to
//! 9.4; change `add-filesystem-service`, task 8.2): the folder listing the
//! collection selector shows, the startup warm-up's group entries, one album's
//! assembled tracks, and the album rows the play and enqueue arms name. They sit in their own child module so
//! `event.rs` stays within its line ceiling, as the Audiobookshelf landings
//! do.
//!
//! Every landing drops a result the replaced setup outlived, so no row of an
//! old server survives the swap.

use std::path::{Path, PathBuf};

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::music::music_level_key;
use crate::app::state::events::{FilesystemMutationNotice, MusicEvent};
use mbv_core::service_runtime::SetupGeneration;
use mbv_music_model::MusicLibraryRef;
use mbv_ui_model::filesystem::FilesystemEntryKind;

/// A completed single-item Filesystem rename (change
/// `filesystem-item-rename-delete`, task 2.3, design D6): the old path, the
/// new path, and the entry kind, carried explicitly so no caller infers the
/// old path from a batch's first entry.
#[derive(Clone, Copy)]
struct FilesystemRename<'a> {
    old_path: &'a Path,
    new_path: &'a Path,
    kind: FilesystemEntryKind,
}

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

    /// Land one Filesystem rename mutation (change `filesystem-item-rename-delete`,
    /// task 2.3, design D3/D6): the disk operation completed on a worker thread.
    /// A result the folder list change outlived lands nothing. On success the
    /// D6 cache invalidation and refresh runs for every readable library that
    /// contains the old path, a `FilesystemMutationNotice` is recorded for the
    /// GUI, and an info toast confirms the rename. On failure nothing moved on
    /// disk, so a structured warning is logged and an error toast flashes.
    pub(in crate::app) fn handle_filesystem_renamed(&mut self, ev: MusicEvent) {
        let MusicEvent::FilesystemRenamed {
            generation,
            target,
            result,
        } = ev
        else {
            // Documented no-op: the dispatch arm only routes this variant here.
            return;
        };
        if !self.filesystem_runtime.accepts(generation) {
            return;
        }
        match result {
            Ok(new_path) => {
                let old_path = PathBuf::from(&target.path);
                let libraries = self.apply_filesystem_mutation_d6_batch(
                    std::slice::from_ref(&old_path),
                    Some(FilesystemRename {
                        old_path: &old_path,
                        new_path: &new_path,
                        kind: target.kind,
                    }),
                );
                self.pending_filesystem_mutation_notices
                    .push(FilesystemMutationNotice {
                        libraries,
                        deleted: Vec::new(),
                        renamed: Some((old_path, new_path.clone())),
                    });
                let name = new_path.file_name().map_or_else(
                    || new_path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                self.flash(format!("Renamed to '{name}'"), ToastSeverity::Success);
            }
            Err(error) => {
                tracing::warn!(
                    name: "music.filesystem_renamed.failed",
                    target: "music",
                    path = %target.path,
                    error = %error,
                    "the rename failed, so no cache changes"
                );
                self.flash(format!("Rename failed: {error}"), ToastSeverity::Error);
            }
        }
    }

    /// Land one Filesystem Trash mutation (change `filesystem-item-rename-delete`,
    /// task 2.3, design D3/D6). A result the folder list change outlived lands
    /// nothing. A pre-move `Err` means nothing moved on disk: a structured
    /// warning is logged and an error toast flashes. On `Ok(outcome)`, the D6
    /// cache invalidation and refresh runs for every trashed path (even when
    /// some failed), a `FilesystemMutationNotice` is recorded for the GUI, and
    /// either an error toast reports the failures or an info toast confirms
    /// the move. Existing Bound queue slots are untouched in all cases.
    pub(in crate::app) fn handle_filesystem_deleted(&mut self, ev: MusicEvent) {
        let MusicEvent::FilesystemDeleted {
            generation,
            targets,
            result,
        } = ev
        else {
            // Documented no-op: the dispatch arm only routes this variant here.
            return;
        };
        if !self.filesystem_runtime.accepts(generation) {
            return;
        }
        match result {
            Ok(outcome) => {
                if !outcome.trashed.is_empty() {
                    let libraries = self.apply_filesystem_mutation_d6_batch(&outcome.trashed, None);
                    self.pending_filesystem_mutation_notices
                        .push(FilesystemMutationNotice {
                            libraries,
                            deleted: outcome.trashed.clone(),
                            renamed: None,
                        });
                }
                if !outcome.failed.is_empty() {
                    for (path, error) in &outcome.failed {
                        tracing::warn!(
                            name: "music.filesystem_deleted.path_failed",
                            target: "music",
                            path = %path.display(),
                            error = %error,
                            "one Trash move failed"
                        );
                    }
                    let count = outcome.failed.len();
                    self.flash(
                        format!(
                            "Could not move {count} item{} to Trash",
                            if count == 1 { "" } else { "s" }
                        ),
                        ToastSeverity::Error,
                    );
                } else if !outcome.trashed.is_empty() {
                    let count = outcome.trashed.len();
                    self.flash(
                        format!(
                            "Moved {count} item{} to Trash",
                            if count == 1 { "" } else { "s" }
                        ),
                        ToastSeverity::Success,
                    );
                }
            }
            Err(error) => {
                tracing::warn!(
                    name: "music.filesystem_deleted.failed",
                    target: "music",
                    targets = targets.len(),
                    error = %error,
                    "the Trash batch failed before anything moved"
                );
                self.flash(
                    format!("Move to Trash failed: {error}"),
                    ToastSeverity::Error,
                );
            }
        }
    }

    /// Run the D6 cache invalidation and refresh once per readable library
    /// across the whole `changed_paths` batch (change
    /// `filesystem-item-rename-delete`, task 2.3, design D6), so a multi-item
    /// Trash scans each cache map once per library instead of once per path.
    /// `rename` carries the old path, new path, and target kind when the
    /// mutation was a single-item rename. Answers the ids of the readable
    /// libraries that contain at least one changed path, for the mutation
    /// notice.
    fn apply_filesystem_mutation_d6_batch(
        &mut self,
        changed_paths: &[PathBuf],
        rename: Option<FilesystemRename<'_>>,
    ) -> Vec<String> {
        let mut libraries = Vec::new();
        for index in 0..self.filesystem_music_folder_count() {
            let Some(library) = self.filesystem_music_library_ref(index) else {
                continue;
            };
            let root = Path::new(&library.library_id);
            let matching: Vec<&Path> = changed_paths
                .iter()
                .map(PathBuf::as_path)
                .filter(|path| path.starts_with(root))
                .collect();
            if matching.is_empty() {
                continue;
            }
            libraries.push(library.library_id.clone());
            self.apply_filesystem_d6_for_library(&library, &matching, rename);
        }
        libraries
    }

    /// The D6 steps for one batch of changed paths in one readable library
    /// (change `filesystem-item-rename-delete`, task 2.3, design D6). The held
    /// rows stay painted until each reread lands.
    fn apply_filesystem_d6_for_library(
        &mut self,
        library: &MusicLibraryRef,
        changed_paths: &[&Path],
        rename: Option<FilesystemRename<'_>>,
    ) {
        // Collect the loaded folder listings under a renamed path before
        // forgetting them, so the rename can fetch their new paths.
        let loaded_under_renamed: Vec<String> = match rename {
            Some(rename) => self
                .filesystem_music
                .loaded_folder_dirs_under(rename.old_path),
            None => Vec::new(),
        };

        let mut forget_paths: Vec<&Path> = changed_paths.to_vec();
        if let Some(rename) = rename {
            forget_paths.push(rename.new_path);
        }

        // Step 1: Forget what is gone, at or under every changed path and the
        // new path of a rename, in one pass across the cache maps.
        let covers = self.filesystem_music.forget_at_or_under_many(&forget_paths);
        self.drop_filesystem_cover_images(&covers);

        // Step 2: Reread each cached album that is an ancestor of a changed
        // path. Every other track list stays as it is.
        for album in self
            .filesystem_music
            .cached_album_ancestors_of_many(&forget_paths)
        {
            self.music_refetch_album_tracks(library, &album);
        }

        // Step 3: Level fill for each unique affected level, plus the renamed
        // group's new path. Every other level stays Filled.
        let mut levels: Vec<String> = Vec::new();
        let mut seen_levels: std::collections::HashSet<String> = std::collections::HashSet::new();
        for path in changed_paths {
            if let Some(level) = self.filesystem_affected_level(library, path)
                && seen_levels.insert(level.clone())
            {
                levels.push(level);
            }
        }
        let mut refresh_levels = levels.clone();
        if let Some(rename) = rename {
            let new_level = match rename.kind {
                // A renamed folder warms its new path as a group level only
                // when the old path was itself a cached group folder; an album
                // folder inside a group is not a group level (PR 1178 review).
                FilesystemEntryKind::Directory => {
                    let old_was_group = self
                        .filesystem_music
                        .groups(&library.library_id)
                        .is_some_and(|groups| {
                            groups
                                .iter()
                                .any(|group| Path::new(&group.id) == rename.old_path)
                        });
                    old_was_group.then(|| rename.new_path.to_string_lossy().into_owned())
                }
                FilesystemEntryKind::File => {
                    self.filesystem_affected_level(library, rename.new_path)
                }
            };
            if let Some(level) = new_level
                && seen_levels.insert(level.clone())
            {
                refresh_levels.push(level);
            }
        }
        for level in &refresh_levels {
            self.refresh_one_filesystem_level(library, level);
        }

        // Step 4: Groups refetch in the group shape, which keeps the held
        // groups until the new ones land.
        if !self.filesystem_album_only_for(&library.library_id) {
            self.music_refetch_groups(library);
        }

        // Step 5: Folder listings. Refetch each unique loaded parent folder of
        // a changed path and every loaded listing at or under each affected
        // level.
        let mut dirs_to_refetch: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        for path in changed_paths {
            if let Some(parent) = path.parent() {
                let parent_str = parent.to_string_lossy().into_owned();
                if self.filesystem_music.folder_listing(&parent_str).is_some() {
                    dirs_to_refetch.insert(parent_str);
                }
            }
        }
        for level in &levels {
            for dir in self
                .filesystem_music
                .loaded_folder_dirs_under(Path::new(level))
            {
                dirs_to_refetch.insert(dir);
            }
        }
        // For a renamed folder, also fetch the new path of each listing that
        // was loaded under the old one, so open folders stay filled.
        if let Some(rename) = rename {
            for dir in &loaded_under_renamed {
                if let Ok(relative) = Path::new(dir).strip_prefix(rename.old_path) {
                    let new_dir = rename.new_path.join(relative);
                    dirs_to_refetch.insert(new_dir.to_string_lossy().into_owned());
                }
            }
            if let Some(parent) = rename.new_path.parent() {
                let parent_str = parent.to_string_lossy().into_owned();
                if self.filesystem_music.folder_listing(&parent_str).is_some() {
                    dirs_to_refetch.insert(parent_str);
                }
            }
        }
        for dir in dirs_to_refetch {
            self.refetch_filesystem_folder_entries(library, &dir);
        }
    }

    /// The affected level of `path` in `library` (change
    /// `filesystem-item-rename-delete`, task 2.3, design D6): the library root
    /// in the album-only shape, else the cached group folder that equals or is
    /// an ancestor of the path. A path directly under the root of a group-shape
    /// library has no affected level unless it is a group folder itself.
    fn filesystem_affected_level(&self, library: &MusicLibraryRef, path: &Path) -> Option<String> {
        if self.filesystem_album_only_for(&library.library_id) {
            return Some(library.library_id.clone());
        }
        self.filesystem_music
            .groups(&library.library_id)?
            .iter()
            .find(|group| path.starts_with(Path::new(&group.id)))
            .map(|group| group.id.clone())
    }

    /// Do what `refresh_filesystem_level_fills` does for one level (change
    /// `filesystem-item-rename-delete`, task 2.3, design D6): remove its
    /// `album_artist_levels` entry, take the covers under it and evict their
    /// images, and queue its fill again.
    fn refresh_one_filesystem_level(&mut self, library: &MusicLibraryRef, level: &str) {
        self.album_artist_levels
            .remove(&music_level_key(library, level));
        let covers = self.filesystem_music.take_covers_under(Path::new(level));
        self.drop_filesystem_cover_images(&covers);
        self.enqueue_level_artist_warmup(library, level);
    }
}
