//! Maps folder-view entries to the Service-neutral Music rows of
//! `mbv-music-model` (add-subsonic-service D1, D6): the group, album, and track
//! rows, the album's track assembly, the five-track artist vote, and the fields
//! of one queue slot.
//!
//! Folder view carries no album artist and no child count, so an album row is
//! built from the folder's own tags alone and its artist is voted from its
//! tracks by [`vote_artist`]. Nothing here contacts the server: the client
//! fetches the listings ([`crate::SubsonicClient`]) and this module shapes them.

use mbv_music_model::{MusicAlbum, MusicGroup, MusicLibraryRef, MusicTrack};

use crate::dto::{DirectoryChild, IndexChild};

/// How many of an album's first tracks the artist vote samples, the same sample
/// the Emby fill votes over.
pub const ARTIST_VOTE_SAMPLE: usize = 5;

/// The neutral group row of one `getIndexes` entry at the group level.
///
/// An entry that reports `albumCount` 0 holds no child folder, so it is not a
/// group (design D6). An entry that reports no count is kept as a group of
/// unknown size, as an album-level folder with no child count is kept.
#[must_use]
pub fn music_group(entry: &IndexChild) -> Option<MusicGroup> {
    match entry.album_count {
        Some(0) => None,
        count => Some(MusicGroup {
            id: entry.id.clone(),
            name: entry.name.clone().unwrap_or_default(),
            child_count: count,
        }),
    }
}

/// The neutral album row of one `getIndexes` entry in the album-only shape,
/// where the library's own index list is the album list of one implicit group.
///
/// The entry names the album folder and its cover, and nothing else: folder view
/// carries no year and no album artist.
#[must_use]
pub fn music_album_from_entry(entry: &IndexChild) -> MusicAlbum {
    MusicAlbum {
        id: entry.id.clone(),
        name: entry.name.clone().unwrap_or_default(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: entry.cover_art.clone(),
    }
}

/// The neutral album row of one album-level folder.
///
/// The row is always built, because folder view reports no child count for an
/// album folder and the level therefore keeps every folder it lists (design
/// D6). The folder's cover id is the server's cover tag of the folder itself.
#[must_use]
pub fn music_album_from_folder(child: &DirectoryChild) -> MusicAlbum {
    MusicAlbum {
        id: child.id.clone(),
        name: child.title.clone().unwrap_or_default(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: child.cover_art.clone(),
    }
}

/// One track of a Subsonic album: the neutral track row plus the stored file's
/// extension, the one playback fact only a Subsonic item carries (design D10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubsonicTrack {
    /// The neutral row the shared Music flow reads.
    pub track: MusicTrack,
    /// The extension the server reports for the stored file, with no dot.
    pub suffix: Option<String>,
}

/// The neutral track row of one audio child of a directory, under the album
/// that owns it.
#[must_use]
pub fn music_track(child: &DirectoryChild, album_id: &str) -> SubsonicTrack {
    SubsonicTrack {
        track: MusicTrack {
            id: child.id.clone(),
            title: child.title.clone().unwrap_or_default(),
            album_id: album_id.to_owned(),
            disc: child.disc_number.unwrap_or(0),
            number: child.track.unwrap_or(0),
            duration_secs: u64::from(child.duration.unwrap_or(0)),
            artist: child.artist.clone().unwrap_or_default(),
        },
        suffix: child.suffix.clone(),
    }
}

/// The tracks of one album, in disc and track order: the album folder's own
/// audio children, then the audio children of each sub-folder in the album
/// folder's listing order (design D6, one level deep).
///
/// A track's disc is its own `discNumber` tag when it carries one. A track with
/// no tag takes the position of the folder that holds it, the album folder
/// first and then its sub-folders, because the files of a multi-disc album
/// often carry no disc tag and only the folder says which disc they are on.
#[must_use]
pub fn album_tracks(
    album_id: &str,
    folder: &[DirectoryChild],
    discs: &[Vec<DirectoryChild>],
) -> Vec<SubsonicTrack> {
    let listings = std::iter::once(folder).chain(discs.iter().map(Vec::as_slice));
    let mut ordered: Vec<(u32, u32, SubsonicTrack)> = Vec::new();
    for (position, children) in listings.enumerate() {
        let folder_disc = u32::try_from(position).unwrap_or(u32::MAX);
        for child in children.iter().filter(|child| !child.is_dir) {
            let track = music_track(child, album_id);
            let disc = child.disc_number.unwrap_or(folder_disc);
            ordered.push((disc, track.track.number, track));
        }
    }
    ordered.sort_by_key(|(disc, number, _)| (*disc, *number));
    ordered.into_iter().map(|(_, _, track)| track).collect()
}

/// The artist an album belongs to: the artist that most of its first
/// [`ARTIST_VOTE_SAMPLE`] tracks name, the first one seen winning a tie, as the
/// Emby fill votes.
///
/// A track that names no artist does not vote. `None` means that no sampled
/// track names one, so the album falls back to the artist parsed from its folder
/// name, and then to `Unknown Artist`.
#[must_use]
pub fn vote_artist(tracks: &[SubsonicTrack]) -> Option<String> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    let named = tracks
        .iter()
        .take(ARTIST_VOTE_SAMPLE)
        .map(|track| track.track.artist.as_str())
        .filter(|artist| !artist.is_empty());
    for artist in named {
        match counts.iter_mut().find(|(seen, _)| *seen == artist) {
            Some(entry) => entry.1 += 1,
            None => counts.push((artist, 1)),
        }
    }
    counts
        .into_iter()
        .enumerate()
        .max_by_key(|(index, (_, count))| (*count, std::cmp::Reverse(*index)))
        .map(|(_, (artist, _))| artist.to_owned())
}

/// The fields of one Subsonic queue slot (design D10): the identity of the track
/// inside its library, its presentation, and the extension the Cast resolve maps
/// to a receiver content type.
///
/// `mbv-queue` owns the queue item itself and its serde identity. This is the
/// shape the builder hands it, so the child entry's `suffix` reaches the item
/// through one mapping and no Client repeats it. No credential, URL, or token
/// is part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubsonicQueueFields {
    /// The Music folder the track was listed under.
    pub library_id: String,
    /// The group the album sits in, empty in the album-only shape.
    pub group_id: String,
    /// The album folder of the track.
    pub album_id: String,
    /// The track's own id.
    pub track_id: String,
    /// The track's title, as the file's tag reports it.
    pub title: String,
    /// The track's artist, as the file's tag reports it.
    pub artist: String,
    /// The album folder's name.
    pub album: String,
    /// The track's length in whole seconds.
    pub duration_secs: u64,
    /// The album's cover id, absent when the album has no cover.
    pub cover_id: Option<String>,
    /// The stored file's extension, with no dot.
    pub suffix: Option<String>,
}

/// Builds the queue fields of one track of `album` in `library`, carrying the
/// track's own `suffix` onto the built item. `group_id` is empty in the
/// album-only shape, which has no group level.
#[must_use]
pub fn queue_item(
    library: &MusicLibraryRef,
    group_id: &str,
    album: &MusicAlbum,
    track: &SubsonicTrack,
) -> SubsonicQueueFields {
    SubsonicQueueFields {
        library_id: library.library_id.clone(),
        group_id: group_id.to_owned(),
        album_id: album.id.clone(),
        track_id: track.track.id.clone(),
        title: track.track.title.clone(),
        artist: track.track.artist.clone(),
        album: album.name.clone(),
        duration_secs: track.track.duration_secs,
        cover_id: album.cover_id.clone(),
        suffix: track.suffix.clone(),
    }
}
