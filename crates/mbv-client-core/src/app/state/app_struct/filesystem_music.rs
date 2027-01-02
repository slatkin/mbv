//! The Filesystem Music cache `App` carries (change `add-filesystem-service`,
//! design D4), split out of `app_struct.rs` along its own seam.
//!
//! A Filesystem library is a folder on this machine, so every row is read from
//! the disk on a worker thread and lands here. An id is the row's own absolute
//! path, not the path relative to the library root the folder mapping answers:
//! one `MusicKey` names a row across every library, so two folders that hold an
//! album of the same name in two libraries must never share one key.

use indexmap::IndexMap;
use mbv_music_model::{MusicGroup, MusicTrack};

use super::fill_state::{MAX_ALBUM_TRACKS_CACHE, insert_capped};
use crate::app::state::service_setup::FilesystemMusicReads;

/// The Filesystem Music seam: the folder reads a Music destination makes and the
/// rows they land. One library folder's group rows sit per library, one album
/// folder's track rows per album, and the marks the browse's per-frame loads
/// read.
#[derive(Debug)]
pub(in crate::app) struct FilesystemMusic {
    /// The disk reads every worker runs, so no read touches the core thread.
    reads: FilesystemMusicReads,
    /// Each library folder's group rows, keyed by the folder's absolute path. A
    /// group's id is the group folder's absolute path.
    groups: std::collections::HashMap<String, Vec<MusicGroup>>,
    /// Each album folder's track rows, keyed by the album folder's absolute
    /// path and bounded at `MAX_ALBUM_TRACKS_CACHE` as Emby's cache is: an
    /// album folder holds disc sub-folders, so these lists are the heaviest rows
    /// the Service caches.
    albums: IndexMap<String, Vec<MusicTrack>>,
    /// Each album's track count, keyed by the album folder's absolute path: the
    /// level fill reads every album folder, and folder view reports no count.
    track_counts: std::collections::HashMap<String, u32>,
    /// Each album's cover, keyed by the album folder's absolute path (change
    /// `add-filesystem-service`, task 8.4). An album with no cover holds `None`,
    /// which records the miss: the row and the Hero paint the placeholder and
    /// read no folder again until the album's list is reloaded. The level fill
    /// resolves it off the core thread, because the folder and image reads never
    /// run there.
    covers: std::collections::HashMap<String, Option<mbv_filesystem::Cover>>,
    /// Album folders whose track read is in flight, so a per-frame load starts
    /// no second read of the same folder.
    loading: std::collections::HashSet<String>,
    /// Album folders whose track read failed: a frame starts no retry, and only
    /// a refresh of the album clears the mark, so a hard failure never retries
    /// on every paint.
    failed: std::collections::HashSet<String>,
    /// Library folders whose group read is in flight, so a per-frame group load
    /// starts no second read of the same folder.
    groups_loading: std::collections::HashSet<String>,
    /// Library folders whose group read failed: a frame starts no retry, and
    /// only a refresh clears the mark, so a hard failure never retries on every
    /// paint.
    groups_failed: std::collections::HashSet<String>,
    /// Plain folder view listings, keyed by each directory's absolute path.
    folder_listings: std::collections::HashMap<String, mbv_filesystem::FolderListing>,
    /// Directories whose plain folder listing read is in flight.
    folder_loading: std::collections::HashSet<String>,
    /// Directories whose plain folder listing read failed since the last
    /// refresh.
    folder_failed: std::collections::HashSet<String>,
    /// The serial of the newest play intent (change `add-filesystem-service`,
    /// task 8.6): a play reads its album folders off the core thread, so the
    /// block a slower first play built is dropped once a later play has taken a
    /// serial of its own.
    play_serial: u64,
}

