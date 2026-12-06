//! The Music destination's core-side window vocabulary (design D6 and D7 of
//! `gui-component-architecture`): the row-key encodings the artist tree's
//! frames and acts share, the target a Music command names, and the modules
//! that mint the neutral frames from the projection and resolve its acts. The
//! projection itself is [`super::projection`].

use mbv_ui_model::music_grouping::ArtistKey;

pub(super) mod neutral;
pub(super) mod resolve;

/// What a Music row's play, enqueue, or menu addresses inside its library
/// (add-subsonic-service design D3, D12): one album, or one track of one
/// album, each by its own Service id. A Music row is a neutral row, so the
/// target holds no `EmbyItem` and names no Service by itself: the command
/// carries the `MusicDestination` the row belongs to beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MusicRowTarget {
    /// The album a Music album row names, by its bare Service id.
    Album(String),
    /// One track of an album, by the album's and the track's bare Service
    /// ids. A play starts at the track, and an enqueue appends it.
    Track { album_id: String, track_id: String },
}

impl MusicRowTarget {
    /// The album id the target names, which is the row's own id for an album
    /// and the track's album for a track.
    #[must_use]
    pub fn album_id(&self) -> &str {
        match self {
            Self::Album(album_id) | Self::Track { album_id, .. } => album_id,
        }
    }
}

/// An artist row's id (gui-music-artist-page design D6): the artist's stable
/// identity, prefixed so an artist and an album of the same Service id cannot
/// collide. The list's rows and the Hero's picked row share this one encoding,
/// so a pick always names the row the list paints.
#[must_use]
pub(crate) fn artist_row_id(artist_key: &ArtistKey) -> String {
    let (kind, id) = match artist_key {
        ArtistKey::Service(id) => ("service", id),
        ArtistKey::Fallback(id) => ("fallback", id),
    };
    format!("artist:{kind}:{id}")
}

/// An album row's id in the list's encoding.
#[must_use]
pub(crate) fn album_row_id(album_id: &str) -> String {
    format!("album:{album_id}")
}

/// A track row's id inside the artist tree: prefixed so a track and an album
/// of the same Service id cannot collide.
#[must_use]
pub(crate) fn track_row_id(track_id: &str) -> String {
    format!("track:{track_id}")
}
