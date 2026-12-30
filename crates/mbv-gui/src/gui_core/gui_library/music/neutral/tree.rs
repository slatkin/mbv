//! The Music list's tree rows (design D5, D6, D7 of `gui-component-architecture`;
//! change `tree-accordion-library-roots` design D5): one `Collection` row per
//! collection over that collection's own artist tree one depth deeper, and the
//! plain artist tree at the list's top level for a destination with no
//! collections. Every inner row key carries its collection's prefix, because one
//! artist can show under two collections.

use super::super::{album_row_id, artist_row_id, collection_row_id, in_collection, track_row_id};
use super::{
    GuiMusicAlbum, GuiMusicArtist, GuiMusicCollection, GuiMusicTrack, plays, track_count_segments,
    track_row, track_total_parts,
};
use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiLetterFrame, GuiLettersFrame, GuiListRowFrame, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::gui_core::gui_library::neutral_common::{child_count_segment, letter_heading};
use mbv_ui_model::music_grouping::ArtistKey;

/// The artist tree's rows in paint order (design D5, D6): one `Collection` row
/// per collection, then that collection's artists one depth deeper — the letter
/// heading above the first artist of each letter, the artist, its albums, and
/// each open album's tracks — or, for a destination with no collections, the
/// one artist tree at the list's top level. The window's open nodes pick the
/// rows it paints.
pub(super) fn list_rows(
    collections: &[GuiMusicCollection],
    playing: Option<&str>,
) -> Vec<GuiListRowFrame> {
    let mut rows = Vec::new();
    for collection in collections {
        let depth = if collection.key.is_empty() {
            // A destination with no collections — the album-only shape — paints
            // its artist tree at the top level (design D5).
            0
        } else {
            rows.push(collection_row(collection));
            1
        };
        artist_tree_rows(
            &mut rows,
            &collection.key,
            depth,
            &collection.artists,
            playing,
        );
    }
    rows
}

/// One collection row (design D5): the list's `Collection` row, which opens its
/// own artist tree. It titles the collection, carries no art, offers the group's
/// play, enqueue, and shuffle beside its toggle, and shows the albums it holds in the row's trailing cell,
/// which the painter paints directly after the title rather than at the row's
/// right end (change `tree-list-visual-hierarchy` design D4). A collection
/// still loading, or one that failed, paints no count: it carries no artist
/// either, so the cell is what tells it from a loaded collection that holds no
/// album.
fn collection_row(collection: &GuiMusicCollection) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(collection_row_id(&collection.key)),
        role: GuiRowRole::Collection,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: collection.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: collection
                .loaded
                .then(|| child_count_segment(album_count(collection), "album")),
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: true,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: crate::gui_core::gui_library::command::group_actions(),
            toggle: true,
        },
    }
}

/// The albums a collection holds. Every album of the collection lands under one
/// of its artist rows, so the count is the artists' albums.
fn album_count(collection: &GuiMusicCollection) -> usize {
    collection
        .artists
        .iter()
        .map(|artist| artist.albums.len())
        .sum()
}

/// One collection's artist tree at `depth` (design D5, D6): the letter heading
/// above the first artist of each letter, then the artist, then its albums, then
/// each open album's tracks. An artist whose collection lists exactly one album
/// is flattened (design D9): its row stands for that album, and the album's
/// tracks hang one depth under the artist with no album row between them. Every
/// key carries the collection's prefix, so an artist that shows under two
/// collections paints two distinct rows.
fn artist_tree_rows(
    rows: &mut Vec<GuiListRowFrame>,
    collection_key: &str,
    depth: usize,
    artists: &[GuiMusicArtist],
    playing: Option<&str>,
) {
    let mut heading: Option<char> = None;
    for artist in artists {
        if heading != Some(artist.sort_letter) {
            heading = Some(artist.sort_letter);
            rows.push(heading_row(collection_key, depth, artist.sort_letter));
        }
        if let [album] = artist.albums.as_slice() {
            rows.push(artist_row(
                collection_key,
                depth,
                artist,
                Some(album.name.clone()),
                flattened_trailing(album),
            ));
            rows.extend(
                album
                    .tracks
                    .iter()
                    .flatten()
                    .map(|track| tree_track_row(collection_key, depth + 1, track, playing)),
            );
            continue;
        }
        rows.push(artist_row(
            collection_key,
            depth,
            artist,
            None,
            child_count_segment(artist.albums.len(), "album"),
        ));
        for album in &artist.albums {
            rows.push(album_row(collection_key, depth, album));
            rows.extend(
                album
                    .tracks
                    .iter()
                    .flatten()
                    .map(|track| tree_track_row(collection_key, depth + 2, track, playing)),
            );
        }
    }
}

/// A flattened artist row's trailing cell (design D9): the one album's track
/// count when it is known, else that album's count.
fn flattened_trailing(album: &GuiMusicAlbum) -> GuiMetaSegmentFrame {
    album.track_count.map_or_else(
        || child_count_segment(1, "album"),
        |count| child_count_segment(count, "track"),
    )
}

