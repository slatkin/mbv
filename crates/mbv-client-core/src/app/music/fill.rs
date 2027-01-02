//! The level fill (add-subsonic-service D2, D7; change
//! `add-filesystem-service`, design D4): the shared Music flow's one
//! album-artist fill per level, dispatched on the Service that owns the
//! library. Emby keeps its recursive `Audio` listing and five-track vote; a
//! Subsonic level lists each of its album folders, reads the album artist its
//! tags name, and votes its tracks only when the tags name nobody; a Filesystem
//! level reads each album folder's tracks and votes over their tags. The fill
//! state keys by `MusicKey`, so equal level ids of two Services never share one
//! fill.

use crate::app::App;
use crate::app::state::app_struct::{LevelFillAction, LevelFillState};
use crate::app::{LibEvent, MusicEvent};
use mbv_music_model::{MusicLibraryRef, MusicService};
use mbv_subsonic::SubsonicClient;
use std::path::PathBuf;

use super::fetch::{
    MAX_LEVEL_ALBUM_LISTINGS, fetch_bounded, subsonic_album_listing, subsonic_group_albums,
};
use super::filesystem;
use super::music_level_key;
use crate::app::state::service_setup::FilesystemMusicReads;
use std::path::Path;

impl App {
    /// Fill the album-artist rows of `level` in `library` (design D2). The
    /// fill is best-effort and asynchronous: it dedupes on the level's
    /// `MusicKey`-keyed `LevelFillState`, and its answer arrives as one
    /// `LibEvent::Music(MusicEvent::AlbumArtistLevelFetched)`.
    pub(in crate::app) fn music_fill_level(&mut self, library: &MusicLibraryRef, level: &str) {
        match library.service {
            MusicService::Emby => self.emby_fill_level(library, level),
            // A Filesystem level fill reads the tags of its albums' first
            // tracks on the same worker threads.
            MusicService::Filesystem => self.filesystem_fill_level(library, level),
            MusicService::Subsonic => self.subsonic_fill_level(library, level),
        }
    }

    /// The Subsonic arm of `music_fill_level` (design D7): the level's album
    /// folders are listed, at most `MAX_LEVEL_ALBUM_LISTINGS` at a time, and
    /// each album's artist is the album artist its tags name, else the artist
    /// voted over its first five tracks. One `AlbumArtistLevelFetched` carries
    /// every resolved album of the level; an album whose listing fails, or whose
    /// tags and tracks name no artist, has no entry, so the album keeps the
    /// artist parsed from its folder name, and then `Unknown Artist`. The fill
    /// never fills the track cache: one cache owner per track list keeps
    /// eviction simple.
    ///
    /// Deduped on the level-fill state through the single shared decision
    /// (`LevelFillState::action_for`), so a warm-up and a candidate request for
    /// one level never both run. A stale library identity starts nothing, and a
    /// missing client marks the level `Failed` so the next request retries.
    pub(in crate::app) fn subsonic_fill_level(&mut self, library: &MusicLibraryRef, level: &str) {
        if self.subsonic_folder_index_of(&library.library_id).is_none() {
            tracing::info!(
                name: "music.level_fill.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the folder is not listed, so its level fill does not start"
            );
            return;
        }
        let Some(level_key) = self.begin_folder_level_fill(library, level) else {
            return;
        };
        let Some(client) = self.subsonic_runtime.gate.committed.clone() else {
            // No client: mark `Failed` so the next request retries instead of
            // waiting on a fill that can never start.
            self.album_artist_levels
                .insert(level_key, LevelFillState::Failed);
            return;
        };
        // A level fill has no album paths to attribute, so it is never
        // orphan-risky: the fill reads each album's own folder listing and tags.
        self.album_artist_levels.insert(
            level_key.clone(),
            LevelFillState::Loading { orphan_risk: false },
        );
        let generation = self.subsonic_runtime.generation();
        let tx = self.inbox.library_sender();
        let library = library.clone();
        let level_id = level.to_owned();
        let album_only = self.subsonic_album_only_for(&library.library_id);
        std::thread::spawn(move || {
            let (artists, track_counts, covers) =
                subsonic_level_artists(&client, &library, &level_id, album_only);
            let _ = tx.send(LibEvent::Music(MusicEvent::AlbumArtistLevelFetched {
                level: level_key,
                generation,
                artists,
                track_counts,
                covers,
            }));
        });
    }

