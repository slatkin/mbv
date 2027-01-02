//! Tests of the Music row-key read-back (change `tree-accordion-library-roots`
//! design D5): a key minted by `in_collection` or `collection_row_id` reads
//! back to the same collection and row id, also when the collection key and
//! the row id are absolute paths — the Filesystem service's folder and album
//! ids. Regression: splitting at the first `/` read a Filesystem key as an
//! empty collection holding no row, so every row of a Filesystem collection
//! resolved to nothing in the Grouped Music view.

use super::super::{
    album_row_id, artist_row_id, collection_row_id, in_collection, row_in_collection,
};
use super::collection_row_of;
use mbv_ui_model::music_grouping::ArtistKey;
use rstest::rstest;

/// Contract (design D5): a key minted by `in_collection` reads back to the
/// collection and row id it was minted from, and a collection row's own key
/// minted by `collection_row_id` reads back to its collection — when the
/// collection key and the row id are absolute paths, and when they carry no
/// `/`. A collection row reads back as its own row id in the empty collection
/// and names its collection; a row inside a collection names no collection
/// row.
#[rstest]
#[case::album_row(
    in_collection("/music/rock", &album_row_id("/music/rock/AlbumA")),
    ("/music/rock", "album:/music/rock/AlbumA"),
    None
)]
#[case::artist_row(
    in_collection(
        "/music/rock",
        &artist_row_id(&ArtistKey::Fallback("/music/rock/ArtistA".to_owned())),
    ),
    ("/music/rock", "artist:fallback:/music/rock/ArtistA"),
    None
)]
#[case::collection_row(
    collection_row_id("/music/rock"),
    ("", "collection:/music/rock"),
    Some("/music/rock")
)]
#[case::emby_album_row(
    in_collection("grp-hiphop", &album_row_id("alb-ill")),
    ("grp-hiphop", "album:alb-ill"),
    None
)]
fn a_minted_row_key_reads_back_to_its_collection_and_row(
    #[case] key: String,
    #[case] row: (&str, &str),
    #[case] collection_row: Option<&str>,
) {
    assert_eq!(
        row_in_collection(&key),
        row,
        "the key read back to the wrong collection and row id"
    );
    assert_eq!(
        collection_row_of(&key),
        collection_row,
        "the key named the wrong collection row"
    );
}
