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
use crate::app::dispatch::actions::CONNECTION_LOST_MESSAGE;
use crate::app::dispatch::library::shuffle_folder::album_track_items;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::queue::QueueOpEdit;
use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicAlbum, MusicLibraryRef, MusicService};
use mbv_queue::QueueItem;
use rand::seq::SliceRandom;

use super::fetch::subsonic_album_listing;

/// The one toast a Subsonic play or enqueue shows for an Owner that cannot hold
/// its items (spec `ctrl-protocol`, scenario *Client attached to an Owner
/// without the capability*): the Client sends the item nowhere, and says why.
const SUBSONIC_OWNER_UNAVAILABLE: &str = "This Player owner cannot play Subsonic items";

/// What a Music play or enqueue addresses inside one library (design D12):
/// albums by their own ids, one album from a named track, or a track sequence
/// the caller already resolved.
#[derive(Clone, Debug, PartialEq)]
pub enum MusicTarget {
    /// The albums of the target, in the caller's order, each by the bare
    /// album id its own Service uses.
    Albums(Vec<String>),
    /// One album, played from its `track_id`: the album's whole sequence in
    /// disc and track order, starting at that track. A Subsonic track row
    /// names one, because its items are built from the album's folder listing
    /// rather than from a cached `EmbyItem` list (design D12).
    AlbumTrack {
        /// The album's bare Service id.
        album_id: String,
        /// The track the play starts at, by its bare Service id.
        track_id: String,
    },
    /// One track row of an artist page: the page's albums in the shown order,
    /// and the track the play starts at. Each Service resolves the album the
    /// track belongs to (design D2).
    ArtistTrack {
        /// The page's albums by their bare Service ids, in the shown order.
        album_ids: Vec<String>,
        /// The track the play starts at, by its bare Service id.
        track_id: String,
    },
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
    /// it, and an `AlbumTrack` target plays its album from the named track in
    /// the same album order.
    pub fn play_music(&mut self, library: &MusicLibraryRef, target: MusicTarget, shuffle: bool) {
        match library.service {
            MusicService::Emby => self.play_emby_music(library, target, shuffle),
            // A Filesystem album plays through its folder read and this
            // machine's own origin, and that read runs off the core thread.
            MusicService::Filesystem => self.play_filesystem_music(library, &target, shuffle),
            MusicService::Subsonic => self.play_subsonic_music(library, &target, shuffle),
        }
    }

    /// Append `target` to the viewed queue (design D12). An append starts
    /// nothing, so `shuffle` only reorders the block it adds. A `Tracks`
    /// target appends from its start slot to the end, the rule the autoload
    /// block already runs, and an `AlbumTrack` target appends its album from
    /// the named track on. `before` is the owner slot the block enters ahead of
    /// (`None` at the tail, `gui-native-drag-and-drop` design D12), and both
    /// Service arms take it: one resolution and one anchor for an album row, a
    /// track row, the artist page, and the Hero's Enqueue.
    pub fn enqueue_music(
        &mut self,
        library: &MusicLibraryRef,
        target: MusicTarget,
        shuffle: bool,
        before: Option<u64>,
    ) {
        match library.service {
            MusicService::Emby => self.enqueue_emby_music(library, target, shuffle, before),
            // A Filesystem block appends through the same folder read and
            // origin its play uses.
            MusicService::Filesystem => {
                self.enqueue_filesystem_music(library, &target, shuffle, before);
            }
            MusicService::Subsonic => {
                self.enqueue_subsonic_music(library, &target, shuffle, before);
            }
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
            track @ (MusicTarget::AlbumTrack { .. } | MusicTarget::ArtistTrack { .. }) => {
                let Some((tracks, start_idx)) = self.emby_track_sequence(&track) else {
                    return;
                };
                self.play_artist_tracks_routed(tracks, start_idx, PlayOrigin::Library(lib_idx));
            }
        }
    }