impl FilesystemMusic {
    /// The seam over `reads`: a destination reads from the disk through it.
    #[must_use]
    pub(in crate::app) fn new(reads: FilesystemMusicReads) -> Self {
        Self {
            reads,
            groups: std::collections::HashMap::new(),
            albums: IndexMap::new(),
            track_counts: std::collections::HashMap::new(),
            covers: std::collections::HashMap::new(),
            loading: std::collections::HashSet::new(),
            failed: std::collections::HashSet::new(),
            groups_loading: std::collections::HashSet::new(),
            groups_failed: std::collections::HashSet::new(),
            folder_listings: std::collections::HashMap::new(),
            folder_loading: std::collections::HashSet::new(),
            folder_failed: std::collections::HashSet::new(),
            play_serial: 0,
        }
    }

    /// The reads a worker holds while it runs.
    #[must_use]
    pub(in crate::app) fn reads(&self) -> FilesystemMusicReads {
        self.reads.clone()
    }

    /// The group rows of the library folder `library`, while the cache holds
    /// them.
    #[must_use]
    pub(in crate::app) fn groups(&self, library: &str) -> Option<&[MusicGroup]> {
        self.groups.get(library).map(Vec::as_slice)
    }

    /// Whether the group read of `library` is in flight.
    #[must_use]
    pub(in crate::app) fn is_loading_groups(&self, library: &str) -> bool {
        self.groups_loading.contains(library)
    }

    /// Record that the group read of `library` is in flight.
    pub(in crate::app) fn mark_loading_groups(&mut self, library: &str) {
        self.groups_loading.insert(library.to_owned());
    }

    /// Retire the in-flight mark of `library`'s group read, whether its rows
    /// landed or the read failed.
    pub(in crate::app) fn clear_loading_groups(&mut self, library: &str) {
        self.groups_loading.remove(library);
    }

    /// Whether `library`'s group read failed since the last refresh.
    #[must_use]
    pub(in crate::app) fn is_groups_failed(&self, library: &str) -> bool {
        self.groups_failed.contains(library)
    }

    /// Record that `library`'s group read failed, so no frame retries it.
    pub(in crate::app) fn mark_groups_failed(&mut self, library: &str) {
        self.groups_failed.insert(library.to_owned());
    }

    /// Clear `library`'s failure mark, as its read succeeding or a refresh of
    /// it does.
    pub(in crate::app) fn clear_groups_failed(&mut self, library: &str) {
        self.groups_failed.remove(library);
    }

    /// Drop every listing the Service holds, with the in-flight and failed marks
    /// (PR 1174 review). A disabled Service holds none of them. The play serial
    /// stays, so a play still in flight keeps its place in the order.
    pub(in crate::app) fn clear_listings(&mut self) {
        self.groups.clear();
        self.albums.clear();
        self.track_counts.clear();
        self.covers.clear();
        self.loading.clear();
        self.failed.clear();
        self.groups_loading.clear();
        self.groups_failed.clear();
        self.folder_listings.clear();
        self.folder_loading.clear();
        self.folder_failed.clear();
    }

    /// Take `rows` as `library`'s group rows, replacing the held ones.
    pub(in crate::app) fn store_groups(&mut self, library: String, rows: Vec<MusicGroup>) {
        self.groups.insert(library, rows);
    }

    /// Whether `library`'s group read has landed, a read that named no group
    /// included: the cache holds an entry for the folder from then on, so a
    /// per-frame load starts no second read of it and a refresh replaces the
    /// entry.
    #[must_use]
    pub(in crate::app) fn groups_landed(&self, library: &str) -> bool {
        self.groups.contains_key(library)
    }

    /// `album`'s track count, once a level fill read its folder.
    #[must_use]
    pub(in crate::app) fn track_count(&self, album: &str) -> Option<u32> {
        self.track_counts.get(album).copied()
    }

    /// Take the `(album path, track count)` rows one level fill read.
    pub(in crate::app) fn store_track_counts(&mut self, counts: Vec<(String, u32)>) {
        self.track_counts.extend(counts);
    }

    /// `album`'s cover, while the last read of the album recorded one: the row
    /// and the Hero read it here, so neither touches the disk. An album with no
    /// cover records the miss, which answers `None` as an unread album does.
    #[must_use]
    pub(in crate::app) fn cover(&self, album: &str) -> Option<&mbv_filesystem::Cover> {
        self.covers.get(album).and_then(Option::as_ref)
    }

