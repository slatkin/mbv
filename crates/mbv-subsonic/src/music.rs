//! Maps folder-view entries to the Service-neutral Music rows of
//! `mbv-music-model` (add-subsonic-service D1, D6): the group, album, and track
//! rows, the album's track assembly, the five-track artist vote, and the queue
//! item of one track (D10).
//!
//! Folder view carries no album artist and no child count, so an album row is
//! built from the folder's own tags alone. The album artist is the one its
//! `getAlbum` tags name ([`crate::SubsonicClient::album_artist`]); an album whose
//! tags name nobody falls back to the artist voted from its tracks by
//! [`vote_artist`]. Nothing here contacts the server: the client fetches the
//! listings and the tags, and this module shapes them.

use mbv_music_model::{MusicAlbum, MusicGroup, MusicLibraryRef, MusicTrack};
use mbv_queue::SubsonicQueueItem;

use crate::dto::{DirectoryChild, IndexChild};

/// Whether a folder named `name` is hidden: a name that starts with a dot, as
/// `.pi` or `.thumbnails`. Folder view has no hidden flag, so the dot is the
/// whole rule. Every listing of root folders and album folders leaves such a
/// folder out, so it is never a group or an album.
#[must_use]
pub fn is_hidden_folder_name(name: Option<&str>) -> bool {
    name.is_some_and(|name| name.starts_with('.'))
}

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
pub fn music_album_from_entry(entry: IndexChild) -> MusicAlbum {
    bare_album(entry.id, entry.name.unwrap_or_default(), entry.cover_art)
}

/// The neutral album row of one album-level folder.
///
/// The row is always built, because folder view reports no child count for an
/// album folder and the level therefore keeps every folder it lists (design
/// D6). The folder's cover id is the server's cover tag of the folder itself.
#[must_use]
pub fn music_album_from_folder(child: DirectoryChild) -> MusicAlbum {
    bare_album(child.id, child.title.unwrap_or_default(), child.cover_art)
}

/// An album row that folder view fills with a name and a cover id only.
fn bare_album(id: String, name: String, cover_id: Option<String>) -> MusicAlbum {
    MusicAlbum {
        id,
        name,
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id,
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
pub fn music_track(child: DirectoryChild, album_id: &str) -> SubsonicTrack {
    SubsonicTrack {
        track: MusicTrack {
            id: child.id,
            title: child.title.unwrap_or_default(),
            album_id: album_id.to_owned(),
            disc: child.disc_number.unwrap_or(0),
            number: child.track.unwrap_or(0),
            duration_secs: u64::from(child.duration.unwrap_or(0)),
            artist: child.artist.unwrap_or_default(),
        },
        suffix: child.suffix,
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
///
/// The children are taken by value: the caller read them for this album and
/// keeps nothing once the rows are built.
#[must_use]
pub fn album_tracks(
    album_id: &str,
    folder: Vec<DirectoryChild>,
    discs: Vec<Vec<DirectoryChild>>,
) -> Vec<SubsonicTrack> {
    let listings = std::iter::once(folder).chain(discs);
    let mut ordered: Vec<(u32, u32, SubsonicTrack)> = Vec::new();
    for (position, children) in listings.enumerate() {
        let folder_disc = u32::try_from(position).unwrap_or(u32::MAX);
        for child in children.into_iter().filter(|child| !child.is_dir) {
            let disc = child.disc_number.unwrap_or(folder_disc);
            let track = music_track(child, album_id);
            ordered.push((disc, track.track.number, track));
        }
    }
    ordered.sort_by_key(|(disc, number, _)| (*disc, *number));
    ordered.into_iter().map(|(_, _, track)| track).collect()
}

/// The artist an album falls back to: the artist that most of its first
/// [`mbv_music_model::ARTIST_VOTE_SAMPLE`] tracks name, the first one seen
/// winning a tie, as the Emby fill votes.
///
/// An album reads its album artist from its tags first
/// ([`crate::SubsonicClient::album_artist`]), and this vote answers the albums
/// whose tags name nobody. A track that names no artist does not vote. `None`
/// means that no sampled track names one, so the album falls back to the artist
/// parsed from its folder name, and then to `Unknown Artist`.
#[must_use]
pub fn vote_artist(tracks: &[SubsonicTrack]) -> Option<String> {
    mbv_music_model::majority_artist(tracks.iter().map(|track| track.track.artist.as_str()))
        .map(str::to_owned)
}

/// Builds the queue item of one track of `album` in `library`, carrying the
/// track's own `suffix` onto the built item. `group_id` is empty in the
/// album-only shape, which has no group level.
///
/// `mbv-queue` owns the queue item and its serde identity. Building it here
/// keeps the child entry's `suffix` in one mapping, so no Client repeats it. No
/// credential, URL, or token is part of it. The track is taken by value: one
/// item is built from it, so its fields move onto the item.
#[must_use]
pub fn queue_item(
    library: &MusicLibraryRef,
    group_id: &str,
    album: &MusicAlbum,
    track: SubsonicTrack,
) -> SubsonicQueueItem {
    SubsonicQueueItem {
        library_id: library.library_id.clone(),
        group_id: group_id.to_owned(),
        album_id: album.id.clone(),
        track_id: track.track.id,
        title: track.track.title,
        artist: track.track.artist,
        album: album.name.clone(),
        duration_secs: track.track.duration_secs,
        cover_id: album.cover_id.clone(),
        suffix: track.suffix,
    }
}
