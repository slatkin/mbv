//! The Subsonic Music cache `App` carries (change `add-subsonic-service`,
//! design D2 and D3), split out of `app_struct.rs` along its own seam.
//!
//! Subsonic keeps its own entries: Emby's `album_tracks_cache` holds
//! `EmbyItem`s because its queue items are built from them, and this cache
//! holds the client's folder children and the neutral track rows its album
//! listing assembles. The reads in `app/music` map them at read time, so no
//! client of the cache ever sees a Subsonic DTO it did not fetch.

use indexmap::IndexMap;
use mbv_music_model::MusicAlbum;
use mbv_subsonic::{IndexChild, SubsonicTrack};

use super::fill_state::{MAX_ALBUM_TRACKS_CACHE, insert_capped};

/// The Subsonic Music cache: one music folder's `getIndexes` listing per
/// library, one assembled track listing per album, and the album rows of each
/// album-level listing the Client read.
#[derive(Debug, Default)]
pub(in crate::app) struct SubsonicMusicCache {
    /// Each music folder's `getIndexes` listing, keyed by the server's folder
    /// id: the collection selector's rows in the `["group", "album"]` shape. An
    /// entry is the folder's landed listing, so an empty one still says the
    /// folder's listing arrived.
    roots: std::collections::HashMap<String, Vec<IndexChild>>,
    /// Each album's assembled track listing, keyed by the album folder id and
    /// bounded at `MAX_ALBUM_TRACKS_CACHE` as Emby's cache is: an album folder
    /// holds disc sub-folders, so these lists are the heaviest rows the
    /// Service caches.
    albums: IndexMap<String, Vec<SubsonicTrack>>,
    /// Each album's track count, keyed by the album folder id: the level fill
    /// reads every album folder, and folder view reports no count of its own.
    track_counts: std::collections::HashMap<String, u32>,
    /// One album-level listing's album rows, keyed by the listing's own key: the
    /// group id in the `["group", "album"]` shape, and the library folder id in
    /// the album-only shape, whose one implicit group is the folder itself, so
    /// the album rows of two folders never overwrite each other. A queue item
    /// carries the album's name and cover, which only the folder entry that
    /// listed the album names (design D6, D12).
    groups: std::collections::HashMap<String, AlbumRowListing>,
    /// Albums whose listing is in flight, so a per-frame load starts no second
    /// request for the same album.
    loading: std::collections::HashSet<String>,
    /// Folders whose `getIndexes` listing is in flight, so a per-frame group
    /// list load starts no second request for the same folder.
    roots_loading: std::collections::HashSet<String>,
    /// Folders whose `getIndexes` listing failed: a frame starts no retry, and
    /// only a refresh clears the mark, so a hard failure never retries on
    /// every paint.
    roots_failed: std::collections::HashSet<String>,
}

/// One album-level listing the Client read: the rows it gave, and the group its
/// queue items name.
#[derive(Debug)]
struct AlbumRowListing {
    /// The group the listing was read for, absent in the album-only shape,
    /// whose queue items carry no group.
    group: Option<String>,
    /// The album folders the listing gave, each by its own folder id.
    rows: Vec<MusicAlbum>,
}

impl SubsonicMusicCache {
    /// The `getIndexes` listing of `folder_id`, while the cache holds one.
    #[must_use]
    pub(in crate::app) fn roots(&self, folder_id: &str) -> Option<&[IndexChild]> {
        self.roots.get(folder_id).map(Vec::as_slice)
    }

    /// Whether a `getIndexes` listing of `folder_id` is in flight.
    #[must_use]
    pub(in crate::app) fn is_loading_roots(&self, folder_id: &str) -> bool {
        self.roots_loading.contains(folder_id)
    }

    /// Record that a `getIndexes` listing of `folder_id` is in flight.
    pub(in crate::app) fn mark_loading_roots(&mut self, folder_id: &str) {
        self.roots_loading.insert(folder_id.to_owned());
    }

    /// Retire the in-flight mark of `folder_id`'s `getIndexes` listing,
    /// whether its listing landed or failed.
    pub(in crate::app) fn clear_loading_roots(&mut self, folder_id: &str) {
        self.roots_loading.remove(folder_id);
    }

    /// Whether `folder_id`'s `getIndexes` listing failed since the last
    /// refresh.
    #[must_use]
    pub(in crate::app) fn is_roots_failed(&self, folder_id: &str) -> bool {
        self.roots_failed.contains(folder_id)
    }

    /// Record that `folder_id`'s `getIndexes` listing failed, so no frame
    /// retries it.
    pub(in crate::app) fn mark_roots_failed(&mut self, folder_id: &str) {
        self.roots_failed.insert(folder_id.to_owned());
    }

