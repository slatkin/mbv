//! The Music reads themselves (add-subsonic-service D2): one exhaustive
//! `match` per read on the Service that owns the library or the row, and one
//! arm per Service. Emby maps its own cached items; Audiobookshelf holds no
//! Music library and answers nothing.

use crate::app::App;
use mbv_music_model::{MusicGroup, MusicKey, MusicLibraryRef, MusicTrack};
use mbv_queue::ServiceKind;
use mbv_ui_model::browse::BrowseLevel;
use std::collections::HashMap;

impl App {
    /// The group rows of `library`: the collection selector's catalog. Emby
    /// maps the items of the library's own group level. A stale library
    /// identity answers no rows and logs nothing, because the reads run per
    /// painted frame.
    #[must_use]
    pub fn music_groups(&self, library: &MusicLibraryRef) -> Vec<MusicGroup> {
        match library.service {
            ServiceKind::Emby => self.emby_music_groups(library),
            // Audiobookshelf holds books and podcasts and never a Music
            // library, so it has no group level to read; Subsonic reads its
            // folder listing in task 9.2 of add-subsonic-service.
            ServiceKind::Audiobookshelf | ServiceKind::Subsonic => Vec::new(),
        }
    }

    /// The tracks of the album a `MusicKey` addresses, as its Service cached
    /// them. Emby maps the cached `EmbyItem` track list of the open album; an
    /// album whose list has not landed answers no tracks.
    #[must_use]
    pub fn music_album_tracks(&self, key: &MusicKey) -> Vec<MusicTrack> {
        match key.service {
            ServiceKind::Emby => self.emby_music_album_tracks(key),
            // Audiobookshelf caches no album tracks: its books carry chapters.
            // Subsonic reads its cached album listing in task 9.2.
            ServiceKind::Audiobookshelf | ServiceKind::Subsonic => Vec::new(),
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
            // Audiobookshelf fills no album-artist rows. Subsonic fills its
            // own in task 9.3.
            ServiceKind::Audiobookshelf | ServiceKind::Subsonic => HashMap::new(),
        }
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
            .map(|(key, artist)| (key.id.clone(), artist.clone()))
            .collect()
    }
}
