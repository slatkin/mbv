//! The Music reads themselves (add-subsonic-service D2): one exhaustive
//! `match` per read on the Service that owns the library or the row, and one
//! arm per Service. Emby maps its own cached items, Subsonic its own listings,
//! and Filesystem the folder reads its cache holds (change
//! `add-filesystem-service`, task 8.2); Audiobookshelf holds no Music library
//! and answers nothing.

use crate::app::App;
use mbv_music_model::{MusicGroup, MusicKey, MusicLibraryRef, MusicTrack};
use mbv_queue::ServiceKind;
use mbv_ui_model::browse::BrowseLevel;
use std::collections::HashMap;

impl App {
    /// The group rows of `library`: the collection selector's catalog. Emby
    /// maps the items of the library's own group level and Subsonic its folder
    /// listing. A stale library identity answers no rows and logs nothing,
    /// because the reads run per painted frame.
    #[must_use]
    pub fn music_groups(&self, library: &MusicLibraryRef) -> Vec<MusicGroup> {
        match library.service {
            ServiceKind::Emby => self.emby_music_groups(library),
            // Audiobookshelf holds books and podcasts and never a Music
            // library, so it has no group level to read. A Filesystem
            // library's group rows are the folder read the cache holds, or the
            // one implicit group of the album-only shape.
            ServiceKind::Audiobookshelf => Vec::new(),
            ServiceKind::Filesystem => self.filesystem_music_groups(library),
            ServiceKind::Subsonic => self.subsonic_music_groups(library),
        }
    }

    /// The album `album`'s cover on this machine (change
    /// `add-filesystem-service`, design D4): the folder image the level fill
    /// resolved, the picture its first track carries, or nothing while the album
    /// records its miss. The read is the cache's alone, so the row and the Hero
    /// paint from it and no folder is read on the core thread.
    #[must_use]
    pub fn filesystem_album_cover(&self, album: &str) -> Option<&mbv_filesystem::Cover> {
        self.filesystem_music.cover(album)
    }

