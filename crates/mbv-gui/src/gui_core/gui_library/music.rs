//! The Music destination's core-side window vocabulary (design D6 and D7 of
//! `gui-component-architecture`): the row-key encodings the artist tree's
//! frames and acts share, and the modules that mint the neutral frames from the
//! projection and resolve its acts. The projection itself is
//! [`super::projection`].

use mbv_ui_model::music_grouping::ArtistKey;

pub(super) mod neutral;
pub(super) mod resolve;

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
