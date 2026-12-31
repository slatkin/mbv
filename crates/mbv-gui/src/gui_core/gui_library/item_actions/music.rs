//! The Music destination's item actions (add-subsonic-service design D2, D3,
//! D12; gui-music-artist-page design D2, D4): the artist page's play, enqueue,
//! and track entries, the album and track rows a Music list plays, and the
//! member lookup each one routes through. Every step reads the destination's
//! own album store, so an aggregate destination's lead never decides the
//! library a row plays inside.

use mbv_client_core::MusicTarget;
use mbv_music_model::{MusicLibraryRef, MusicService};

use super::super::music::MusicRowTarget;
use super::super::projection::album_key;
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
    app.play_music(&library, intent_target(target), shuffle);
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
    app.enqueue_music(&library, intent_target(target), false, before);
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
    let members = aggregate::music_members(app, dest);
    album_ids
        .iter()
        .find_map(|album_id| member_holding_album(gui, &members, album_id))
        .unwrap_or(dest)
}

/// Start the track loads of `album_ids` for the destination `dest`
/// (gui-music-artist-page design D3; change `add-subsonic-service` design D13):
/// the core's bounded, deduplicated Emby fan-out, or the Service's own album
/// loads, one per album. A destination that names no library starts nothing.
pub(in crate::gui_core::gui_library) fn load_music_album_tracks(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: Vec<String>,
) {
    match dest.service {
        MusicService::Emby => app.request_albums_tracks(album_ids),
        MusicService::Subsonic | MusicService::Filesystem => {
            let members = aggregate::music_members(app, dest);
            for album_id in album_ids {
                let member = member_holding_album(gui, &members, &album_id).unwrap_or(dest);
                let Some(library) = member.library_ref(app) else {
                    continue;
                };
                app.music_fetch_album_tracks(&library, &album_id);
            }
        }
    }
}

/// The member library whose album store holds `album_id`, as the destination
/// the row's play, add, or load routes through (`aggregate-libraries` design
/// D7; `close-music-model-seam` design D5): the store keys every album under
/// its own member, so the album's entry names the library. The walk covers the
/// destination's own Service's members. `None` when no member of `dest` holds
/// the album.
pub(in crate::gui_core::gui_library) fn stored_album_destination(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_id: &str,
) -> Option<MusicDestination> {
    member_holding_album(gui, &aggregate::music_members(app, dest), album_id)
}

/// The first of `members` whose album store holds `album_id`, in the member
/// order `aggregate::music_members` gives (`close-music-model-seam` design D5).
/// Callers build the member list once and look each album up in it, so the
/// walk over the Service's catalog runs once per call site, not once per album.
pub(in crate::gui_core::gui_library) fn member_holding_album(
    gui: &GuiClientState,
    members: &[MusicDestination],
    album_id: &str,
) -> Option<MusicDestination> {
    members
        .iter()
        .copied()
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
/// album by its id, the artist row's albums in their order, or the album and
/// track a track row names. The Music seam resolves the track's sequence for
/// the row's Service (gui-music-artist-page design D2).
fn intent_target(target: &MusicRowTarget) -> MusicTarget {
    match target {
        MusicRowTarget::Album(album_id) => MusicTarget::Albums(vec![album_id.clone()]),
        // An artist row fans out over its albums, as the artist page's own
        // Play, Shuffle, and Enqueue do (gui-music-artist-page design D2).
        MusicRowTarget::Artist(album_ids) => MusicTarget::Albums(album_ids.clone()),
        MusicRowTarget::Track { album_id, track_id } => MusicTarget::AlbumTrack {
            album_id: album_id.clone(),
            track_id: track_id.clone(),
        },
    }
}

/// The destination an artist page's track plays inside (PR #1176 review): for a
/// folder Service, the member holding the album whose cached listing holds the
/// track, so a page whose albums span members routes the track to its own
/// album's member. An Emby page, or a page whose listings hold no such track,
/// keeps `artist_destination`.
fn artist_track_destination(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
    track_id: &str,
) -> MusicDestination {
    match dest.service {
        MusicService::Emby => artist_destination(app, gui, dest, album_ids),
        MusicService::Subsonic | MusicService::Filesystem => {
            let members = aggregate::music_members(app, dest);
            album_ids
                .iter()
                .find(|album_id| {
                    app.music_album_tracks(&album_key(dest, album_id))
                        .iter()
                        .any(|track| track.id == track_id)
                })
                .and_then(|album_id| member_holding_album(gui, &members, album_id))
                .unwrap_or_else(|| artist_destination(app, gui, dest, album_ids))
        }
    }
}

/// Play the artist page's track `track_id` (gui-music-artist-page design D2,
/// D4): the page's albums in the shown order and the track the play starts at.
/// The Music seam resolves the sequence for the library's Service, inside the
/// member library of the album the track belongs to.
pub(in crate::gui_core::gui_library) fn play_artist_track(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
    track_id: &str,
) {
    let dest = artist_track_destination(app, gui, dest, album_ids, track_id);
    let Some(library) = music_library(app, dest, "playArtistTrack") else {
        return;
    };
    app.play_music(
        &library,
        MusicTarget::ArtistTrack {
            album_ids: album_ids.to_vec(),
            track_id: track_id.to_string(),
        },
        false,
    );
}
