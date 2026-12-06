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
    /// id: the collection selector's rows in the `["group", "album"]` shape.
    roots: std::collections::HashMap<String, Vec<IndexChild>>,
    /// Each album's assembled track listing, keyed by the album folder id and
    /// bounded at `MAX_ALBUM_TRACKS_CACHE` as Emby's cache is: an album folder
    /// holds disc sub-folders, so these lists are the heaviest rows the
    /// Service caches.
    albums: IndexMap<String, Vec<SubsonicTrack>>,
    /// The album rows of each album-level listing the Client read, keyed by the
    /// group the listing was read for, and by `""` in the album-only shape,
    /// which has no group level. A queue item carries the album's name and
    /// cover, which only the folder entry that listed the album names (design
    /// D6, D12).
    groups: std::collections::HashMap<String, Vec<MusicAlbum>>,
    /// Albums whose listing is in flight, so a per-frame load starts no second
    /// request for the same album.
    loading: std::collections::HashSet<String>,
}

impl SubsonicMusicCache {
    /// The `getIndexes` listing of `folder_id`, while the cache holds one.
    #[must_use]
    pub(in crate::app) fn roots(&self, folder_id: &str) -> Option<&[IndexChild]> {
        self.roots.get(folder_id).map(Vec::as_slice)
    }

    /// Take `roots` as `folder_id`'s listing, replacing the held one.
    pub(in crate::app) fn store_roots(&mut self, folder_id: String, roots: Vec<IndexChild>) {
        self.roots.insert(folder_id, roots);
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

    /// `album_id`'s album row and the group it was listed under -- the empty
    /// string in the album-only shape: the folder entry that named the album.
    /// `None` while no listing named the album, so a caller that needs the name
    /// falls back to the facts it holds.
    #[must_use]
    pub(in crate::app) fn album_row(&self, album_id: &str) -> Option<(&str, &MusicAlbum)> {
        self.groups.iter().find_map(|(group, rows)| {
            rows.iter()
                .find(|row| row.id == album_id)
                .map(|row| (group.as_str(), row))
        })
    }

    /// Take `rows` as the album rows of one listing: a row replaces the one the
    /// same album had, and `group` is the group the listing was read for,
    /// absent in the album-only shape.
    pub(in crate::app) fn store_album_rows(
        &mut self,
        group: Option<String>,
        rows: Vec<MusicAlbum>,
    ) {
        self.groups.insert(group.unwrap_or_default(), rows);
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
        self.groups.clear();
        self.loading.clear();
    }
}
