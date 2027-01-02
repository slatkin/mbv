//! The Music destination's core-side window vocabulary (design D6 and D7 of
//! `gui-component-architecture`): the row-key encodings the artist tree's
//! frames and acts share, the target a Music command names, and the modules
//! that mint the neutral frames from the projection and resolve its acts. The
//! projection itself is [`super::projection`].

use mbv_ui_model::music_grouping::ArtistKey;

pub(super) mod neutral;
pub(super) mod resolve;

/// What a Music row's play, enqueue, or menu addresses inside its library
/// (add-subsonic-service design D3, D12): one album, one track of one album, or
/// the albums an artist row groups, each by its own Service id. A Music row is a
/// neutral row, so the target holds no `EmbyItem` and names no Service by
/// itself: the command carries the `MusicDestination` the row belongs to
/// beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MusicRowTarget {
    /// The album a Music album row names, by its bare Service id.
    Album(String),
    /// One track of an album, by the album's and the track's bare Service
    /// ids. A play starts at the track, and an enqueue appends it.
    Track { album_id: String, track_id: String },
    /// The albums an artist row groups, in the row's order: the row is a
    /// grouping over albums and no Service item, so Play, Shuffle, and Enqueue
    /// fan out over the whole list exactly as the artist page's own controls
    /// do (gui-music-artist-page design D2).
    Artist(Vec<String>),
}

impl MusicRowTarget {
    /// The album ids the target plays, appends, or shuffles: the album itself,
    /// the track's album, or every album of the artist row.
    #[must_use]
    pub fn album_ids(&self) -> Vec<&str> {
        match self {
            Self::Album(album_id) | Self::Track { album_id, .. } => vec![album_id.as_str()],
            Self::Artist(album_ids) => album_ids.iter().map(String::as_str).collect(),
        }
    }

    /// The first album id the target names, which is the row's own id for an
    /// album or a track, and the artist row's first album. The target always
    /// names one album, because an artist row with no album names no target.
    #[must_use]
    pub fn album_id(&self) -> &str {
        match self {
            Self::Album(album_id) | Self::Track { album_id, .. } => album_id,
            Self::Artist(album_ids) => album_ids.first().map_or("", String::as_str),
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

/// Parse an artist row id produced by [`artist_row_id`] back into its
/// [`ArtistKey`].
#[must_use]
pub(crate) fn parse_artist_row_id(row_id: &str) -> Option<ArtistKey> {
    let rest = row_id.strip_prefix("artist:")?;
    if let Some(id) = rest.strip_prefix("service:") {
        Some(ArtistKey::Service(id.to_owned()))
    } else {
        rest.strip_prefix("fallback:")
            .map(|id| ArtistKey::Fallback(id.to_owned()))
    }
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

/// The prefix that makes a collection's row keys.
const COLLECTION_PREFIX: &str = "collection:";

/// One collection row's id (change `tree-accordion-library-roots` design D5):
/// the collection's stable Service id, prefixed so a collection row and an
/// artist or album of the same id cannot collide.
#[must_use]
pub(crate) fn collection_row_id(collection_key: &str) -> String {
    format!("{COLLECTION_PREFIX}{collection_key}")
}

/// The collection a collection row's key names (change
/// `tree-accordion-library-roots` design D10): the collection's stable Service
/// id, which is what the open-collection report keeps and the launch entry
/// saves. `None` for a key that names no collection row.
#[must_use]
pub(crate) fn collection_of_row_key(row_key: &str) -> Option<&str> {
    row_key.strip_prefix(COLLECTION_PREFIX)
}

/// The row id `id` takes inside the collection `collection_key` (design D5):
/// the collection's own key, then the row's encoding, so one artist that shows
/// under two collections mints two distinct artist rows. A destination with no
/// collection rows carries an empty key, and its rows keep the plain encoding.
#[must_use]
pub(crate) fn in_collection(collection_key: &str, id: &str) -> String {
    if collection_key.is_empty() {
        id.to_owned()
    } else {
        format!("{}/{id}", collection_row_id(collection_key))
    }
}

/// The row id prefixes minted inside a collection (design D5): the encodings
/// [`artist_row_id`], [`album_row_id`], and [`track_row_id`] mint, and the
/// letter heading's `letter:` row. A collection key can itself hold `/` — the
/// Filesystem service's keys are absolute paths — so [`row_in_collection`]
/// splits at the earliest `/` one of these directly follows, never at the
/// first `/`.
const ROW_ID_PREFIXES: [&str; 4] = ["artist:", "album:", "track:", "letter:"];

/// A list key split into the collection that holds its row and the row's own
/// id (design D5): `collection:{key}/artist:…` reads as `({key}, "artist:…")`.
/// The split is the earliest `/` directly followed by one of the row id
/// prefixes minted inside a collection, so a collection key and a row id that
/// are absolute paths read back whole. A key with no collection prefix — every
/// row of a destination with no collections — and a collection row's own key
/// are their own row id in the empty collection, which the album-only shape's
/// one list is keyed by.
#[must_use]
pub(crate) fn row_in_collection(row_key: &str) -> (&str, &str) {
    let Some(rest) = row_key.strip_prefix(COLLECTION_PREFIX) else {
        return ("", row_key);
    };
    let Some(split) = rest.match_indices('/').find_map(|(index, _)| {
        ROW_ID_PREFIXES
            .iter()
            .any(|prefix| rest[index + 1..].starts_with(prefix))
            .then_some(index)
    }) else {
        return ("", row_key);
    };
    (&rest[..split], &rest[split + 1..])
}

/// The artist page a Music destination shows (design D5): the collection whose
/// artist list holds the page, and the artist's stable identity. One artist can
/// show under two collections, so the collection is part of the pick: the page,
/// its album loads, and its picked row key all read that collection alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicArtistPagePick {
    /// The collection row key's own id, or empty for a destination with no
    /// collections.
    pub collection: String,
    /// The artist row's stable identity inside that collection.
    pub artist_key: ArtistKey,
}
