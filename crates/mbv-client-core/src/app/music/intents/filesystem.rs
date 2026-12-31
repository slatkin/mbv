//! The Filesystem arms of the Music play and enqueue intents (change
//! `add-filesystem-service`, task 8.6, design D11): each arm starts one worker
//! read of the target's album folders, because reading a folder reads its file
//! tags, and the queue edit the read was for lands on the core thread once the
//! rows arrive.
//!
//! A play carries its own serial. Two plays can read for different lengths of
//! time, so a first play whose reads finish after a second play's are dropped:
//! the queue keeps the album the user asked for last.

use std::path::PathBuf;

use super::MusicTarget;
use crate::app::dispatch::actions::CONNECTION_LOST_MESSAGE;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::music::filesystem;
use crate::app::state::events::FilesystemBlockEdit;
use crate::app::{App, LibEvent, MusicEvent};
use mbv_music_model::MusicLibraryRef;

/// The one toast a Filesystem play or enqueue shows for an Owner that cannot
/// hold its items (spec `ctrl-protocol`, scenario *Client sends to an owner
/// without the capability*): the Client sends the item nowhere, and says why.
const FILESYSTEM_OWNER_UNAVAILABLE: &str = "This Player owner cannot play Filesystem tracks";

/// The message a play or an append shows when the album folder cannot be read:
/// the mount is gone, or the folder no longer holds these tracks.
const FILESYSTEM_READ_FAILED: &str = "Couldn't read the album folder";

impl App {
    /// The Filesystem arm of [`App::play_music`] (design D11): the albums'
    /// tracks read off the core thread, as this machine's queue items, and the
    /// folder name's route. The serial the read carries makes a slower first
    /// play give way to a later one.
    pub(super) fn play_filesystem_music(
        &mut self,
        library: &MusicLibraryRef,
        target: &MusicTarget,
        shuffle: bool,
    ) {
        let Some((albums, start_track)) = self.filesystem_target(library, target) else {
            return;
        };
        if !self.filesystem_intent_ready(library) {
            return;
        }
        // The play counts as a user play when it is requested, as a synchronous
        // play does at its own submit (PR 1174 review). Its landing then does not
        // move the epoch, so a landing cannot count against a later play.
        self.advance_user_play_epoch();
        let edit = FilesystemBlockEdit::Play {
            serial: self.filesystem_music.next_play_serial(),
            epoch: self.user_play_epoch(),
            shuffle,
        };
        self.spawn_filesystem_block(library, &albums, start_track.as_deref(), edit);
    }

    /// The Filesystem arm of [`App::enqueue_music`] (design D11): the same
    /// block, appended from its start slot on. An append reorders no queue, so
    /// it carries no serial and two appends land in the order they arrive.
    pub(super) fn enqueue_filesystem_music(
        &mut self,
        library: &MusicLibraryRef,
        target: &MusicTarget,
        shuffle: bool,
        before: Option<u64>,
    ) {
        let Some((albums, start_track)) = self.filesystem_target(library, target) else {
            return;
        };
        if !self.filesystem_intent_ready(library) {
            return;
        }
        let edit = FilesystemBlockEdit::Enqueue { shuffle, before };
        self.spawn_filesystem_block(library, &albums, start_track.as_deref(), edit);
    }

    /// Play all audio tracks under `dir` recursively in tree order (change
    /// `add-filesystem-service`, task 8.10).
    pub fn play_filesystem_folder(
        &mut self,
        library: &MusicLibraryRef,
        dir: &str,
        start_track: Option<&str>,
        shuffle: bool,
    ) {
        if !self.filesystem_intent_ready(library) {
            return;
        }
        self.advance_user_play_epoch();
        let edit = FilesystemBlockEdit::Play {
            serial: self.filesystem_music.next_play_serial(),
            epoch: self.user_play_epoch(),
            shuffle,
        };
        self.spawn_filesystem_folder_block(library, dir, start_track, edit);
    }

    /// Enqueue all audio tracks under `dir` recursively in tree order (change
    /// `add-filesystem-service`, task 8.10).
    pub fn enqueue_filesystem_folder(
        &mut self,
        library: &MusicLibraryRef,
        dir: &str,
        start_track: Option<&str>,
        shuffle: bool,
        before: Option<u64>,
    ) {
        if !self.filesystem_intent_ready(library) {
            return;
        }
        let edit = FilesystemBlockEdit::Enqueue { shuffle, before };
        self.spawn_filesystem_folder_block(library, dir, start_track, edit);
    }

