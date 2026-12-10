//! Tests of the Music list's tree rows (change
//! `tree-accordion-library-roots` design D5, row 5.4): a destination whose
//! collections are its member libraries or its Music groups paints one
//! `Collection` row per collection over that collection's artist tree one depth
//! deeper, and a destination with no collections — the album-only shape — paints
//! its artist tree at the list's top level. The fixtures are plain projections,
//! so no Service, fetch, or `App` runs.

use super::tree::list_rows;
use crate::bridge::frame::list::{GuiListRowFrame, GuiRowKey, GuiRowRole};
use crate::gui_core::{
    GuiMusicAlbum, GuiMusicArtist, GuiMusicCollection, GuiMusicProjection, GuiMusicTrack,
    GuiRowArt, GuiRowMediaKind, MusicDestination,
};
use mbv_music_model::MusicAlbum;
use mbv_queue::ServiceKind;
use mbv_ui_model::music_grouping::ArtistKey;

/// One collection of the fixture: its key and display name over one artist's
/// one album with one track.
fn collection(
    key: &str,
    name: &str,
    artist: &str,
    album_id: &str,
    track_id: &str,
) -> GuiMusicCollection {
    GuiMusicCollection {
        key: key.to_owned(),
        name: name.to_owned(),
        artists: vec![GuiMusicArtist {
            artist_key: ArtistKey::Fallback(artist.to_owned()),
            name: artist.to_owned(),
            sort_letter: artist.chars().next().unwrap_or('#'),
            albums: vec![GuiMusicAlbum {
                album: MusicAlbum {
                    id: album_id.to_owned(),
                    name: album_id.to_owned(),
                    artist: artist.to_owned(),
                    artist_refs: Vec::new(),
                    year: 0,
                    child_count: None,
                    cover_id: None,
                },
                album_id: album_id.to_owned(),
                name: album_id.to_owned(),
                year: String::new(),
                tracks: Some(vec![GuiMusicTrack {
                    track_id: track_id.to_owned(),
                    name: track_id.to_owned(),
                    number: 1,
                    duration: String::new(),
                }]),
                tracks_landed: true,
                total: None,
                track_count: Some(1),
            }],
            art: GuiRowArt::NoSource,
            media: GuiRowMediaKind::Audio,
        }],
        loaded: true,
    }
}

/// Each row's role, paint key, and depth, in paint order.
fn row_shapes(rows: &[GuiListRowFrame]) -> Vec<(GuiRowRole, String, usize)> {
    rows.iter()
        .map(|row| (row.role, row.key.to_string(), row.depth))
        .collect()
}

/// The keys of the collection rows, in paint order.
fn collection_keys(rows: &[GuiListRowFrame]) -> Vec<String> {
    rows.iter()
        .filter(|row| row.role == GuiRowRole::Collection)
        .map(|row| row.key.to_string())
        .collect()
}

/// Contract (design D5, D6): an aggregate destination's collections are its
/// member libraries, so each member paints its own `Collection` row keyed by the
/// member's stable id, with its artist, album, and track rows one depth deeper
/// and keyed inside that collection. One artist the two members share paints a
/// row under each, each holding only its own member's album.
#[test]
fn an_aggregate_paints_one_collection_row_per_member_library() {
    let rows = list_rows(&[
        collection("lib-a", "Music A", "Beastie Boys", "alb-1", "trk-1"),
        collection("lib-b", "Music B", "Beastie Boys", "alb-2", "trk-2"),
    ]);

    assert_eq!(
        row_shapes(&rows),
        [
            (GuiRowRole::Collection, "collection:lib-a".to_owned(), 0),
            (
                GuiRowRole::Heading,
                "collection:lib-a/letter:B".to_owned(),
                1
            ),
            (
                GuiRowRole::Root,
                "collection:lib-a/artist:fallback:Beastie Boys".to_owned(),
                1
            ),
            (
                GuiRowRole::Branch,
                "collection:lib-a/album:alb-1".to_owned(),
                2
            ),
            (
                GuiRowRole::Leaf,
                "collection:lib-a/track:trk-1".to_owned(),
                3
            ),
            (GuiRowRole::Collection, "collection:lib-b".to_owned(), 0),
            (
                GuiRowRole::Heading,
                "collection:lib-b/letter:B".to_owned(),
                1
            ),
            (
                GuiRowRole::Root,
                "collection:lib-b/artist:fallback:Beastie Boys".to_owned(),
                1
            ),
            (
                GuiRowRole::Branch,
                "collection:lib-b/album:alb-2".to_owned(),
                2
            ),
            (
                GuiRowRole::Leaf,
                "collection:lib-b/track:trk-2".to_owned(),
                3
            ),
        ],
        "the shared artist paints one row per member, each with its own album"
    );
    let first = &rows[0];
    assert_eq!(first.cells.title, "Music A", "the row titles its library");
    assert!(first.expandable, "a collection row opens its own tree");
    assert!(first.art.is_none(), "a collection row carries no art");
    assert!(
        first.hover_actions.actions.is_empty() && first.hover_actions.toggle,
        "a collection row offers no control but its toggle"
    );
}

