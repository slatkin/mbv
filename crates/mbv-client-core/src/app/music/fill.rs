//! The level fill (add-subsonic-service D2, D7): the shared Music flow's one
//! album-artist fill per level, dispatched on the Service that owns the
//! library. Emby keeps its recursive `Audio` listing and five-track vote; a
//! Subsonic level lists each of its album folders and votes them the same way.
//! The fill state keys by `MusicKey`, so equal level ids of two Services never
//! share one fill.

use crate::app::App;
use crate::app::state::app_struct::{LevelFillAction, LevelFillState};
use crate::app::{LibEvent, MusicEvent};
use mbv_music_model::MusicLibraryRef;
use mbv_queue::ServiceKind;
use mbv_subsonic::SubsonicClient;

use super::fetch::{subsonic_album_listing, subsonic_group_albums};
use super::music_level_key;

/// How many album folder listings one Subsonic level fill keeps in flight, the
/// bound design D7 names: the level warm-up queue keeps the same number of
/// fills in flight.
pub(super) const MAX_LEVEL_ALBUM_LISTINGS: usize = 6;

impl App {
    /// Fill the album-artist rows of `level` in `library` (design D2). The
    /// fill is best-effort and asynchronous: it dedupes on the level's
    /// `MusicKey`-keyed `LevelFillState`, and its answer arrives as one
    /// `LibEvent::Music(MusicEvent::AlbumArtistLevelFetched)`.
    pub(in crate::app) fn music_fill_level(&mut self, library: &MusicLibraryRef, level: &str) {
        match library.service {
            ServiceKind::Emby => self.emby_fill_level(library, level),
            // Audiobookshelf holds books and podcasts and never a Music
            // library, so it has no level to fill.
            ServiceKind::Audiobookshelf => {}
            ServiceKind::Subsonic => self.subsonic_fill_level(library, level),
        }
    }

    /// The Subsonic arm of `music_fill_level` (design D7): the level's album
    /// folders are listed, at most `MAX_LEVEL_ALBUM_LISTINGS` at a time, and
    /// each album's artist is voted over its first five tracks. One
    /// `AlbumArtistLevelFetched` carries every resolved album of the level; an
    /// album whose listing fails, or whose tracks name no artist, has no entry,
    /// so the album keeps the artist parsed from its folder name, and then
    /// `Unknown Artist`. The fill never fills the track cache: one cache owner
    /// per track list keeps eviction simple.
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
        let level_key = music_level_key(library, level);
        // A candidate may start a level while it is still pending in the
        // warm-up queue. Remove that stale queue entry before the shared action
        // gate so a failed request cannot be repeated as a second warm-up
        // request on the same level.
        self.pending_level_artist_warmups
            .retain(|(queued_library, queued_level)| {
                music_level_key(queued_library, queued_level) != level_key
            });
        if matches!(
            LevelFillState::action_for(self.album_artist_levels.get(&level_key)),
            LevelFillAction::NoWork
        ) {
            return;
        }
        let Some(client) = self.subsonic_runtime.gate.committed.clone() else {
            // No client: mark `Failed` so the next request retries instead of
            // waiting on a fill that can never start.
            self.album_artist_levels
                .insert(level_key, LevelFillState::Failed);
            return;
        };
        // A level fill has no album paths to attribute, so it is never
        // orphan-risky: the vote reads each album's own folder listing.
        self.album_artist_levels.insert(
            level_key.clone(),
            LevelFillState::Loading { orphan_risk: false },
        );
        let generation = self.subsonic_runtime.generation();
        let tx = self.channels.lib_tx.clone();
        let library = library.clone();
        let level_id = level.to_owned();
        let album_only = self.subsonic_album_only_for(&library.library_id);
        std::thread::spawn(move || {
            let artists = subsonic_level_artists(&client, &library, &level_id, album_only);
            let _ = tx.send(LibEvent::Music(MusicEvent::AlbumArtistLevelFetched {
                level: level_key,
                generation,
                artists,
            }));
        });
    }
}

/// The voted artist of each album folder of one Subsonic level (design D7): the
/// level's album folders, listed at most `MAX_LEVEL_ALBUM_LISTINGS` at a time,
/// each voted over its first five tracks by [`mbv_subsonic::vote_artist`]. An
/// album whose listing fails, or whose sampled tracks name no artist, has no
/// entry, so the album keeps the fallback artist the album row already applies.
///
/// The album set is the one the group view lists for the level
/// ([`subsonic_group_albums`]), so a folder that is not an album is never
/// voted, and a level whose own listing fails answers no artist at all.
fn subsonic_level_artists(
    client: &SubsonicClient,
    library: &MusicLibraryRef,
    level_id: &str,
    album_only: bool,
) -> Vec<(String, String)> {
    let Ok(albums) = subsonic_group_albums(client, library, level_id, album_only) else {
        return Vec::new();
    };
    let album_ids: Vec<String> = albums.into_iter().map(|album| album.id).collect();
    let voted: Vec<Option<(String, String)>> =
        fetch_bounded(&album_ids, MAX_LEVEL_ALBUM_LISTINGS, |album_id| {
            subsonic_album_listing(client, album_id)
                .ok()
                .and_then(|tracks| {
                    mbv_subsonic::vote_artist(&tracks).map(|artist| (album_id.clone(), artist))
                })
        });
    voted.into_iter().flatten().collect()
}

/// Runs `fetch` over each item of `items`, at most `cap` at a time, and answers
/// the results in `items` order. A level fill lists its album folders through
/// this, so the run never keeps more than `cap` listings in flight (design D7).
pub(super) fn fetch_bounded<T, R, F>(items: &[T], cap: usize, fetch: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    let cap = cap.max(1);
    let mut answers = Vec::with_capacity(items.len());
    for wave in items.chunks(cap) {
        std::thread::scope(|scope| {
            let handles: Vec<_> = wave
                .iter()
                .map(|item| scope.spawn(|| fetch(item)))
                .collect();
            // A worker that panicked resumes the panic here: its slot answers
            // nothing, and no answer silently shifts onto another item.
            answers.extend(handles.into_iter().map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            }));
        });
    }
    answers
}
