//! The Music destination's neutral list frame (design D6 of
//! `gui-component-architecture`): the artist tree as one [`GuiListFrame`]. The
//! window paints the frame and sends a `GuiListAct` back (design D7); the core
//! resolves each act to the command the destination runs today.
//!
//! The tree frame holds every row the union carries. The window's open nodes
//! and its filter text pick the rows it paints (design D11), so the frame
//! carries no open state and no filtered subset.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiMusicList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `music:{lib_idx}`; the index itself is the core's |
//! | `collections` | the header's one `GuiChoiceFrame` (id `collections`, the selector's trigger label, the All row and every collection with its checked flag) |
//! | `loading` | the list's one notice, `Loading`, while no failure line outranks it |
//! | `failure` | the notice, `Failed`, with the line's own text: the highest priority |
//! | an empty `artists` | the notice, `Empty`, with `No artists` |
//! | each artist's `sort_letter` | a `Heading` row above the first artist of the letter (key `letter:{letter}`), and the rail's entry |
//! | each artist's `artist_key` | the row's key, in the shared `gui_artist_row_id` encoding |
//! | each artist's `name` | the row's title cell |
//! | each artist's `albums` | `Branch` rows at depth one |
//! | each artist's `art` | the row's `art`, the image or its loading state |
//! | each artist's `media` | no neutral field: the thumb's icon for a row with no image is an open question |
//! | each album's `album_id` | the row's key, in the shared `gui_album_row_id` encoding |
//! | each album's `name` | the row's title cell |
//! | each album's `year` | the row's trailing text (its date type is an open question) |
//! | each album's `tracks` | `Leaf` rows at depth two |
//! | each album's `total` | no neutral field: the Hero's pills carry it |
//! | each track's `track_id` | the row's key, `track:{track_id}` |
//! | each track's `name` | the row's title cell |
//! | each track's `number` | the row's number cell |
//! | each track's `duration` | the row's trailing text |
//! | the tree itself | `shape: Tree`, and `expandable` on the artist and album rows |
//! | the hover controls | `Play`, `Enqueue`, and `Shuffle` with a toggle on an artist and an album, and `Play` and `Enqueue` on a track; an artist the Service does not resolve offers the toggle alone |
//!
use std::sync::Arc;

use crate::art::GuiArtRef;
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiChoiceEntryFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey,
    GuiLetterFrame, GuiLettersFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame,
    GuiListId, GuiListNoticeFrame, GuiListNoticeKind, GuiListRowFrame, GuiListShape,
    GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
    GuiServiceMarkFrame,
};
use crate::gui_core::GuiCollections;

use super::super::collections::{ALL_KEY, GuiCollectionsFrame as _};
use super::{
    GuiArtistKey, GuiMusicAlbumFrame, GuiMusicArtistFrame, GuiMusicList, GuiMusicTrackFrame,
    GuiRowArtFrame, gui_album_row_id, gui_artist_row_id,
};

/// The choice id the Music header's collection dropdown carries (design D7):
/// the `Choose` act names it, and the core resolves it to the Music library's
/// own selector.
const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The word the empty Music list paints: the union's groups landed holding no
/// artist.
const EMPTY_LIST_TEXT: &str = "No artists";

impl GuiMusicList {
    /// The Music list's neutral frame (design D6): the union's artist tree with
    /// its letter headings and rail, the header facts, and the one notice.
    #[must_use]
    pub fn list_frame(&self) -> GuiListFrame {
        GuiListFrame {
            id: GuiListId::new(format!("music:{}", self.lib_idx)),
            shape: GuiListShape::Tree,
            header: Box::new(list_header(&self.collections)),
            rows: Arc::from(list_rows(&self.artists)),
            letters: Some(list_letters(&self.artists)),
            notice: list_notice(self),
        }
    }
}

/// The list header's facts (design D6): the Emby mark, the collection
/// dropdown, the refresh control, and a tree list's Expand all and Collapse
/// all controls. Music sorts by name, so it carries no sort control.
fn list_header(collections: &GuiCollections) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark(GuiServiceMarkFrame::Emby),
        sort: None,
        choices: vec![collections_choice(collections)],
        refresh: true,
        expand_all: true,
        collapse_all: true,
    }
}

/// The collection dropdown's data (design D6, D7): the All row, then every
/// collection in catalog order with its checked flag.
fn collections_choice(collections: &GuiCollections) -> GuiChoiceFrame {
    let mut entries = vec![GuiChoiceEntryFrame {
        key: GuiChoiceKey::new(ALL_KEY),
        label: "All".to_owned(),
        checked: collections.all,
    }];
    entries.extend(collections.entries.iter().map(|entry| GuiChoiceEntryFrame {
        key: GuiChoiceKey::new(entry.key.clone()),
        label: entry.name.clone(),
        checked: entry.checked,
    }));
    GuiChoiceFrame {
        id: GuiChoiceId::new(COLLECTIONS_CHOICE_ID),
        label: collections.label(),
        entries,
    }
}

