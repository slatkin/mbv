//! The Music play and enqueue intents (add-subsonic-service D12): each takes
//! the `MusicLibraryRef` the target lives in, so a caller names no Service
//! beyond the library it already addresses. The Emby arm runs the code path
//! the GUI's own entry points run; the dispatch on the Service is an
//! exhaustive `match`, so a Service added later states its own arm.
//!
//! Every arm resolves the library index from the ref first: a ref no tab
//! holds logs the stale target and does nothing, as the group album fetch
//! does (design D3).

use crate::app::App;
use crate::app::PlayOrigin;
use crate::app::dispatch::library::shuffle_folder::album_track_items;
use crate::app::dispatch::notify::ToastSeverity;
use mbv_emby_model::EmbyItem;
use mbv_music_model::MusicLibraryRef;
use mbv_queue::ServiceKind;
use rand::seq::SliceRandom;

/// What a Music play or enqueue addresses inside one library (design D12):
/// albums by their own ids, or a track sequence the caller already resolved.
#[derive(Clone, Debug, PartialEq)]
pub enum MusicTarget {
    /// The albums of the target, in the caller's order, each by the bare
    /// album id its own Service uses.
    Albums(Vec<String>),
    /// A resolved track sequence in its queue order, and the index the play
    /// starts at. An enqueue appends the tracks from that index on.
    Tracks {
        tracks: Vec<EmbyItem>,
        start_idx: usize,
    },
}

impl App {
    /// Play `target` in `library` (design D12). `shuffle` reorders an album
    /// fan-out, exactly as the album play the GUI's artist Shuffle runs. A
    /// `Tracks` target plays in the caller's order from its own start slot —
    /// the artist shuffle walks albums instead — so the flag never reorders
    /// it.
    pub fn play_music(&mut self, library: &MusicLibraryRef, target: MusicTarget, shuffle: bool) {
        match library.service {
            ServiceKind::Emby => self.play_emby_music(library, target, shuffle),
            // Audiobookshelf holds books and podcasts and never a Music
            // library, so it has no Music to play; Subsonic plays its album
            // track listings in task 9.4 of add-subsonic-service.
            ServiceKind::Audiobookshelf | ServiceKind::Subsonic => {}
        }
    }

    /// Append `target` to the viewed queue (design D12). An append starts
    /// nothing, so `shuffle` only reorders the block it adds. A `Tracks`
    /// target appends from its start slot to the end, the rule the autoload
    /// block already runs.
    pub fn enqueue_music(&mut self, library: &MusicLibraryRef, target: MusicTarget, shuffle: bool) {
        match library.service {
            ServiceKind::Emby => self.enqueue_emby_music(library, target, shuffle),
            // Audiobookshelf holds no Music library, so it has nothing to
            // append; Subsonic appends its album track listings in task 9.4.
            ServiceKind::Audiobookshelf | ServiceKind::Subsonic => {}
        }
    }

    /// The Emby arm of [`App::play_music`]: the album fan-out through the
    /// routed replacement the GUI's artist Play already runs, and the
    /// artist-track sequence through the album queue the artist page runs.
    fn play_emby_music(&mut self, library: &MusicLibraryRef, target: MusicTarget, shuffle: bool) {
        let Some(lib_idx) = self.emby_library_index_of(&library.library_id) else {
            tracing::info!(
                name: "music.play.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the library is not a tab, so the Music target is not played"
            );
            return;
        };
        match target {
            MusicTarget::Albums(album_ids) => {
                self.play_music_albums_routed(&album_ids, shuffle, PlayOrigin::Library(lib_idx));
            }
            MusicTarget::Tracks { tracks, start_idx } => {
                self.play_artist_tracks_routed(tracks, start_idx, PlayOrigin::Library(lib_idx));
            }
        }
    }

    /// The Emby arm of [`App::enqueue_music`]: the album fan-out the album
    /// row's own append runs, and the track block through the plural append
    /// the autoload rule and the favourite artist's Add run.
    fn enqueue_emby_music(
        &mut self,
        library: &MusicLibraryRef,
        target: MusicTarget,
        shuffle: bool,
    ) {
        let Some(lib_idx) = self.emby_library_index_of(&library.library_id) else {
            tracing::info!(
                name: "music.enqueue.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the library is not a tab, so the Music target is not enqueued"
            );
            return;
        };
        match target {
            MusicTarget::Albums(album_ids) => {
                self.enqueue_emby_albums(lib_idx, &album_ids, shuffle);
            }
            MusicTarget::Tracks { tracks, start_idx } => {
                let block = tracks.into_iter().skip(start_idx).collect();
                self.enqueue_lib_items(lib_idx, in_queue_order(block, shuffle));
            }
        }
    }

    /// Appends the playable tracks of `album_ids`, concatenated in the
    /// caller's album order: the fan-out the album play runs, handed to the
    /// plural append. The route comes from the ref's own library, the
    /// synchronous config read `enqueue_lib_items` already makes, so an album
    /// append costs no ancestor lookup.
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    fn enqueue_emby_albums(&mut self, lib_idx: usize, album_ids: &[String], shuffle: bool) {
        let Some(client) = self.emby_client() else {
            self.flash("Emby is unavailable".into(), ToastSeverity::Warning);
            return;
        };
        let fetched = {
            let client = client.lock().unwrap();
            album_track_items(&client, album_ids)
        };
        match fetched {
            Ok(items) if items.is_empty() => {
                self.flash("Nothing to enqueue".into(), ToastSeverity::Error);
            }
            Ok(items) => self.enqueue_lib_items(lib_idx, in_queue_order(items, shuffle)),
            Err(e) => self.flash(format!("Couldn't enqueue items: {e}"), ToastSeverity::Error),
        }
    }
}

/// The block in the order the queue takes it: shuffled when the caller asked
/// for it, else the caller's own order.
fn in_queue_order(mut items: Vec<EmbyItem>, shuffle: bool) -> Vec<EmbyItem> {
    if shuffle {
        items.shuffle(&mut rand::rng());
    }
    items
}

#[cfg(test)]
mod tests;