/// One letter heading of the tree: a `Heading` row that paints no press.
fn heading_row(collection_key: &str, depth: usize, letter: char) -> GuiListRowFrame {
    let mut row = letter_heading(
        in_collection(collection_key, &format!("letter:{letter}")),
        letter.to_string(),
    );
    row.depth = depth;
    row
}

/// One artist row: the tree's artist row of `depth`, which opens to show its
/// albums, carries its art thumb, and paints its album count. A one-album
/// artist's row stands for that album (design D9): `subtitle` names the album,
/// and `trailing` counts its tracks.
fn artist_row(
    collection_key: &str,
    depth: usize,
    artist: &GuiMusicArtist,
    subtitle: Option<String>,
    trailing: GuiMetaSegmentFrame,
) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(in_collection(
            collection_key,
            &artist_row_id(&artist.artist_key),
        )),
        role: GuiRowRole::Root,
        depth,
        cells: GuiRowCellsFrame {
            number: None,
            title: artist.name.clone(),
            subtitle,
            facts: Vec::new(),
            trailing: Some(trailing),
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&artist.art),
            GuiRowMediaKindFrame::from(artist.media),
        )),
        expandable: true,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: artist_hover_actions(&artist.artist_key),
            toggle: true,
        },
    }
}

/// The hover controls an artist row offers (design D3, D7): the row's own
/// Service item's play, enqueue, and shuffle, plus its open control. An artist
/// the Service does not resolve names no item, so it offers the open control
/// alone.
fn artist_hover_actions(key: &ArtistKey) -> Vec<GuiRowActionId> {
    match key {
        ArtistKey::Service(_) => crate::gui_core::gui_library::command::group_actions(),
        ArtistKey::Fallback(_) => Vec::new(),
    }
}

/// One album row: a tree parent one depth under its artist, whose year paints
/// the subtitle cell and whose press picks the album. Its facts carry the track
/// count while one is known, and the total time once the album's tracklist
/// lands. Its thumb is the cover its Service resolves — the Filesystem album's
/// own, and none for a Service whose album rows carry no art.
fn album_row(collection_key: &str, depth: usize, album: &GuiMusicAlbum) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(in_collection(
            collection_key,
            &album_row_id(&album.album_id),
        )),
        role: GuiRowRole::Branch,
        depth: depth + 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: album.name.clone(),
            subtitle: (!album.year.is_empty()).then(|| album.year.clone()),
            facts: album_facts(album),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: album
            .art
            .as_ref()
            .map(|art| row_thumb_frame(&GuiRowArtFrame::from(art), GuiRowMediaKindFrame::Audio)),
        expandable: true,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: crate::gui_core::gui_library::command::group_actions(),
            toggle: true,
        },
    }
}

/// The album row's facts: the track count, then the total time.
fn album_facts(album: &GuiMusicAlbum) -> Vec<GuiMetaSegmentFrame> {
    let mut facts = album
        .track_count
        .map_or_else(Vec::new, track_count_segments);
    facts.extend(album.total.as_ref().map(|total| track_total_parts(total).1));
    facts
}

/// One track row of the tree: a leaf one depth under the row that stands for
/// its album — the album row, or the artist row a one-album artist is flattened
/// into (design D9) — whose key is the track row's own `track:{track_id}`
/// encoding inside its collection.
fn tree_track_row(
    collection_key: &str,
    leaf_depth: usize,
    track: &GuiMusicTrack,
    playing: Option<&str>,
) -> GuiListRowFrame {
    track_row(
        GuiRowKey::new(in_collection(
            collection_key,
            &track_row_id(&track.track_id),
        )),
        leaf_depth,
        track,
        plays(track, playing),
    )
}

/// The rail over every collection (design D5, D6): A to Z, each letter anchored
/// on the first artist row under it, across the collections in catalog order. A
/// letter no artist carries paints disabled.
pub(super) fn list_letters(collections: &[GuiMusicCollection]) -> GuiLettersFrame {
    GuiLettersFrame {
        letters: GUI_RAIL_LETTERS
            .iter()
            .map(|letter| GuiLetterFrame {
                letter: *letter,
                first: first_artist_row(collections, *letter),
            })
            .collect(),
    }
}

/// The key of the first artist row of `letter`, across the collections in
/// catalog order. `None` while no collection lists such an artist.
fn first_artist_row(collections: &[GuiMusicCollection], letter: char) -> Option<GuiRowKey> {
    collections.iter().find_map(|collection| {
        collection
            .artists
            .iter()
            .find(|artist| artist.sort_letter == letter)
            .map(|artist| {
                GuiRowKey::new(in_collection(
                    &collection.key,
                    &artist_row_id(&artist.artist_key),
                ))
            })
    })
}
