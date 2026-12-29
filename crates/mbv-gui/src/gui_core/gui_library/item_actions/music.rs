//! The Music destination's item actions (add-subsonic-service design D2, D3,
//! D12; gui-music-artist-page design D2, D4): the artist page's play, enqueue,
//! and track entries, the album and track rows a Music list plays, and the
//! member lookup each one routes through. Every step reads the destination's
//! own album store, so an aggregate destination's lead never decides the
//! library a row plays inside.

use mbv_client_core::MusicTarget;
use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicKey, MusicLibraryRef};
use mbv_queue::ServiceKind;
use mbv_ui_model::ui_util::{is_playable, sort_audio_tracks};

use super::super::music::MusicRowTarget;
use super::super::tabs::MusicDestination;
use super::super::{aggregate, log_ignored_library_command};
use super::stored_albums;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// Play the artist whose albums are `album_ids` (design D8;
/// gui-music-artist-page design D2): the albums in the caller's order, through
/// the Music seam's album fan-out, shuffled when `shuffle` is set.
pub(super) fn play_artist(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
    shuffle: bool,
) {
    let command = if shuffle {
        "shuffleArtist"
    } else {
        "playArtist"
    };
    let dest = artist_destination(app, gui, dest, album_ids);
    let Some(library) = music_library(app, dest, command) else {
        return;
    };
    if album_ids.is_empty() {
        log_ignored_library_command(
            command,
            format_args!("the album ids name no album the Service data holds"),
        );
        return;
    }
    app.play_music(&library, MusicTarget::Albums(album_ids.to_vec()), shuffle);
}

/// Add the artist whose albums are `album_ids` to the queue
/// (gui-music-artist-page design D2): the albums in the caller's order, through
/// the Music seam's album append, whose one append enters ahead of the resolved
/// `before` anchor (`gui-native-drag-and-drop` design D12).
pub(super) fn enqueue_artist(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
    before: Option<u64>,
) {
    let dest = artist_destination(app, gui, dest, album_ids);
    let Some(library) = music_library(app, dest, "addArtistToQueue") else {
        return;
    };
    if album_ids.is_empty() {
        log_ignored_library_command(
            "addArtistToQueue",
            format_args!("the album ids name no album the Service data holds"),
        );
        return;
    }
    app.enqueue_music(
        &library,
        MusicTarget::Albums(album_ids.to_vec()),
        false,
        before,
    );
}

/// Play the Music row `target` of `dest` (add-subsonic-service design D12):
/// the album fan-out, or the row's track, through `App::play_music` inside the
/// album's own member library. `shuffle` reorders an album fan-out only, as
/// the intent's own contract states.
pub(in crate::gui_core::gui_library) fn play_music_row(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    target: &MusicRowTarget,
    shuffle: bool,
) {
    let dest = music_row_destination(app, gui, dest, target);
    let Some(library) = music_library(app, dest, "play") else {
        return;
    };
    let Some(target) = intent_target(app, dest, target, "play") else {
        return;
    };
    app.play_music(&library, target, shuffle);
}

/// Add the Music row `target` of `dest` to the queue (add-subsonic-service
/// design D12), through `App::enqueue_music` inside the album's own member
/// library, ahead of the resolved `before` anchor (`gui-native-drag-and-drop`
/// design D12).
pub(in crate::gui_core::gui_library) fn enqueue_music_row(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    target: &MusicRowTarget,
    before: Option<u64>,
) {
    let dest = music_row_destination(app, gui, dest, target);
    let Some(library) = music_library(app, dest, "addToQueue") else {
        return;
    };
    let Some(target) = intent_target(app, dest, target, "addToQueue") else {
        return;
    };
    app.enqueue_music(&library, target, false, before);
}