    fn spawn_filesystem_folder_block(
        &self,
        library: &MusicLibraryRef,
        dir: &str,
        start_track: Option<&str>,
        edit: FilesystemBlockEdit,
    ) {
        let reads = self.filesystem_music.reads();
        let generation = self.filesystem_runtime.gate.generation();
        let root = PathBuf::from(&library.library_id);
        let dir_path = PathBuf::from(dir);
        let library_id = library.library_id.clone();
        let library = library.clone();
        let origin = filesystem::this_machine().to_owned();
        let start_track = start_track.map(ToOwned::to_owned);
        let tx = self.channels.lib_tx.clone();
        std::thread::spawn(move || {
            let block = filesystem::folder_queue_block(
                &reads,
                &root,
                &library_id,
                &origin,
                &dir_path,
                start_track.as_deref(),
            );
            let _ = tx.send(LibEvent::Music(MusicEvent::FilesystemBlockBuilt {
                generation,
                library,
                edit,
                block,
            }));
        });
    }

    /// The checks both Filesystem arms run before they read a folder: the
    /// folder is one the Service can read, the Owner admits Filesystem items,
    /// and the remote link is up. A no answers one toast and starts no read.
    fn filesystem_intent_ready(&mut self, library: &MusicLibraryRef) -> bool {
        if self
            .filesystem_music_folder_index_of(&library.library_id)
            .is_none()
        {
            tracing::info!(
                name: "music.filesystem_target.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the folder is not readable, so the Music target is not read"
            );
            return false;
        }
        if !self.player.can_admit_filesystem() {
            self.flash(FILESYSTEM_OWNER_UNAVAILABLE.into(), ToastSeverity::Error);
            return false;
        }
        if self.player.is_remote_disconnected() {
            self.flash(CONNECTION_LOST_MESSAGE.into(), ToastSeverity::Warning);
            return false;
        }
        true
    }

    /// The send-side check every Filesystem submission runs (PR 1174 review):
    /// a submission that carries a Filesystem item goes to no Player owner that
    /// did not negotiate `filesystem-queue`. `owner_admits` is that owner's
    /// answer. Returns `true` and shows the toast when the submission is
    /// refused, so the caller sends nothing.
    pub(in crate::app) fn refuse_filesystem_submission(
        &mut self,
        has_filesystem: bool,
        owner_admits: bool,
    ) -> bool {
        if !has_filesystem || owner_admits {
            return false;
        }
        self.flash(FILESYSTEM_OWNER_UNAVAILABLE.into(), ToastSeverity::Error);
        true
    }

    /// Start one worker read of `albums` for `edit`: the folder reads and the
    /// queue items they build run off the core thread, and the block lands on
    /// the shared library channel under the folder list change's own
    /// generation, so a read that change outlived places no item.
    fn spawn_filesystem_block(
        &self,
        library: &MusicLibraryRef,
        albums: &[String],
        start_track: Option<&str>,
        edit: FilesystemBlockEdit,
    ) {
        let reads = self.filesystem_music.reads();
        let generation = self.filesystem_runtime.gate.generation();
        let root = PathBuf::from(&library.library_id);
        let library_id = library.library_id.clone();
        let library = library.clone();
        let origin = filesystem::this_machine().to_owned();
        let albums = albums.to_vec();
        let start_track = start_track.map(ToOwned::to_owned);
        let tx = self.channels.lib_tx.clone();
        std::thread::spawn(move || {
            let block = filesystem::queue_block(
                &reads,
                &root,
                &library_id,
                &origin,
                &albums,
                start_track.as_deref(),
            );
            let _ = tx.send(LibEvent::Music(MusicEvent::FilesystemBlockBuilt {
                generation,
                library,
                edit,
                block,
            }));
        });
    }