    /// Clear `folder_id`'s failure mark, as its listing succeeding or a
    /// refresh of it does.
    pub(in crate::app) fn clear_roots_failed(&mut self, folder_id: &str) {
        self.roots_failed.remove(folder_id);
    }

    /// Take `roots` as `folder_id`'s listing, replacing the held one.
    pub(in crate::app) fn store_roots(&mut self, folder_id: String, roots: Vec<IndexChild>) {
        self.roots.insert(folder_id, roots);
    }

    /// Whether `folder_id`'s `getIndexes` listing has landed, a listing that
    /// named no group included: the cache holds an entry for the folder from
    /// then on, so a per-frame load starts no second request for it and a
    /// refresh replaces the entry.
    #[must_use]
    pub(in crate::app) fn roots_landed(&self, folder_id: &str) -> bool {
        self.roots.contains_key(folder_id)
    }

    /// `album_id`'s track count, once a level fill read its folder.
    #[must_use]
    pub(in crate::app) fn track_count(&self, album_id: &str) -> Option<u32> {
        self.track_counts.get(album_id).copied()
    }

    /// Take the `(album id, track count)` rows one level fill read.
    pub(in crate::app) fn store_track_counts(&mut self, counts: Vec<(String, u32)>) {
        self.track_counts.extend(counts);
    }

    /// `album_id`'s assembled tracks, while the cache holds them.
    #[must_use]
    pub(in crate::app) fn album_tracks(&self, album_id: &str) -> Option<&[SubsonicTrack]> {
        self.albums.get(album_id).map(Vec::as_slice)
    }

    /// Take `tracks` as `album_id`'s listing, replacing the held one.
    pub(in crate::app) fn store_album(&mut self, album_id: String, tracks: Vec<SubsonicTrack>) {
        insert_capped(&mut self.albums, MAX_ALBUM_TRACKS_CACHE, album_id, tracks);
    }

    /// `album_id`'s album row and the group its queue items name -- absent in
    /// the album-only shape: the folder entry that named the album. `None`
    /// while no listing named the album, so a caller that needs the name falls
    /// back to the facts it holds.
    #[must_use]
    pub(in crate::app) fn album_row(&self, album_id: &str) -> Option<(Option<&str>, &MusicAlbum)> {
        self.groups.values().find_map(|listing| {
            listing
                .rows
                .iter()
                .find(|row| row.id == album_id)
                .map(|row| (listing.group.as_deref(), row))
        })
    }

    /// The album folder ids the cache holds an album row for under
    /// `folder_id`: the folder's own rows in the album-only shape, whose one
    /// implicit group is the folder, plus the rows of every group the folder's
    /// `getIndexes` listing names. A group whose listing has not landed
    /// contributes nothing, and no album belongs to a folder whose listing the
    /// cache never read, so an album's folder is known only when a loaded
    /// listing placed it there.
    #[must_use]
    pub(in crate::app) fn folder_album_ids(&self, folder_id: &str) -> Vec<String> {
        let mut ids = Vec::new();
        if let Some(listing) = self.groups.get(folder_id) {
            ids.extend(listing.rows.iter().map(|row| row.id.clone()));
        }
        for entry in self.roots(folder_id).unwrap_or_default() {
            if let Some(listing) = self.groups.get(&entry.id) {
                ids.extend(listing.rows.iter().map(|row| row.id.clone()));
            }
        }
        ids
    }

    /// Take `rows` as the album rows of the listing keyed `listing`: a row
    /// replaces the one the same album had, and `group` is the group the
    /// listing's queue items name, absent in the album-only shape.
    pub(in crate::app) fn store_album_rows(
        &mut self,
        listing: String,
        group: Option<String>,
        rows: Vec<MusicAlbum>,
    ) {
        self.groups.insert(listing, AlbumRowListing { group, rows });
    }

    /// Whether a listing of `album_id` is in flight.
    #[must_use]
    pub(in crate::app) fn is_loading(&self, album_id: &str) -> bool {
        self.loading.contains(album_id)
    }

    /// Record that a listing of `album_id` is in flight.
    pub(in crate::app) fn mark_loading(&mut self, album_id: &str) {
        self.loading.insert(album_id.to_owned());
    }

    /// Retire `album_id`'s in-flight mark, whether its listing landed or
    /// failed.
    pub(in crate::app) fn clear_loading(&mut self, album_id: &str) {
        self.loading.remove(album_id);
    }

    /// Drop every folder listing, album listing, and album row this Service
    /// fetched: a replacement or a removal runs this, so no row of the old
    /// server survives the swap.
    pub(in crate::app) fn clear(&mut self) {
        self.roots.clear();
        self.albums.clear();
        self.track_counts.clear();
        self.groups.clear();
        self.loading.clear();
        self.roots_loading.clear();
        self.roots_failed.clear();
    }
}
