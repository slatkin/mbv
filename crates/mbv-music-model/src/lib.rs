//! The Service-neutral Music rows that the shared Music flow reads
//! (add-subsonic-service D1). Each provider crate maps its own items to these
//! rows at its own edge; a Subsonic item is never an `EmbyItem`. This crate
//! has no provider dependency — it depends on `mbv-queue` for `ServiceKind`
//! only, so `mbv-emby` and `mbv-subsonic` can both map without a cycle.

/// A Service that holds Music. The set is closed: a Service with no Music has
/// no variant here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MusicService {
    Emby,
    Subsonic,
    Filesystem,
}

impl MusicService {
    /// The queue-level kind of this Service.
    #[must_use]
    pub const fn kind(self) -> mbv_queue::ServiceKind {
        match self {
            Self::Emby => mbv_queue::ServiceKind::Emby,
            Self::Subsonic => mbv_queue::ServiceKind::Subsonic,
            Self::Filesystem => mbv_queue::ServiceKind::Filesystem,
        }
    }
}

/// The identity of any group, album, or track: its id qualified by the
/// Service that owns it, so ids of two Services never collide. An id must be
/// unique within its Service (Emby and Subsonic ids are; Filesystem qualifies
/// every id to its absolute path).
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct MusicKey {
    pub service: MusicService,
    pub id: String,
}

/// The identity of a Music library: the Service plus that Service's library
/// id (an Emby library id, a Subsonic music folder id).
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct MusicLibraryRef {
    pub service: MusicService,
    pub library_id: String,
}

/// One group level of a Music library (a genre/decade folder in Emby, an
/// index entry in Subsonic).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MusicGroup {
    pub id: String,
    pub name: String,
    pub child_count: Option<u32>,
}

/// One `ArtistItems` name/id pair carried onto an album; Subsonic leaves the
/// album's `artist_refs` empty, because folder view carries no artist id.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MusicArtistRef {
    pub id: String,
    pub name: String,
}

/// One album row. `name` is the raw display name, so the folder-name parse in
/// `derive_album_display_name` still runs; `artist` is the tagged album
/// artist, empty when none.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MusicAlbum {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub artist_refs: Vec<MusicArtistRef>,
    pub year: u32,
    pub child_count: Option<u32>,
    pub cover_id: Option<String>,
}

/// One track row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MusicTrack {
    pub id: String,
    pub title: String,
    pub album_id: String,
    pub disc: u32,
    pub number: u32,
    pub duration_secs: u64,
    pub artist: String,
}

/// How many track rows of an album the artist vote samples: the per-album Emby
/// request fetched `Limit=5`, so both Services vote over the same first ≤5 rows.
pub const ARTIST_VOTE_SAMPLE: usize = 5;

/// The artist name that most of `names` agree on, sampled over the first
/// [`ARTIST_VOTE_SAMPLE`] names only.
///
/// One name is one track row's artist, so an empty name does not vote but still
/// takes a sample slot. The first-seen name wins a tie, because it belongs to
/// the earliest track of the sample. `None` when no sampled row names an
/// artist.
#[must_use]
pub fn majority_artist<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for name in names.into_iter().take(ARTIST_VOTE_SAMPLE) {
        if name.is_empty() {
            continue;
        }
        match counts.iter_mut().find(|(seen, _)| *seen == name) {
            Some(entry) => entry.1 += 1,
            None => counts.push((name, 1)),
        }
    }
    counts
        .into_iter()
        .enumerate()
        .max_by_key(|(index, (_, count))| (*count, std::cmp::Reverse(*index)))
        .map(|(_, (name, _))| name)
}