    /// Land one built Filesystem block (design D11): the read's own generation
    /// and, for a play, its serial decide whether the block still speaks for
    /// the queue. The block is submitted through the same replacement and
    /// append the other Music screens run.
    pub(in crate::app) fn land_filesystem_block_built(
        &mut self,
        generation: mbv_core::service_runtime::SetupGeneration,
        library: &MusicLibraryRef,
        edit: FilesystemBlockEdit,
        block: Result<filesystem::QueueBlock, mbv_filesystem::FilesystemError>,
    ) {
        if !self.filesystem_runtime.accepts(generation) {
            return;
        }
        // A later user play from any Service moves the epoch past this play's,
        // and a later Filesystem play also moves the serial past it. Either one
        // means the queue belongs to that later play (PR 1174 review).
        if let FilesystemBlockEdit::Play { serial, epoch, .. } = edit
            && (!self.filesystem_music.accepts_play(serial) || self.user_play_epoch() != epoch)
        {
            tracing::info!(
                name: "music.filesystem_play.superseded",
                target: "music",
                library_id = %library.library_id,
                "a later play replaced the queue, so the block this read built is dropped"
            );
            return;
        }
        let Some(folder_idx) = self.filesystem_music_folder_index_of(&library.library_id) else {
            tracing::info!(
                name: "music.filesystem_block.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the folder is no longer readable, so the block it read is dropped"
            );
            return;
        };
        let block = match block {
            Ok(block) => block,
            Err(error) => {
                tracing::info!(
                    name: "music.filesystem_block.failed",
                    target: "music",
                    library_id = %library.library_id,
                    error = %error,
                    "the album folder could not be read, so the queue keeps its blocks"
                );
                self.flash(
                    format!("{FILESYSTEM_READ_FAILED}: {error}"),
                    ToastSeverity::Error,
                );
                return;
            }
        };
        // A target that named one track starts at that track, and a track the
        // album folders no longer hold reports the miss instead of starting the
        // album the track left.
        if block.names_track && block.start_idx.is_none() {
            tracing::info!(
                name: "music.filesystem_block.no_start",
                target: "music",
                library_id = %library.library_id,
                "the named track is not in the album folders, so the queue keeps its blocks"
            );
            return;
        }
        let start_idx = block.start_idx.unwrap_or(0);
        let folder_name = self
            .filesystem_music_folder_name(folder_idx)
            .unwrap_or_default()
            .to_owned();
        match edit {
            FilesystemBlockEdit::Play { shuffle, .. } => {
                self.play_music_block(
                    block.items,
                    start_idx,
                    block.names_track,
                    shuffle,
                    &folder_name,
                );
            }
            FilesystemBlockEdit::Enqueue { shuffle, before } => {
                self.enqueue_music_block(block.items, start_idx, shuffle, before, &folder_name);
            }
        }
    }
}

impl App {
    /// The album folders `target` names, and the absolute row id of the track a
    /// play starts at (design D12): an album row names its folder, an artist row
    /// its albums in the caller's order, and a track row its album and the track
    /// in it. An `ArtistTrack` names the one album whose cached listing holds the
    /// track (design D2), and answers `None` when no listing holds it. A track
    /// sequence is Emby-typed, so a Filesystem destination never builds one.
    fn filesystem_target(
        &self,
        library: &MusicLibraryRef,
        target: &MusicTarget,
    ) -> Option<(Vec<String>, Option<String>)> {
        match target {
            MusicTarget::Albums(albums) => Some((albums.clone(), None)),
            MusicTarget::AlbumTrack { album_id, track_id } => {
                Some((vec![album_id.clone()], Some(track_id.clone())))
            }
            MusicTarget::ArtistTrack {
                album_ids,
                track_id,
            } => {
                let album = album_ids.iter().find(|album_id| {
                    self.filesystem_music
                        .album_tracks(album_id)
                        .is_some_and(|tracks| tracks.iter().any(|track| track.id == *track_id))
                });
                let Some(album) = album else {
                    tracing::info!(
                        name: "music.filesystem_artist_track.missing",
                        target: "music",
                        library_id = %library.library_id,
                        track_id,
                        "no cached album listing holds the named track, so nothing is played"
                    );
                    return None;
                };
                Some((vec![album.clone()], Some(track_id.clone())))
            }
            MusicTarget::Tracks { .. } => {
                tracing::info!(
                    name: "music.target.unsupported",
                    target: "music",
                    library_id = %library.library_id,
                    "a Filesystem Music target names its own album folders, so the track list is not played"
                );
                None
            }
        }
    }
}
