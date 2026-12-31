//! The Filesystem arms of the Music reads and the level fill (change
//! `add-filesystem-service`, task 8.2): the artist an album's first five tracks
//! vote for, and the album a failed read leaves on its fallback artist.
//!
//! Every read runs through the App's `FilesystemMusicReads` seam, so these tests
//! answer with the rows they name and no test reads a path.

use super::super::fill::filesystem_level_artists;
use crate::app::state::service_setup::FilesystemMusicReads;
use mbv_filesystem::FilesystemError;
use mbv_music_model::{MusicAlbum, MusicTrack};
use std::path::Path;
use std::sync::Arc;

/// The one readable folder these tests browse.
const ROOT: &str = "/music";

/// One album row, as the folder mapping answers it: its id relative to the
/// library root.
fn album_row(id: &str) -> MusicAlbum {
    MusicAlbum {
        id: id.to_owned(),
        name: id.to_owned(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: None,
    }
}

/// One track row naming `artist`, as the folder mapping answers it.
fn track_row(id: &str, artist: &str) -> MusicTrack {
    MusicTrack {
        id: id.to_owned(),
        title: id.to_owned(),
        album_id: String::new(),
        disc: 1,
        number: 1,
        duration_secs: 0,
        artist: artist.to_owned(),
    }
}

/// Reads answering `albums(root, dir)` with `albums`, each album's tracks with
/// `tracks`, and a failed read for the album `unreadable` names.
fn reads(
    albums: Vec<MusicAlbum>,
    tracks: Vec<MusicTrack>,
    unreadable: Option<&'static str>,
) -> FilesystemMusicReads {
    FilesystemMusicReads {
        groups: Arc::new(|_root: &Path, _levels: &[String]| Ok(Vec::new())),
        albums: Arc::new(move |_root: &Path, _dir: &Path| Ok(albums.clone())),
        tracks: Arc::new(move |_root: &Path, album: &Path| {
            if unreadable.is_some_and(|name| album.ends_with(name)) {
                return Err(FilesystemError::NotFound);
            }
            Ok(tracks.clone())
        }),
        covers: Arc::new(|_album: &Path, _first_track: Option<&Path>| None),
        ..FilesystemMusicReads::nothing()
    }
}

/// Contract (spec `filesystem-music-library`, *Artists are resolved from track
/// tags*, scenario *One mistagged track*): the artist of a Filesystem album is
/// the artist most of its first five tracks name, so four tracks of five name
/// the album's artist.
#[test]
fn an_album_takes_the_artist_four_of_its_five_tracks_name() {
    let tracks = vec![
        track_row("one", "De La Soul"),
        track_row("two", "Other"),
        track_row("three", "De La Soul"),
        track_row("four", "De La Soul"),
        track_row("five", "De La Soul"),
    ];
    let reads = reads(vec![album_row("First Album")], tracks, None);

    let (artists, counts, _) = filesystem_level_artists(&reads, Path::new(ROOT), ROOT);

    assert_eq!(
        artists,
        vec![(format!("{ROOT}/First Album"), "De La Soul".to_string())],
        "the artist four tracks name wins the vote"
    );
    assert_eq!(
        counts,
        vec![(format!("{ROOT}/First Album"), 5)],
        "the album reports the count its read gave"
    );
}

/// Contract (spec `filesystem-music-library`, *Artists are resolved from track
/// tags*, scenario *An album folder cannot be read*): a failed album read leaves
/// that album on its fallback artist and loses neither the level's other albums
/// nor their counts.
#[test]
fn a_failed_album_read_keeps_the_album_on_its_fallback_artist() {
    let tracks = vec![track_row("one", "De La Soul")];
    let reads = reads(
        vec![album_row("First Album"), album_row("Gone Album")],
        tracks,
        Some("Gone Album"),
    );

    let (artists, counts, _) = filesystem_level_artists(&reads, Path::new(ROOT), ROOT);

    assert_eq!(
        artists,
        vec![(format!("{ROOT}/First Album"), "De La Soul".to_string())],
        "the album whose read failed has no voted artist, so it keeps its fallback"
    );
    assert_eq!(
        counts,
        vec![(format!("{ROOT}/First Album"), 1)],
        "a failed read loses no count of the albums that answered"
    );
}