    /// The Emby sequence an `AlbumTrack` or `ArtistTrack` target names, and the
    /// index it starts at (design D2). An `AlbumTrack` plays its album from the
    /// named track when autoload is on, and the named track alone when it is
    /// off. An `ArtistTrack` plays the cached tracks of each album in the given
    /// order from the named track; an album with no cached tracks is logged and
    /// skipped. Answers `None`, and logs, when the named track is not held.
    fn emby_track_sequence(&self, target: &MusicTarget) -> Option<(Vec<EmbyItem>, usize)> {
        match target {
            MusicTarget::AlbumTrack { album_id, track_id } => {
                let Some((tracks, start_idx)) =
                    self.resolve_playable_album_tracks(album_id, track_id)
                else {
                    log_missing_emby_track(track_id);
                    return None;
                };
                if self.autoload_enabled() {
                    Some((tracks, start_idx))
                } else {
                    tracks
                        .into_iter()
                        .nth(start_idx)
                        .map(|track| (vec![track], 0))
                }
            }
            MusicTarget::ArtistTrack {
                album_ids,
                track_id,
            } => {
                let mut items = Vec::new();
                let mut start_idx = None;
                for album_id in album_ids {
                    let Some(tracks) = self.playable_album_tracks(album_id) else {
                        tracing::info!(
                            name: "music.artist_track.uncached_album",
                            target: "music",
                            album_id = %album_id,
                            "the album holds no cached tracklist, so it is skipped"
                        );
                        continue;
                    };
                    if start_idx.is_none() {
                        start_idx = tracks
                            .iter()
                            .position(|track| track.id == *track_id)
                            .map(|offset| items.len() + offset);
                    }
                    items.extend(tracks);
                }
                let Some(start_idx) = start_idx else {
                    log_missing_emby_track(track_id);
                    return None;
                };
                Some((items, start_idx))
            }
            MusicTarget::Albums(_) | MusicTarget::Tracks { .. } => None,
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
        before: Option<u64>,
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
                self.enqueue_emby_albums(lib_idx, &album_ids, shuffle, before);
            }
            MusicTarget::Tracks { tracks, start_idx } => {
                let block = tracks.into_iter().skip(start_idx).collect();
                self.enqueue_lib_items(lib_idx, in_queue_order(block, shuffle), before);
            }
            track @ (MusicTarget::AlbumTrack { .. } | MusicTarget::ArtistTrack { .. }) => {
                let Some((tracks, start_idx)) = self.emby_track_sequence(&track) else {
                    return;
                };
                let block = tracks.into_iter().skip(start_idx).collect();
                self.enqueue_lib_items(lib_idx, in_queue_order(block, shuffle), before);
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
    fn enqueue_emby_albums(
        &mut self,
        lib_idx: usize,
        album_ids: &[String],
        shuffle: bool,
        before: Option<u64>,
    ) {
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
            Ok(items) => self.enqueue_lib_items(lib_idx, in_queue_order(items, shuffle), before),
            Err(e) => self.flash(format!("Couldn't enqueue items: {e}"), ToastSeverity::Error),
        }
    }

    /// The Subsonic arm of [`App::play_music`] (design D12): each album's tracks
    /// in the caller's album order and then in disc and track order, built as
    /// Subsonic queue items, routed by the folder's own name and handed to the
    /// answered replacement. A Subsonic item has no Emby ancestor chain, so the
    /// route is the `[library_routes]` read and never a server request.
    fn play_subsonic_music(
        &mut self,
        library: &MusicLibraryRef,
        target: &MusicTarget,
        shuffle: bool,
    ) {
        let Some(folder_idx) = self.subsonic_folder_index_of(&library.library_id) else {
            tracing::info!(
                name: "music.play.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the folder is not listed, so the Music target is not played"
            );
            return;
        };
        if !self.player.can_admit_subsonic() {
            self.flash(SUBSONIC_OWNER_UNAVAILABLE.into(), ToastSeverity::Error);
            return;
        }
        if self.player.is_remote_disconnected() {
            self.flash(CONNECTION_LOST_MESSAGE.into(), ToastSeverity::Warning);
            return;
        }
        let Some((items, start_idx)) = self.subsonic_music_items(library, target) else {
            return;
        };
        // A target that names a track plays its album in album order from that
        // track, so the shuffle flag never reorders it (design D12).
        let names_track = matches!(
            target,
            MusicTarget::AlbumTrack { .. } | MusicTarget::ArtistTrack { .. }
        );
        let folder_name = self.subsonic_folder_name(folder_idx);
        if self.play_music_block(items, start_idx, names_track, shuffle, &folder_name) {
            self.advance_user_play_epoch();
        }
    }

    /// The Subsonic arm of [`App::enqueue_music`] (design D12): the same album
    /// fan-out appended to the viewed queue as one answered Append, with the
    /// route conflict of a block whose folder resolves a route other than the
    /// active one. An append switches no route, as the Emby append does not.
    fn enqueue_subsonic_music(
        &mut self,
        library: &MusicLibraryRef,
        target: &MusicTarget,
        shuffle: bool,
        before: Option<u64>,
    ) {
        let Some(folder_idx) = self.subsonic_folder_index_of(&library.library_id) else {
            tracing::info!(
                name: "music.enqueue.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the folder is not listed, so the Music target is not enqueued"
            );
            return;
        };
        if !self.player.can_admit_subsonic() {
            self.flash(SUBSONIC_OWNER_UNAVAILABLE.into(), ToastSeverity::Error);
            return;
        }
        let Some((items, start_idx)) = self.subsonic_music_items(library, target) else {
            return;
        };
        // An append starts nothing, so a target that names a track appends its
        // album from that track on, as the Emby track block does (design D12).
        let folder_name = self.subsonic_folder_name(folder_idx);
        self.enqueue_music_block(items, start_idx, shuffle, before, &folder_name);
    }

    /// The queue replacement both folder Services' play arms run (change
    /// `add-filesystem-service`, task 8.6): the album block in queue order from
    /// its start slot, the folder name's route, the answered replacement, and
    /// the play's own bookkeeping. A target that named one track keeps album
    /// order, so `shuffle` reorders every other target only. Returns `true` when
    /// the owner took the replacement, so the caller runs the play's epoch step.
    pub(in crate::app) fn play_music_block(
        &mut self,
        mut items: Vec<QueueItem>,
        start_idx: usize,
        names_track: bool,
        shuffle: bool,
        folder_name: &str,
    ) -> bool {
        if items.is_empty() {
            self.flash(
                if shuffle {
                    "Nothing to shuffle"
                } else {
                    "Nothing to play"
                }
                .into(),
                ToastSeverity::Error,
            );
            return false;
        }
        let source = if shuffle && !names_track {
            items.shuffle(&mut rand::rng());
            mbv_queue::QueueSource::Shuffle
        } else {
            mbv_queue::QueueSource::Unknown
        };
        let start_idx = if shuffle && !names_track {
            0
        } else {
            start_idx
        };
        let target_label = items
            .first()
            .map(|item| item.id().to_owned())
            .unwrap_or_default();
        if self.in_non_library_thin_client_mode() {
            tracing::info!(name: "library_route.play.bypassed", target: "library_route", item = %target_label, reason = "non_library_thin_client_owns_playback", "play route bypassed");
        } else {
            self.apply_route_for_library_name(&target_label, folder_name);
        }
        if !self.has_direct_remote_queue() {
            self.on_queue_replace_silent();
        }
        self.adopt_played_queue_view();
        let sent = self.replace_queue_on_owner(self.queue_edit_target(), items, start_idx, source);
        if sent == QueueOpEdit::NotApplied {
            return false;
        }
        self.push_mute_to_owner(&self.player);
        true
    }

    /// The one append both folder Services' enqueue arms run (change
    /// `add-filesystem-service`, task 8.6): the block from `start_idx` on,
    /// ahead of `before`, with the route conflict of a block whose folder
    /// resolves a route other than the active one. An append switches no route,
    /// as the Emby append does not.
    pub(in crate::app) fn enqueue_music_block(
        &mut self,
        mut items: Vec<QueueItem>,
        start_idx: usize,
        shuffle: bool,
        before: Option<u64>,
        folder_name: &str,
    ) {
        let mut block = items.split_off(start_idx.min(items.len()));
        if block.is_empty() {
            self.flash("Nothing to enqueue".into(), ToastSeverity::Error);
            return;
        }
        if shuffle {
            block.shuffle(&mut rand::rng());
        }
        let resolved = self
            .resolve_route_for_library(folder_name)
            .map(|(name, _)| name);
        if self.enqueue_route_conflict(resolved.as_ref()) {
            return;
        }
        self.append_on_owner(block, before);
    }

    /// The Subsonic queue items `target` names, and the index the play starts
    /// at, in the caller's album order and then in disc and track order
    /// (design D12). Each album's tracks come from the listing the views
    /// cache, or from the album's own folder listing when the cache holds
    /// none; a listing that fails reports its album and answers `None`. A
    /// target that names one track plays its album from that track, and a
    /// `Tracks` target is Emby-typed, so a Subsonic library resolves its own
    /// sequences from album ids.
    fn subsonic_music_items(
        &mut self,
        library: &MusicLibraryRef,
        target: &MusicTarget,
    ) -> Option<(Vec<QueueItem>, usize)> {
        let (album_ids, start_track): (Vec<String>, Option<&str>) = match target {
            MusicTarget::Albums(album_ids) => (album_ids.clone(), None),
            MusicTarget::AlbumTrack { album_id, track_id } => {
                (vec![album_id.clone()], Some(track_id.as_str()))
            }
            MusicTarget::ArtistTrack {
                album_ids,
                track_id,
            } => {
                let Some(album_id) = self.subsonic_album_holding(album_ids, track_id) else {
                    tracing::info!(
                        name: "music.subsonic_artist_track.missing",
                        target: "music",
                        library_id = %library.library_id,
                        track_id,
                        "no cached album listing holds the named track, so nothing is played"
                    );
                    return None;
                };
                (vec![album_id], Some(track_id.as_str()))
            }
            MusicTarget::Tracks { .. } => {
                tracing::info!(
                    name: "music.target.unsupported",
                    target: "music",
                    library_id = %library.library_id,
                    "a Subsonic Music target resolves its own track sequence, so the track list is not played"
                );
                return None;
            }
        };
        let mut items = Vec::new();
        let mut start_idx = 0;
        for album_id in &album_ids {
            let tracks = self.subsonic_album_track_list(album_id)?;
            if let Some(track_id) = start_track {
                let offset = tracks.iter().position(|track| track.track.id == track_id);
                let Some(offset) = offset else {
                    tracing::info!(
                        name: "music.subsonic_album_track.missing",
                        target: "music",
                        album_id,
                        track_id,
                        "the album listing does not hold the named track, so the album is not played"
                    );
                    return None;
                };
                start_idx = items.len() + offset;
            }
            let (group, album) = self.subsonic_album_row(album_id);
            for track in tracks {
                items.push(QueueItem::Subsonic(Box::new(mbv_subsonic::queue_item(
                    library, &group, &album, track,
                ))));
            }
        }
        Some((items, start_idx))
    }

    /// The first of `album_ids` whose cached listing holds `track_id` (design
    /// D2): the album an artist page's track row belongs to.
    fn subsonic_album_holding(&self, album_ids: &[String], track_id: &str) -> Option<String> {
        album_ids
            .iter()
            .find(|album_id| {
                self.subsonic_music
                    .album_tracks(album_id)
                    .is_some_and(|tracks| tracks.iter().any(|track| track.track.id == track_id))
            })
            .cloned()
    }

    /// One Subsonic album's tracks, from the listing the views cache, or from
    /// the album folder's own children and its disc folders when the cache
    /// holds none (design D6). A landed list is cached, so the play fills the
    /// album the Client then paints.
    fn subsonic_album_track_list(
        &mut self,
        album_id: &str,
    ) -> Option<Vec<mbv_subsonic::SubsonicTrack>> {
        if let Some(tracks) = self.subsonic_music.album_tracks(album_id) {
            return Some(tracks.to_vec());
        }
        let Some(client) = self.subsonic_runtime.gate.committed.clone() else {
            self.flash("Subsonic is unavailable".into(), ToastSeverity::Warning);
            return None;
        };
        match subsonic_album_listing(&client, album_id).map(|listing| listing.tracks) {
            Ok(tracks) => {
                self.subsonic_music
                    .store_album(album_id.to_owned(), tracks.clone());
                Some(tracks)
            }
            Err(error) => {
                self.flash(
                    format!("Couldn't load album: {error}"),
                    ToastSeverity::Error,
                );
                None
            }
        }
    }

    /// The album row and group one Subsonic queue item carries (design D12, D6):
    /// the row the album-level listing that named the album cached. The group is
    /// the listing's own, so it is empty in the album-only shape, whose queue
    /// items carry none. An album no listing named keeps an empty name, no
    /// cover, and no group, so its tracks still play.
    fn subsonic_album_row(&self, album_id: &str) -> (String, MusicAlbum) {
        if let Some((group, row)) = self.subsonic_music.album_row(album_id) {
            return (group.unwrap_or_default().to_owned(), row.clone());
        }
        tracing::info!(
            name: "music.subsonic_album_row.missing",
            target: "music",
            album_id,
            "no album-level listing named the album, so its queue items carry no album name"
        );
        (
            String::new(),
            MusicAlbum {
                id: album_id.to_owned(),
                name: String::new(),
                artist: String::new(),
                artist_refs: Vec::new(),
                year: 0,
                child_count: None,
                cover_id: None,
            },
        )
    }
}

/// Log that an Emby track target names a track no cached tracklist holds.
fn log_missing_emby_track(track_id: &str) {
    tracing::info!(
        name: "music.emby_track.missing",
        target: "music",
        track_id,
        "the cached tracklists do not hold the named track, so nothing is played"
    );
}

/// The block in the order the queue takes it: shuffled when the caller asked
/// for it, else the caller's own order.
fn in_queue_order(mut items: Vec<EmbyItem>, shuffle: bool) -> Vec<EmbyItem> {
    if shuffle {
        items.shuffle(&mut rand::rng());
    }
    items
}

mod filesystem;
#[cfg(test)]
mod tests;