/// The destination a Music row plays inside (add-subsonic-service design D3;
/// `aggregate-libraries` design D7): the member library whose album store
/// holds the row's album, so an aggregate destination's lead never decides the
/// route. A row whose album no store holds keeps `dest`, and the row lookup
/// then reports the staleness.
pub(crate) fn music_row_destination(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    target: &MusicRowTarget,
) -> MusicDestination {
    stored_album_destination(app, gui, dest, target.album_id()).unwrap_or(dest)
}

/// The destination an artist's album list plays inside (design D7): the first
/// album's own member library, which is where the fan-out's sequence starts,
/// so an aggregate destination's lead never decides the route. A list no store
/// holds keeps `dest`.
fn artist_destination(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
) -> MusicDestination {
    album_ids
        .iter()
        .find_map(|album_id| stored_album_destination(app, gui, dest, album_id))
        .unwrap_or(dest)
}

/// Start the track loads of `album_ids` for the destination `dest`
/// (gui-music-artist-page design D3; change `add-subsonic-service` design D13):
/// the core's bounded, deduplicated Emby fan-out, or the Service's own album
/// loads, one per album. A destination that names no library starts nothing.
pub(in crate::gui_core::gui_library) fn load_music_album_tracks(
    app: &mut App,
    dest: MusicDestination,
    album_ids: Vec<String>,
) {
    match dest.service {
        ServiceKind::Emby => app.request_albums_tracks(album_ids),
        ServiceKind::Subsonic | ServiceKind::Filesystem => {
            let Some(library) = dest.library_ref(app) else {
                return;
            };
            for album_id in album_ids {
                app.music_fetch_album_tracks(&library, &album_id);
            }
        }
        // The Audiobookshelf Service holds no Music album to load.
        ServiceKind::Audiobookshelf => {}
    }
}

/// The member library whose album store holds `album_id`, as the destination
/// the row's play or add routes through (`aggregate-libraries` design D7): the
/// store keys every album under its own member, so the album's entry names the
/// library. `None` when no member of `dest` holds the album.
fn stored_album_destination(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_id: &str,
) -> Option<MusicDestination> {
    aggregate::members(app, dest.lib_idx)
        .iter()
        .map(|&lib_idx| dest.with_library_index(lib_idx))
        .find(|member| stored_albums(gui, *member).any(|album| album.id == album_id))
}

/// The library the Music destination names, or `None` when its Service's
/// catalog holds no such library: a stale destination logs and changes
/// nothing (add-subsonic-service design D3).
fn music_library(
    app: &App,
    dest: MusicDestination,
    command: &'static str,
) -> Option<MusicLibraryRef> {
    let library = dest.library_ref(app);
    if library.is_none() {
        log_ignored_library_command(
            command,
            format_args!(
                "the destination {:?}:{} names no library the Service holds",
                dest.service, dest.lib_idx
            ),
        );
    }
    library
}

/// The seam target a Music row names (add-subsonic-service design D12): an
/// album by its id, the artist row's albums in their order, or the track
/// sequence the row plays. A track of an Emby destination resolves through the
/// album's cached playable tracklist — the whole album from the track on when
/// the library playback policy's autoload rule is on, and the one track
/// otherwise — and a track of a Subsonic destination names its album and start
/// track, because its queue items are built from the album's folder listing
/// rather than from a cached `EmbyItem` list. A track whose album the cache
/// does not hold logs and answers nothing.
fn intent_target(
    app: &App,
    dest: MusicDestination,
    target: &MusicRowTarget,
    command: &'static str,
) -> Option<MusicTarget> {
    match target {
        MusicRowTarget::Album(album_id) => Some(MusicTarget::Albums(vec![album_id.clone()])),
        // An artist row fans out over its albums, as the artist page's own
        // Play, Shuffle, and Enqueue do (gui-music-artist-page design D2).
        MusicRowTarget::Artist(album_ids) => Some(MusicTarget::Albums(album_ids.clone())),
        // A folder Service's track row plays its album from the named track
        // (design D12), so no cached tracklist is needed: the album folder's
        // own read names the sequence.
        MusicRowTarget::Track { album_id, track_id }
            if matches!(
                dest.service,
                ServiceKind::Subsonic | ServiceKind::Filesystem
            ) =>
        {
            Some(MusicTarget::AlbumTrack {
                album_id: album_id.clone(),
                track_id: track_id.clone(),
            })
        }
        MusicRowTarget::Track { album_id, track_id } => {
            let Some((tracks, start_idx)) = app.resolve_playable_album_tracks(album_id, track_id)
            else {
                log_ignored_library_command(
                    command,
                    format_args!("the album {album_id} holds no cached playable tracklist"),
                );
                return None;
            };
            if app.autoload_enabled() {
                return Some(MusicTarget::Tracks { tracks, start_idx });
            }
            let track = tracks.into_iter().nth(start_idx)?;
            Some(MusicTarget::Tracks {
                tracks: vec![track],
                start_idx: 0,
            })
        }
    }
}