    /// The Filesystem arm of `music_fill_level` (change `add-filesystem-service`,
    /// design D4): the level's album folders are read, at most
    /// `MAX_LEVEL_ALBUM_LISTINGS` at a time, and each album's artist is the one
    /// most of its first five tracks name. One `AlbumArtistLevelFetched` carries
    /// every resolved album of the level; an album whose read fails, or whose
    /// tracks name no artist, has no entry, so the album keeps the artist parsed
    /// from its folder name, and then `Unknown Artist`. The fill never fills the
    /// track cache: one cache owner per track list keeps eviction simple.
    ///
    /// Deduped on the level-fill state through the single shared decision
    /// (`LevelFillState::action_for`), so a warm-up and a candidate request for
    /// one level never both run. A folder that is no longer readable starts
    /// nothing. The read runs under the change counter (design D3 of
    /// `filesystem-item-rename-delete`), so a fill that overlapped a rename or
    /// Trash reads again instead of sending stale rows.
    fn filesystem_fill_level(&mut self, library: &MusicLibraryRef, level: &str) {
        if self
            .filesystem_music_folder_index_of(&library.library_id)
            .is_none()
        {
            tracing::info!(
                name: "music.level_fill.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the folder is not readable, so its level fill does not start"
            );
            return;
        }
        let Some(level_key) = self.begin_folder_level_fill(library, level) else {
            return;
        };
        self.album_artist_levels.insert(
            level_key.clone(),
            LevelFillState::Loading { orphan_risk: false },
        );
        let generation = self.filesystem_runtime.gate.generation();
        let reads = self.filesystem_music.reads();
        let tx = self.inbox.library_sender();
        let root = PathBuf::from(&library.library_id);
        let level_id = level.to_owned();
        std::thread::spawn(move || {
            reads.read_fresh(
                &root,
                || filesystem_level_artists(&reads, &root, &level_id),
                |(artists, track_counts, covers)| {
                    let _ = tx.send(LibEvent::Music(MusicEvent::AlbumArtistLevelFetched {
                        level: level_key,
                        generation,
                        artists,
                        track_counts,
                        covers,
                    }));
                },
            );
        });
    }

    /// Evict any stale warm-up entry for `(library, level)` and check the
    /// shared level-fill action gate, returning the level key when a fill
    /// should start.
    fn begin_folder_level_fill(
        &mut self,
        library: &MusicLibraryRef,
        level: &str,
    ) -> Option<mbv_music_model::MusicKey> {
        let level_key = music_level_key(library, level);
        // A candidate may start a level while it is still pending in the
        // warm-up queue. Remove that stale queue entry before the shared action
        // gate so a failed request cannot be repeated as a second warm-up
        // request on the same level.
        self.pending_level_artist_warmups
            .retain(|(queued_library, queued_level)| {
                music_level_key(queued_library, queued_level) != level_key
            });
        match LevelFillState::action_for(self.album_artist_levels.get(&level_key)) {
            LevelFillAction::NoWork => None,
            LevelFillAction::Request => Some(level_key),
        }
    }

    /// Re-request the level fills a Filesystem Refresh shows (PR 1174 review).
    /// The shown levels are the folder itself in the album-only shape, else its
    /// group folders. Each level's fill state and the covers of its albums end
    /// here, the image entries those covers name go with them, and the level
    /// queues its fill again through the warm-up path. So a new album gets its
    /// artist, count, and cover, and a replaced cover shows without a restart.
    pub(in crate::app) fn refresh_filesystem_level_fills(&mut self, index: usize) {
        let Some(library) = self.filesystem_music_library_ref(index) else {
            return;
        };
        let levels: Vec<String> = if self.filesystem_album_only_for(&library.library_id) {
            vec![library.library_id.clone()]
        } else {
            self.filesystem_music
                .groups(&library.library_id)
                .unwrap_or_default()
                .iter()
                .map(|group| group.id.clone())
                .collect()
        };
        for level in levels {
            self.album_artist_levels
                .remove(&music_level_key(&library, &level));
            let covers = self.filesystem_music.take_covers_under(Path::new(&level));
            self.drop_filesystem_cover_images(&covers);
            self.enqueue_level_artist_warmup(&library, &level);
        }
    }

    /// Drop the in-memory image entries of `covers` at both Filesystem cover
    /// sizes (PR 1174 review), so the next paint reads the file again.
    pub(in crate::app) fn drop_filesystem_cover_images(
        &mut self,
        covers: &[mbv_filesystem::Cover],
    ) {
        for cover in covers {
            let Some(path) = cover.path().to_str() else {
                continue;
            };
            for size in [
                mbv_images::FILESYSTEM_ROW_COVER_SIZE,
                mbv_images::FILESYSTEM_HERO_COVER_SIZE,
            ] {
                self.images
                    .remove_image(&mbv_images::filesystem_cover_cache_key(path, size));
            }
        }
    }
}