/// Contract (design D5, D6): a single library's collections are its Music
/// groups, so each group paints a `Collection` row titled by the group's name
/// and keyed by its group id.
#[test]
fn a_grouped_single_library_paints_one_collection_row_per_group() {
    let rows = list_rows(&[
        collection("grp-hiphop", "Hip-Hop", "Beastie Boys", "alb-ill", "trk-1"),
        collection("grp-soul", "Soul", "De La Soul", "alb-3ft", "trk-2"),
    ]);

    assert_eq!(
        collection_keys(&rows),
        ["collection:grp-hiphop", "collection:grp-soul"],
        "each group is one collection row, in catalog order"
    );
    let titles: Vec<&str> = rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Collection)
        .map(|row| row.cells.title.as_str())
        .collect();
    assert_eq!(titles, ["Hip-Hop", "Soul"], "each row titles its group");
}

/// Contract (design D5, spec "A collection row SHALL show the albums it holds
/// right aligned"): the collection row paints its album count in the row's
/// trailing cell — `1 album` in the singular, `0 albums` for a loaded collection
/// that holds none — and paints none while its albums have not landed, so a
/// collection still loading never reads as an empty one.
#[test]
fn a_collection_row_paints_the_albums_it_holds() {
    let one = collection("grp-soul", "Soul", "De La Soul", "alb-3ft", "trk-2");
    let empty = GuiMusicCollection {
        artists: Vec::new(),
        ..one.clone()
    };
    let loading = GuiMusicCollection {
        loaded: false,
        ..one.clone()
    };

    let counts: Vec<Option<String>> = list_rows(&[one, empty, loading])
        .iter()
        .filter(|row| row.role == GuiRowRole::Collection)
        .map(|row| row.cells.trailing.as_ref().map(|cell| cell.text.clone()))
        .collect();

    assert_eq!(
        counts,
        [
            Some("1 album".to_owned()),
            Some("0 albums".to_owned()),
            None
        ],
        "the collection rows showed the wrong album counts"
    );
}

/// Contract (design D5): a destination with no collections — the album-only
/// shape — paints no collection row, and its artist tree sits at the list's top
/// level with the plain row keys.
#[test]
fn an_album_only_library_paints_no_collection_row() {
    let rows = list_rows(&[collection("", "", "Beastie Boys", "alb-1", "trk-1")]);

    assert_eq!(
        row_shapes(&rows),
        [
            (GuiRowRole::Heading, "letter:B".to_owned(), 0),
            (
                GuiRowRole::Root,
                "artist:fallback:Beastie Boys".to_owned(),
                0
            ),
            (GuiRowRole::Branch, "album:alb-1".to_owned(), 1),
            (GuiRowRole::Leaf, "track:trk-1".to_owned(), 2),
        ],
        "the artist tree paints at the top level, with no collection row"
    );
}

/// Contract (change `tree-accordion-library-roots` design D10): the list frame
/// carries the collection the core keeps open as its open seed, keyed the way
/// the collection row is, so the window opens that exact row one time.
#[test]
fn the_frame_seeds_the_open_collection_row() {
    let projection = GuiMusicProjection {
        loading: false,
        failure: None,
        collection_artists: vec![collection(
            "grp-soul",
            "Soul",
            "De La Soul",
            "alb-3ft",
            "trk-2",
        )],
        hero: None,
        selected: None,
        track: None,
        open_collection: Some("grp-soul".to_owned()),
    };

    let frame = super::list_frame(MusicDestination::emby(0), &projection, None);

    assert_eq!(
        frame.open_seed,
        Some(GuiRowKey::new("collection:grp-soul")),
        "the frame seeds no collection row"
    );
}

/// Contract (change `tree-accordion-library-roots` design D8): the Music header
/// carries no collection choice, and its filter placeholder names the
/// destination in place of the checked collection names.
#[test]
fn the_header_carries_no_choice_and_names_the_destination() {
    let header = super::list_header(ServiceKind::Emby, Some("Jazz"));

    assert!(
        header.choices.is_empty(),
        "Music paints no collection dropdown"
    );
    assert_eq!(
        header
            .filter
            .as_ref()
            .map(|filter| filter.placeholder.as_str()),
        Some("Filter Jazz"),
        "the placeholder names the destination the filter narrows"
    );
}