    /// This machine's Filesystem label (change `add-filesystem-service`, design
    /// D4, D5): the `origin` a queue item of this machine carries, and the label
    /// a row's art compares it with.
    #[must_use]
    pub fn filesystem_origin(&self) -> &'static str {
        crate::app::music::filesystem::this_machine()
    }

    /// The tracks of the album a `MusicKey` addresses, as its Service cached
    /// them. Emby maps the cached `EmbyItem` track list of the open album; an
    /// album whose list has not landed answers no tracks.
    #[must_use]
    pub fn music_album_tracks(&self, key: &MusicKey) -> Vec<MusicTrack> {
        match key.service {
            ServiceKind::Emby => self.emby_music_album_tracks(key),
            // Audiobookshelf caches no album tracks: its books carry chapters.
            // A Filesystem album's tracks come from its folder read.
            ServiceKind::Audiobookshelf => Vec::new(),
            ServiceKind::Filesystem => self
                .filesystem_music
                .album_tracks(&key.id)
                .map_or_else(Vec::new, <[MusicTrack]>::to_vec),
            ServiceKind::Subsonic => self.subsonic_music_album_tracks(key),
        }
    }

    /// Whether the album a `MusicKey` addresses has landed its track list in
    /// the Service cache, even when the list holds no track (change
    /// `artist-page-album-sections` design D4). A list still loading, or queued,
    /// has not landed, and neither has an Emby album whose first load failed:
    /// its cached empty list is the failure, not a landing.
    #[must_use]
    pub fn music_album_landed(&self, key: &MusicKey) -> bool {
        match key.service {
            ServiceKind::Emby => {
                self.album_tracks(&key.id).is_some() && !self.album_tracks_failed.contains(&key.id)
            }
            // Audiobookshelf caches no album tracks, so none is ever pending.
            // A Filesystem album has landed once its folder read stored its
            // rows.
            ServiceKind::Audiobookshelf => true,
            ServiceKind::Filesystem => self.filesystem_music.album_tracks(&key.id).is_some(),
            ServiceKind::Subsonic => self.subsonic_music.album_tracks(&key.id).is_some(),
        }
    }

    /// Whether the album a `MusicKey` addresses still owes its track listing:
    /// the fetch is in flight, or it waits in the bounded fan-out's queue for a
    /// slot (design D3), so a caller that must not settle early — Find in
    /// Library's track landing — reads `true` from the first tick, while an
    /// album page already holds every slot the fan-out allows. A Subsonic
    /// album's own listing starts at once, so its in-flight mark is the whole
    /// answer.
    #[must_use]
    pub fn music_album_tracks_loading(&self, key: &MusicKey) -> bool {
        match key.service {
            ServiceKind::Emby => {
                self.album_tracks_loading(&key.id)
                    || self.pending_album_track_fetches.contains(&key.id)
            }
            // Audiobookshelf caches no album tracks. A Filesystem album owes
            // its list for as long as its folder read runs.
            ServiceKind::Audiobookshelf => false,
            ServiceKind::Filesystem => self.filesystem_music.is_loading(&key.id),
            ServiceKind::Subsonic => self.subsonic_music.is_loading(&key.id),
        }
    }

    /// The track count of an album whose row carries none: a Subsonic album's,
    /// once its level fill read the album folder.
    #[must_use]
    pub fn music_album_track_count(&self, key: &MusicKey) -> Option<u32> {
        match key.service {
            ServiceKind::Subsonic => self.subsonic_music.track_count(&key.id),
            // An Emby album row carries its own count, and Audiobookshelf
            // holds no album.
            ServiceKind::Emby | ServiceKind::Audiobookshelf => None,
            ServiceKind::Filesystem => self.filesystem_music.track_count(&key.id),
        }
    }

    /// The album-artist rows of `library`'s Service cache, keyed by the bare
    /// album id the grouped plan reads. The cache holds one row per album of
    /// the Service — an album id is unique inside its Service — so the ref
    /// only selects the Service, and only a live library answers rows.
    #[must_use]
    pub fn music_album_artists(&self, library: &MusicLibraryRef) -> HashMap<String, String> {
        match library.service {
            ServiceKind::Emby => self.emby_music_album_artists(library),
            // Audiobookshelf fills no album-artist rows. The Filesystem level
            // fill votes over the tags it read, as the Subsonic fill does.
            ServiceKind::Audiobookshelf => HashMap::new(),
            ServiceKind::Filesystem => self.filesystem_music_album_artists(library),
            ServiceKind::Subsonic => self.subsonic_music_album_artists(library),
        }
    }

    /// Whether `library`'s group listing has landed, so a per-frame load starts
    /// no request for it: an Emby library's groups arrive with its own library
    /// load and an Audiobookshelf library holds none, so both are settled; a
    /// Subsonic library reads its folder's `getIndexes` listing in the
    /// `["group", "album"]` shape, and a listing that named no group has landed
    /// just as a full one has. The album-only shape's one implicit group is the
    /// library folder itself, so it is settled with the folder. A Filesystem
    /// library starts no group listing yet, so it is settled too.
    #[must_use]
    pub fn music_groups_landed(&self, library: &MusicLibraryRef) -> bool {
        match library.service {
            // The album-only shape's one group is the folder itself, so it is
            // settled with the folder read's own landing.
            ServiceKind::Emby | ServiceKind::Audiobookshelf => true,
            ServiceKind::Filesystem => {
                self.filesystem_album_only()
                    || self.filesystem_music.groups_landed(&library.library_id)
            }
            ServiceKind::Subsonic => {
                self.subsonic_album_only_for(&library.library_id)
                    || self.subsonic_music.roots_landed(&library.library_id)
            }
        }
    }

    /// Whether `library`'s group listing failed to load (change
    /// `expand-global-search-services` row 4.1): a Subsonic folder's
    /// `getIndexes` request records its failure once and no frame retries it
    /// until a refresh clears the mark, so a reader that must not wait for a
    /// listing answers from here. An Emby library's groups arrive with its own
    /// library load and an Audiobookshelf library holds none, so both report
    /// no group-listing failure; a Filesystem library starts no group listing
    /// yet, so it reports none either.
    #[must_use]
    pub fn music_groups_failed(&self, library: &MusicLibraryRef) -> bool {
        match library.service {
            ServiceKind::Emby | ServiceKind::Audiobookshelf => false,
            ServiceKind::Filesystem => self.filesystem_music.is_groups_failed(&library.library_id),
            ServiceKind::Subsonic => self.subsonic_music.is_roots_failed(&library.library_id),
        }
    }

    /// The Filesystem group rows (change `add-filesystem-service`, design D4):
    /// in the `["group", "album"]` shape the folder read's rows, each one group
    /// the folder holds sub-folders for; in the `["album"]` shape the one
    /// implicit group, which is the library folder itself, as Subsonic's
    /// album-only shape names its own. A folder that is no longer readable
    /// answers no rows.
    fn filesystem_music_groups(&self, library: &MusicLibraryRef) -> Vec<MusicGroup> {
        let Some(index) = self.filesystem_music_folder_index_of(&library.library_id) else {
            return Vec::new();
        };
        if self.filesystem_album_only_for(&library.library_id) {
            let Some(path) = self.filesystem_music_folder_path(index) else {
                return Vec::new();
            };
            return vec![MusicGroup {
                id: path.to_owned(),
                name: self
                    .filesystem_music_folder_name(index)
                    .unwrap_or_default()
                    .to_owned(),
                child_count: None,
            }];
        }
        self.filesystem_music
            .groups(&library.library_id)
            .map_or_else(Vec::new, <[MusicGroup]>::to_vec)
    }

    /// The Filesystem album-artist rows its level fills voted (change
    /// `add-filesystem-service`, task 8.2): the cache rows of this Service,
    /// keyed by the bare album id the grouped plan reads. An album whose read
    /// failed, or whose tracks named no artist, has no row, so the read leaves
    /// it on the artist its folder name gives.
    fn filesystem_music_album_artists(&self, library: &MusicLibraryRef) -> HashMap<String, String> {
        if self
            .filesystem_music_folder_index_of(&library.library_id)
            .is_none()
        {
            return HashMap::new();
        }
        self.album_artist_cache
            .iter()
            .filter(|(key, _)| key.service == ServiceKind::Filesystem)
            .map(|(key, artist)| (key.id.clone(), artist.clone()))
            .collect()
    }

    fn emby_music_groups(&self, library: &MusicLibraryRef) -> Vec<MusicGroup> {
        let Some(lib_idx) = self.emby_library_index_of(&library.library_id) else {
            return Vec::new();
        };
        if !self.is_grouped_music_library(lib_idx) {
            return Vec::new();
        }
        self.emby_music_group_level(lib_idx)
            .map_or_else(Vec::new, |level| {
                level.items.iter().map(mbv_emby::music_group).collect()
            })
    }

    /// The Emby library's own group level: the level whose parent is the
    /// library itself, which both the grouped shape and the implicit-group
    /// shape produce.
    fn emby_music_group_level(&self, lib_idx: usize) -> Option<&BrowseLevel> {
        let lib = self.libs.get(lib_idx)?;
        lib.nav_stack
            .iter()
            .find(|level| level.parent_id == lib.library.id)
    }

    fn emby_music_album_tracks(&self, key: &MusicKey) -> Vec<MusicTrack> {
        self.album_tracks(&key.id).map_or_else(Vec::new, |tracks| {
            tracks.iter().map(mbv_emby::music_track).collect()
        })
    }

    fn emby_music_album_artists(&self, library: &MusicLibraryRef) -> HashMap<String, String> {
        if self.emby_library_index_of(&library.library_id).is_none() {
            return HashMap::new();
        }
        self.album_artist_cache
            .iter()
            .filter(|(key, _)| key.service == ServiceKind::Emby)
            .map(|(key, artist)| (key.id.clone(), artist.clone()))
            .collect()
    }

    /// The Subsonic group rows (design D6): in the `["group", "album"]` shape
    /// the library folder's `getIndexes` entries, each one group the server
    /// reports a child folder for; in the `["album"]` shape the one implicit
    /// group, which is the library folder itself, as Emby's album-only shape
    /// names its own. A folder the server no longer lists answers no rows.
    fn subsonic_music_groups(&self, library: &MusicLibraryRef) -> Vec<MusicGroup> {
        let Some(index) = self.subsonic_folder_index_of(&library.library_id) else {
            return Vec::new();
        };
        if self.subsonic_album_only_for(&library.library_id) {
            return vec![MusicGroup {
                id: library.library_id.clone(),
                name: self.subsonic_runtime.folders[index]
                    .name
                    .as_deref()
                    .map(mbv_text::capitalize_first)
                    .unwrap_or_default(),
                child_count: None,
            }];
        }
        self.subsonic_music
            .roots(&library.library_id)
            .map_or_else(Vec::new, |entries| {
                entries
                    .iter()
                    .filter_map(mbv_subsonic::music_group)
                    .collect()
            })
    }

    /// The Subsonic album-artist rows its level fills voted (design D7): the
    /// cache rows of this Service, keyed by the bare album id the grouped plan
    /// reads. An album whose listing failed, or whose tracks named no artist,
    /// has no row, so the read leaves it on the artist its folder name gives.
    fn subsonic_music_album_artists(&self, library: &MusicLibraryRef) -> HashMap<String, String> {
        if self.subsonic_folder_index_of(&library.library_id).is_none() {
            return HashMap::new();
        }
        self.album_artist_cache
            .iter()
            .filter(|(key, _)| key.service == ServiceKind::Subsonic)
            .map(|(key, artist)| (key.id.clone(), artist.clone()))
            .collect()
    }

    /// The Subsonic tracks of one album, from the listing the album load
    /// cached. An album whose listing has not landed answers no tracks.
    fn subsonic_music_album_tracks(&self, key: &MusicKey) -> Vec<MusicTrack> {
        self.subsonic_music
            .album_tracks(&key.id)
            .map_or_else(Vec::new, |tracks| {
                tracks.iter().map(|track| track.track.clone()).collect()
            })
    }
}