    /// Take the `(album path, cover)` rows one level fill read: an album with no
    /// cover stores its miss, so no later frame reads the folder again.
    pub(in crate::app) fn store_covers(
        &mut self,
        covers: Vec<(String, Option<mbv_filesystem::Cover>)>,
    ) {
        self.covers.extend(covers);
    }

    /// Take the covers of the albums under `level` out of the cache and answer
    /// them, so the caller drops the image entries they name (PR 1174 review). A
    /// level fill answers every album of its level again.
    pub(in crate::app) fn take_covers_under(
        &mut self,
        level: &std::path::Path,
    ) -> Vec<mbv_filesystem::Cover> {
        let albums: Vec<String> = self
            .covers
            .keys()
            .filter(|album| std::path::Path::new(album).starts_with(level))
            .cloned()
            .collect();
        albums
            .iter()
            .filter_map(|album| self.covers.remove(album))
            .flatten()
            .collect()
    }

    /// `album`'s track rows, while the cache holds them.
    #[must_use]
    pub(in crate::app) fn album_tracks(&self, album: &str) -> Option<&[MusicTrack]> {
        self.albums.get(album).map(Vec::as_slice)
    }

    /// Take `tracks` as `album`'s rows, replacing the held ones.
    pub(in crate::app) fn store_album(&mut self, album: String, tracks: Vec<MusicTrack>) {
        insert_capped(&mut self.albums, MAX_ALBUM_TRACKS_CACHE, album, tracks);
    }

    /// Whether a read of `album` is in flight.
    #[must_use]
    pub(in crate::app) fn is_loading(&self, album: &str) -> bool {
        self.loading.contains(album)
    }

    /// Record that a read of `album` is in flight.
    pub(in crate::app) fn mark_loading(&mut self, album: &str) {
        self.loading.insert(album.to_owned());
    }

    /// Retire `album`'s in-flight mark, whether its rows landed or the read
    /// failed.
    pub(in crate::app) fn clear_loading(&mut self, album: &str) {
        self.loading.remove(album);
    }

    /// Whether `album`'s track read failed since the last refresh of it.
    #[must_use]
    pub(in crate::app) fn is_failed(&self, album: &str) -> bool {
        self.failed.contains(album)
    }

    /// Record that `album`'s track read failed, so no frame retries it.
    pub(in crate::app) fn mark_failed(&mut self, album: &str) {
        self.failed.insert(album.to_owned());
    }

    /// Clear `album`'s failure mark, as a refresh of the album does.
    pub(in crate::app) fn clear_failed(&mut self, album: &str) {
        self.failed.remove(album);
    }

    /// The serial a new play intent takes: every later play answers a different
    /// serial, so the landing of an earlier play can tell it was overtaken.
    pub(in crate::app) fn next_play_serial(&mut self) -> u64 {
        self.play_serial = self.play_serial.wrapping_add(1);
        self.play_serial
    }

    /// Whether the play `serial` still names the newest play intent, so the
    /// block it built may replace the queue.
    #[must_use]
    pub(in crate::app) fn accepts_play(&self, serial: u64) -> bool {
        serial == self.play_serial
    }

    /// Drop every row and mark the seam holds: a folder list change runs this,
    /// so no row of a folder the user removed survives the change. The reads
    /// stay, and the play serial moves on, so a block read for the folders that
    /// changed places nothing.
    pub(in crate::app) fn clear(&mut self) {
        self.clear_listings();
        self.play_serial = self.play_serial.wrapping_add(1);
    }

    /// Plain folder listing cached for `dir`.
    #[must_use]
    pub(in crate::app) fn folder_listing(
        &self,
        dir: &str,
    ) -> Option<&mbv_filesystem::FolderListing> {
        self.folder_listings.get(dir)
    }

    /// Store one directory's plain folder listing.
    pub(in crate::app) fn store_folder_listing(
        &mut self,
        dir: String,
        listing: mbv_filesystem::FolderListing,
    ) {
        self.folder_listings.insert(dir, listing);
    }

