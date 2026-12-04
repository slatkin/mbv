//! The Service-neutral Music rows that the shared Music flow reads
//! (add-subsonic-service D1). Each provider crate maps its own items to these
//! rows at its own edge; a Subsonic item is never an `EmbyItem`. This crate
//! has no provider dependency — it depends on `mbv-queue` for `ServiceKind`
//! only, so `mbv-emby` and `mbv-subsonic` can both map without a cycle.

/// The identity of any group, album, or track: its id qualified by the
/// Service that owns it, so ids of two Services never collide.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct MusicKey {
    pub service: mbv_queue::ServiceKind,
    pub id: String,
}

/// The identity of a Music library: the Service plus that Service's library
/// id (an Emby library id, a Subsonic music folder id).
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct MusicLibraryRef {
    pub service: mbv_queue::ServiceKind,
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
