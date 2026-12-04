//! Maps `EmbyItem`s to the Service-neutral Music rows of `mbv-music-model`
//! (add-subsonic-service D1): each provider maps at its own edge, so a Subsonic
//! item is never an `EmbyItem`.

use mbv_emby_model::{EmbyItem, TICKS_PER_SECOND};
use mbv_music_model::{MusicAlbum, MusicArtistRef, MusicGroup, MusicTrack};

/// The neutral group row of one Emby folder level item.
#[must_use]
pub fn music_group(item: &EmbyItem) -> MusicGroup {
    MusicGroup {
        id: item.id.clone(),
        name: item.name.clone(),
        child_count: item.child_count,
    }
}

/// The neutral album row of one Emby album item: `ArtistItems` pairs become
/// `MusicArtistRef`s, `name` stays the raw display name so the folder-name
/// parse still runs, and the cover id is the item id when a Primary image tag
/// is declared.
#[must_use]
pub fn music_album(item: &EmbyItem) -> MusicAlbum {
    MusicAlbum {
        id: item.id.clone(),
        name: item.name.clone(),
        artist: item.artist.clone(),
        artist_refs: item
            .artist_items
            .iter()
            .map(|pair| MusicArtistRef {
                id: pair.id.clone(),
                name: pair.name.clone(),
            })
            .collect(),
        year: item.production_year,
        child_count: item.child_count,
        cover_id: (!item.image_tags.primary.is_empty()).then(|| item.id.clone()),
    }
}

/// The neutral track row of one Emby audio item: disc from
/// `parent_index_number`, number from `index_number`, seconds from
/// `runtime_ticks`. The track-level artist wins over the album artist when
/// the payload declares one.
#[must_use]
pub fn music_track(item: &EmbyItem) -> MusicTrack {
    MusicTrack {
        id: item.id.clone(),
        title: item.name.clone(),
        album_id: item.album_id.clone(),
        disc: u32::try_from(item.parent_index_number.max(0)).unwrap_or(u32::MAX),
        number: u32::try_from(item.index_number.max(0)).unwrap_or(u32::MAX),
        duration_secs: u64::try_from((item.runtime_ticks / TICKS_PER_SECOND).max(0))
            .unwrap_or(u64::MAX),
        artist: if item.track_artist.is_empty() {
            item.artist.clone()
        } else {
            item.track_artist.clone()
        },
    }
}