/// The one notice the list paints (design D6): the failure line while one
/// holds, else the load line, else the empty line while the union holds no
/// artist.
fn list_notice(list: &GuiMusicList) -> Option<GuiListNoticeFrame> {
    if let Some(failure) = &list.failure {
        return Some(GuiListNoticeFrame {
            kind: GuiListNoticeKind::Failed,
            text: failure.clone(),
        });
    }
    if list.loading {
        return Some(GuiListNoticeFrame {
            kind: GuiListNoticeKind::Loading,
            text: "Loading…".to_owned(),
        });
    }
    list.artists.is_empty().then(|| GuiListNoticeFrame {
        kind: GuiListNoticeKind::Empty,
        text: EMPTY_LIST_TEXT.to_owned(),
    })
}

/// The artist tree's rows in paint order (design D6): the letter heading above
/// the first artist of each letter, then the artist, then its albums, then
/// each open album's tracks. The window's open nodes pick the rows it paints.
fn list_rows(artists: &[GuiMusicArtistFrame]) -> Vec<GuiListRowFrame> {
    let mut rows = Vec::new();
    let mut heading: Option<char> = None;
    for artist in artists {
        if heading != Some(artist.sort_letter) {
            heading = Some(artist.sort_letter);
            rows.push(heading_row(artist.sort_letter));
        }
        rows.push(artist_row(artist));
        for album in &artist.albums {
            rows.push(album_row(album));
            rows.extend(album.tracks.iter().flatten().map(tree_track_row));
        }
    }
    rows
}

/// One letter heading of the tree: a `Heading` row that paints no press.
fn heading_row(letter: char) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(format!("letter:{letter}")),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: letter.to_string(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// One artist row: the tree's top-level row, which opens to show its albums
/// and carries its art thumb.
fn artist_row(artist: &GuiMusicArtistFrame) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(gui_artist_row_id(&artist.artist_key)),
        role: GuiRowRole::Root,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: artist.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        art: row_art(&artist.art),
        expandable: true,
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
fn artist_hover_actions(key: &GuiArtistKey) -> Vec<GuiRowActionId> {
    match key {
        GuiArtistKey::Service(_) => vec![
            GuiRowActionId::Play,
            GuiRowActionId::Enqueue,
            GuiRowActionId::Shuffle,
        ],
        GuiArtistKey::Fallback(_) => Vec::new(),
    }
}

/// One album row: a tree parent at depth one, whose year paints the trailing
/// cell and whose press picks the album.
fn album_row(album: &GuiMusicAlbumFrame) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(gui_album_row_id(&album.album_id)),
        role: GuiRowRole::Branch,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: album.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: Some(album.year.clone()),
        },
        play: None,
        art: None,
        expandable: true,
        hover_actions: GuiRowActionsFrame {
            actions: vec![
                GuiRowActionId::Play,
                GuiRowActionId::Enqueue,
                GuiRowActionId::Shuffle,
            ],
            toggle: true,
        },
    }
}

/// One track row of the tree: a leaf at depth two, whose key is the track
/// row's own `track:{track_id}` encoding.
fn tree_track_row(track: &GuiMusicTrackFrame) -> GuiListRowFrame {
    track_row(
        GuiRowKey::new(format!("track:{}", track.track_id)),
        2,
        track,
    )
}

/// The cells a track row carries, on a list or in a Workspace body: the
/// number and the duration in the number and trailing cells. A track is no
/// collection, so it offers no shuffle.
fn track_row(key: GuiRowKey, depth: usize, track: &GuiMusicTrackFrame) -> GuiListRowFrame {
    GuiListRowFrame {
        key,
        role: GuiRowRole::Leaf,
        depth,
        cells: GuiRowCellsFrame {
            number: Some(track.number.to_string()),
            title: track.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: Some(track.duration.clone()),
        },
        play: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
    }
}

/// The rail over the union (design D6): A to Z, each letter anchored on the
/// first artist row under it. A letter no artist carries paints disabled.
fn list_letters(artists: &[GuiMusicArtistFrame]) -> GuiLettersFrame {
    GuiLettersFrame {
        letters: GUI_RAIL_LETTERS
            .iter()
            .map(|letter| GuiLetterFrame {
                letter: *letter,
                first: artists
                    .iter()
                    .find(|artist| artist.sort_letter == *letter)
                    .map(|artist| GuiRowKey::new(gui_artist_row_id(&artist.artist_key))),
            })
            .collect(),
    }
}

/// The row's art reference (design D6): the cached image, or its loading
/// state. A row whose source gave no image and a row kind with no source hold
/// no reference.
fn row_art(art: &GuiRowArtFrame) -> Option<GuiArtRef> {
    match art {
        GuiRowArtFrame::Image { art, .. } => Some(art.clone()),
        GuiRowArtFrame::Loading => Some(GuiArtRef::Loading),
        GuiRowArtFrame::Missing | GuiRowArtFrame::NoSource => None,
    }
}