/// The `(album id, resolved artist)` rows, the `(album id, track count)` rows,
/// and the `(album id, cover)` rows of one level.
type LevelListing = (
    Vec<(String, String)>,
    Vec<(String, u32)>,
    Vec<(String, Option<mbv_filesystem::Cover>)>,
);

/// The artist, the track count, and the cover of each album folder of one
/// Filesystem level (change `add-filesystem-service`, design D4): the level's
/// album folders, read at most `MAX_LEVEL_ALBUM_LISTINGS` at a time, each
/// album's artist voted over its first five track rows by
/// [`mbv_music_model::majority_artist`]. An album whose read fails has no entry
/// in any list, so it keeps the fallback artist its row already applies, and a
/// failed read loses neither the level's other albums nor their counts. An album
/// whose sampled tracks name no artist has no artist entry, so it falls back to
/// its folder name, and then to `Unknown Artist`.
///
/// The cover is the same read's answer (task 8.4): the album folder's image, or
/// the embedded picture of the album's first track — the first row of the disc
/// and track order the track read answers. An album with neither carries its
/// miss, so the row and the Hero paint the placeholder and read no folder again
/// until the list reloads.
pub(in crate::app) fn filesystem_level_artists(
    reads: &FilesystemMusicReads,
    root: &Path,
    level: &str,
) -> LevelListing {
    let Ok(albums) = filesystem::music_albums(reads, root, &root.join(level)) else {
        return LevelListing::default();
    };
    let listed = fetch_bounded(&albums, MAX_LEVEL_ALBUM_LISTINGS, |album| {
        let tracks = filesystem::album_tracks(reads, root, &album.id).ok()?;
        let count = u32::try_from(tracks.len()).unwrap_or(u32::MAX);
        let artist = mbv_music_model::majority_artist(tracks.iter().map(|row| row.artist.as_str()))
            .map(str::to_owned);
        let first_track = tracks.first().map(|row| Path::new(&row.id));
        let cover = (reads.covers)(&root.join(&album.id), first_track);
        Some((album.id.clone(), artist, count, cover))
    });
    let mut artists = Vec::new();
    let mut track_counts = Vec::new();
    let mut covers = Vec::new();
    for (album_id, artist, count, cover) in listed.into_iter().flatten() {
        artists.extend(artist.map(|artist| (album_id.clone(), artist)));
        track_counts.push((album_id.clone(), count));
        covers.push((album_id, cover));
    }
    (artists, track_counts, covers)
}

/// The artist and the track count of each album folder of one Subsonic level
/// (design D7): the level's album folders, listed at most
/// `MAX_LEVEL_ALBUM_LISTINGS` at a time, each album's artist read as the album
/// artist of the folder that directly holds its tracks
/// ([`mbv_subsonic::SubsonicClient::album_artist`]) and, when that read names
/// nobody, voted over its first five tracks by [`mbv_subsonic::vote_artist`]. An
/// album whose listing fails has no entry in either list, and a failed tag read
/// loses neither the album's track count nor the level's other albums. An album
/// whose tags and sampled tracks both name no artist has no artist entry, so the
/// album keeps the fallback artist the album row already applies.
///
/// The album set is the one the group view lists for the level
/// ([`subsonic_group_albums`]), so a folder that is not an album is never
/// read, and a level whose own listing fails answers no artist at all.
fn subsonic_level_artists(
    client: &SubsonicClient,
    library: &MusicLibraryRef,
    level_id: &str,
    album_only: bool,
) -> LevelListing {
    let Ok(albums) = subsonic_group_albums(client, library, level_id, album_only) else {
        return LevelListing::default();
    };
    let album_ids: Vec<String> = albums.into_iter().map(|album| album.id).collect();
    let listed = fetch_bounded(&album_ids, MAX_LEVEL_ALBUM_LISTINGS, |album_id| {
        subsonic_album_listing(client, album_id)
            .ok()
            .map(|listing| {
                let count = u32::try_from(listing.tracks.len()).unwrap_or(u32::MAX);
                // The tag read runs inside this worker's turn, so the level keeps
                // the bound of `MAX_LEVEL_ALBUM_LISTINGS` requests in flight.
                let artist = listing
                    .tag_folder_id
                    .as_deref()
                    .and_then(|id| client.album_artist(id).ok().flatten())
                    .or_else(|| mbv_subsonic::vote_artist(&listing.tracks));
                (album_id.clone(), artist, count)
            })
    });
    let mut artists = Vec::new();
    let mut track_counts = Vec::new();
    for (album_id, artist, count) in listed.into_iter().flatten() {
        artists.extend(artist.map(|artist| (album_id.clone(), artist)));
        track_counts.push((album_id, count));
    }
    (artists, track_counts, Vec::new())
}
