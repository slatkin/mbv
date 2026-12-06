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
use mbv_music_model::{MusicAlbum, MusicLibraryRef};
use mbv_queue::{QueueItem, ServiceKind};
use rand::seq::SliceRandom;

use super::fetch::subsonic_album_listing;

/// The one toast a Subsonic play or enqueue shows for an Owner that cannot hold
/// its items (spec `ctrl-protocol`, scenario *Client attached to an Owner
/// without the capability*): the Client sends the item nowhere, and says why.
const SUBSONIC_OWNER_UNAVAILABLE: &str = "This Player owner cannot play Subsonic items";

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
            // library, so it has no Music to play.
            ServiceKind::Audiobookshelf => {}
            ServiceKind::Subsonic => self.play_subsonic_music(library, &target, shuffle),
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
            // append.
            ServiceKind::Audiobookshelf => {}
            ServiceKind::Subsonic => self.enqueue_subsonic_music(library, &target, shuffle),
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
        let Some(mut items) = self.subsonic_music_items(library, target) else {
            return;
        };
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
            return;
        }
        let source = if shuffle {
            items.shuffle(&mut rand::rng());
            mbv_queue::QueueSource::Shuffle
        } else {
            mbv_queue::QueueSource::Unknown
        };
        let target_label = items
            .first()
            .map(|item| item.id().to_owned())
            .unwrap_or_default();
        let folder_name = self.subsonic_folder_name(folder_idx);
        if self.in_non_library_thin_client_mode() {
            tracing::info!(name: "library_route.play.bypassed", target: "library_route", item = %target_label, reason = "non_library_thin_client_owns_playback", "play route bypassed");
        } else {
            self.apply_route_for_library_name(&target_label, &folder_name);
        }
        if !self.has_direct_remote_queue() {
            self.on_queue_replace_silent();
        }
        self.adopt_played_queue_view();
        let sent = self.replace_queue_on_owner(self.queue_edit_target(), items, 0, source);
        if sent == QueueOpEdit::NotApplied {
            return;
        }
        self.advance_user_play_epoch();
        let _ = self
            .player
            .send_command(mbv_ctrl::player::PlayerCommand::SetMute(self.mute_on));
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
        let Some(mut items) = self.subsonic_music_items(library, target) else {
            return;
        };
        if items.is_empty() {
            self.flash("Nothing to enqueue".into(), ToastSeverity::Error);
            return;
        }
        if shuffle {
            items.shuffle(&mut rand::rng());
        }
        let folder_name = self.subsonic_folder_name(folder_idx);
        let resolved = self
            .resolve_route_for_library(&folder_name)
            .map(|(name, _)| name);
        if self.enqueue_route_conflict(resolved.as_ref()) {
            return;
        }
        self.append_on_owner(items, None);
    }

    /// The Subsonic queue items `target` names, in the caller's album order and
    /// then in disc and track order (design D12). Each album's tracks come from
    /// the listing the views cache, or from the album's own folder listing when
    /// the cache holds none; a listing that fails reports its album and answers
    /// `None`. A `Tracks` target is Emby-typed, so a Subsonic library resolves
    /// its own sequences from album ids.
    fn subsonic_music_items(
        &mut self,
        library: &MusicLibraryRef,
        target: &MusicTarget,
    ) -> Option<Vec<QueueItem>> {
        let MusicTarget::Albums(album_ids) = target else {
            tracing::info!(
                name: "music.target.unsupported",
                target: "music",
                library_id = %library.library_id,
                "a Subsonic Music target resolves its own track sequence, so the track list is not played"
            );
            return None;
        };
        let mut items = Vec::new();
        for album_id in album_ids {
            let tracks = self.subsonic_album_track_list(album_id)?;
            let (group, album) = self.subsonic_album_row(album_id);
            for track in &tracks {
                items.push(QueueItem::Subsonic(Box::new(mbv_subsonic::queue_item(
                    library, &group, &album, track,
                ))));
            }
        }
        Some(items)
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
        let Some(client) = self.subsonic_runtime.client.clone() else {
            self.flash("Subsonic is unavailable".into(), ToastSeverity::Warning);
            return None;
        };
        match subsonic_album_listing(&client, album_id) {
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
    /// the row the album-level listing that named the album cached. An album no
    /// listing named keeps an empty name, no cover, and the album-only shape's
    /// absent group, so its tracks still play.
    fn subsonic_album_row(&self, album_id: &str) -> (String, MusicAlbum) {
        if let Some((group, row)) = self.subsonic_music.album_row(album_id) {
            return (group.to_owned(), row.clone());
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

    /// The name `getMusicFolders` listed for the folder at `folder_idx`: the
    /// name the library route table is read with (design D12).
    fn subsonic_folder_name(&self, folder_idx: usize) -> String {
        self.subsonic_runtime
            .folders
            .get(folder_idx)
            .and_then(|folder| folder.name.clone())
            .unwrap_or_default()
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