/// Play the artist page's track `track_id` (gui-music-artist-page design
/// D4): the sequence is each album's cached playable tracks in `album_ids`
/// order, every album sorted in disc and track order, concatenated, and
/// playback starts at the track through the shared artist-tracks play path,
/// inside the first album's own member library. An album the cache does not
/// hold yet adds nothing to the sequence — its miss logs and the
/// concatenation continues; only a `track_id` the sequence does not hold logs
/// and plays nothing.
pub(in crate::gui_core::gui_library) fn play_artist_track(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
    track_id: &str,
) {
    let dest = artist_destination(app, gui, dest, album_ids);
    let Some(library) = music_library(app, dest, "playArtistTrack") else {
        return;
    };
    // A folder Service's track plays its album from that track (change
    // `add-subsonic-service` design D12): the listing that holds the track
    // names the album, and the Service builds the sequence from the album's
    // own folder listing.
    if matches!(
        library.service,
        ServiceKind::Subsonic | ServiceKind::Filesystem
    ) {
        play_folder_artist_track(app, &library, album_ids, track_id);
        return;
    }
    let mut tracks: Vec<EmbyItem> = Vec::new();
    for album_id in album_ids {
        let Some(cached) = app.album_tracks(album_id) else {
            log_ignored_library_command(
                "playArtistTrack",
                format_args!("the album {album_id} holds no cached tracklist"),
            );
            continue;
        };
        let mut album_tracks: Vec<EmbyItem> = cached
            .iter()
            .filter(|track| is_playable(track))
            .cloned()
            .collect();
        sort_audio_tracks(&mut album_tracks);
        tracks.extend(album_tracks);
    }
    let Some(start_idx) = tracks.iter().position(|track| track.id == track_id) else {
        log_ignored_library_command(
            "playArtistTrack",
            format_args!("the track {track_id} is not in the page's cached tracks"),
        );
        return;
    };
    app.play_music(&library, MusicTarget::Tracks { tracks, start_idx }, false);
}

/// Play a folder Service artist page's track (change `add-subsonic-service`
/// design D12; change `add-filesystem-service` task 8.6): the album whose cached
/// listing holds `track_id` is the one the play starts in, so the sequence is
/// that album's tracks in disc and track order from the named track. A track no
/// listing holds logs and plays nothing.
fn play_folder_artist_track(
    app: &mut App,
    library: &MusicLibraryRef,
    album_ids: &[String],
    track_id: &str,
) {
    let album_id = album_ids.iter().find(|album_id| {
        app.music_album_tracks(&MusicKey {
            service: library.service,
            id: (*album_id).clone(),
        })
        .iter()
        .any(|track| track.id == track_id)
    });
    let Some(album_id) = album_id else {
        log_ignored_library_command(
            "playArtistTrack",
            format_args!("the track {track_id} is not in the page's album listings"),
        );
        return;
    };
    app.play_music(
        library,
        MusicTarget::AlbumTrack {
            album_id: album_id.clone(),
            track_id: track_id.to_string(),
        },
        false,
    );
}