    /// Whether a plain folder read of `dir` is in flight.
    #[must_use]
    pub(in crate::app) fn is_folder_loading(&self, dir: &str) -> bool {
        self.folder_loading.contains(dir)
    }

    /// Record that a plain folder read of `dir` is in flight.
    pub(in crate::app) fn mark_folder_loading(&mut self, dir: &str) {
        self.folder_loading.insert(dir.to_owned());
    }

    /// Retire `dir`'s in-flight mark.
    pub(in crate::app) fn clear_folder_loading(&mut self, dir: &str) {
        self.folder_loading.remove(dir);
    }

    /// Whether `dir`'s plain folder read failed since the last refresh.
    #[must_use]
    pub(in crate::app) fn is_folder_failed(&self, dir: &str) -> bool {
        self.folder_failed.contains(dir)
    }

    /// Record that `dir`'s plain folder read failed.
    pub(in crate::app) fn mark_folder_failed(&mut self, dir: &str) {
        self.folder_failed.insert(dir.to_owned());
    }

    /// Clear `dir`'s failure mark.
    pub(in crate::app) fn clear_folder_failed(&mut self, dir: &str) {
        self.folder_failed.remove(dir);
    }

    /// Every loaded plain-folder directory path sitting at or under `root`.
    #[must_use]
    pub(in crate::app) fn loaded_folder_dirs_under(&self, root: &std::path::Path) -> Vec<String> {
        self.folder_listings
            .keys()
            .filter(|dir| std::path::Path::new(dir).starts_with(root))
            .cloned()
            .collect()
    }

    /// Forget every cached entry keyed at or under any path in `paths`
    /// (change `filesystem-item-rename-delete`, task 2.3, design D6): the
    /// album track lists, track counts, covers, folder listings, and failure
    /// marks of the paths a rename or Trash move removed. Scans each map once
    /// across the whole batch. Answers the removed covers so the caller evicts
    /// the image entries they name. The in-flight marks stay: a read already
    /// running lands fresh rows under the change counter.
    pub(in crate::app) fn forget_at_or_under_many(
        &mut self,
        paths: &[&std::path::Path],
    ) -> Vec<mbv_filesystem::Cover> {
        if paths.is_empty() {
            return Vec::new();
        }
        // A `HashSet` dedups keys that appear in more than one map, so each
        // key is removed once while every removed `Cover` is still collected.
        let keyed: std::collections::HashSet<String> = self
            .albums
            .keys()
            .chain(self.track_counts.keys())
            .chain(self.covers.keys())
            .chain(self.folder_listings.keys())
            .chain(self.failed.iter())
            .chain(self.folder_failed.iter())
            .filter(|key| {
                let key_path = std::path::Path::new(key);
                paths.iter().any(|path| key_path.starts_with(path))
            })
            .cloned()
            .collect();
        let mut removed_covers = Vec::new();
        for key in keyed {
            self.albums.shift_remove(&key);
            self.track_counts.remove(&key);
            if let Some(cover) = self.covers.remove(&key).flatten() {
                removed_covers.push(cover);
            }
            self.folder_listings.remove(&key);
            self.failed.remove(&key);
            self.folder_failed.remove(&key);
        }
        removed_covers
    }

    /// Every cached album folder path that is an ancestor of at least one path
    /// in `paths` (change `filesystem-item-rename-delete`, task 2.3, design
    /// D6): the albums whose own folder contains a changed path, so their
    /// track lists a rename or Trash move inside them invalidates. A changed
    /// path itself is not an ancestor of itself; a cached album at a changed
    /// path was already forgotten by [`Self::forget_at_or_under_many`].
    #[must_use]
    pub(in crate::app) fn cached_album_ancestors_of_many(
        &self,
        paths: &[&std::path::Path],
    ) -> Vec<String> {
        if paths.is_empty() {
            return Vec::new();
        }
        self.albums
            .keys()
            .filter(|album| {
                let album_path = std::path::Path::new(album);
                paths
                    .iter()
                    .any(|path| album_path != *path && path.starts_with(album_path))
            })
            .cloned()
            .collect()
    }
}
