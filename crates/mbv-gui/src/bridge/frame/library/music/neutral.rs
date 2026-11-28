//! The Music destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the artist tree as one [`GuiListFrame`] and
//! the picked subject's Hero as one [`GuiHeroFrame`]. The window paints these
//! frames and sends a `GuiListAct` or a `GuiHeroAct` back (design D7); the
//! core resolves each act to the command the destination runs today.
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
//! | `collections` | the header's one `GuiChoiceFrame` (id `collections`, the selector's trigger label, the checkbox its entries paint, the filter row that narrows them, the All row, and every collection with its checked flag) |
//! | `loading` | the list's one notice, `Loading`, while no failure line outranks it |
//! | `failure` | the notice, `Failed`, with the line's own text: the highest priority |
//! | an empty `artists` | the notice, `Empty`, with `No artists` |
//! | each artist's `sort_letter` | a `Heading` row above the first artist of the letter (key `letter:{letter}`), and the rail's entry |
//! | each artist's `artist_key` | the row's key, in the shared `gui_artist_row_id` encoding |
//! | each artist's `name` | the row's title cell |
//! | each artist's `albums` | `Branch` rows at depth one |
//! | each artist's `art` | the row's `art` thumb, with the image's fit and, while the row holds no image, its loading state |
//! | each artist's `media` | the thumb frame's media kind, which the thumb paints in place of a missing image |
//! | each album's `album_id` | the row's key, in the shared `gui_album_row_id` encoding |
//! | each album's `name` | the row's title cell |
//! | each album's `year` | the row's trailing segment, typed as a date |
//! | each album's `tracks` | `Leaf` rows at depth two |
//! | each album's `total` | no neutral field: the Hero's pills carry it |
//! | each track's `track_id` | the row's key, `track:{track_id}` |
//! | each track's `name` | the row's title cell |
//! | each track's `number` | the row's number cell |
//! | each track's `duration` | the row's trailing segment, typed as a time |
//! | the tree itself | `shape: Tree`, and `expandable` on the artist and album rows |
//! | the hover controls | `Play`, `Enqueue`, and `Shuffle` with a toggle on an artist and an album, and `Play` and `Enqueue` on a track; an artist the Service does not resolve offers the toggle alone |
//!
//! [`GuiMusicDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `hero` (`None`) | no Hero frame |
//! | `hero.artist` | the header's title, and the artist page's detail label |
//! | `hero.subject`, album | the detail's label and name (the album's name), its eyebrow (the year as a date segment), and its pills (the album's track count and total time) |
//! | `hero.subject`, artist page | the header's pills (the selected collections, the album count, the year span, and the artist's track count and total time), and the detail's label (the artist's name) |
//! | the subject's albums and tracks | the body's `Workspace` list: the album's tracklist for an album subject, and one `Heading` row per album over its `Leaf` rows for an artist page |
//! | `art` | the Hero's `art`, in the square shape |
//! | `playing_track_id` | `playing` on the body row whose track id it names: the playing Workspace row keeps its own mark |
//! | the picked item's menu entries | the Hero's `menu`: the More-actions entries the action buttons do not already offer, which the control paints and a press sends as `MenuEntry` |
//! | the action row | `Play`, `Shuffle`, and `Enqueue`, as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast, the overview, and the favourite heart | none on Music: empty, `None`, and `None` |

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame, GuiHeroDetailFrame, GuiHeroFrame,
    GuiHeroHeaderFrame, GuiHeroMenuEntryFrame, GuiHeroPillFrame,
};
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiLetterFrame, GuiLettersFrame, GuiListFilterFrame, GuiListFrame,
    GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListNoticeFrame, GuiListNoticeKind,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
    GuiServiceMarkFrame,
};
use crate::gui_core::GuiCollections;

use super::super::GuiArtShapeFrame;
use super::super::row_thumb_frame;
use super::super::{GuiMusicMenuEntryFrame, collections::collections_choice};
use super::{
    GuiArtistKey, GuiMusicAlbumFrame, GuiMusicArtistFrame, GuiMusicArtistPageFrame, GuiMusicDetail,
    GuiMusicHeroFrame, GuiMusicHeroSubjectFrame, GuiMusicList, GuiMusicTrackFrame,
    GuiMusicTrackTotalFrame, gui_album_row_id, gui_artist_row_id,
};

/// The choice id the Music header's collection dropdown carries (design D7):
/// the `Choose` act names it, and the core resolves it to the Music library's
/// own selector.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The word the empty Music list paints: the union's groups landed holding no
/// artist.
const EMPTY_LIST_TEXT: &str = "No artists";

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_SHUFFLE: &str = "shuffle";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The labels the Hero's own action buttons already send (the album's Play
/// entries, its Shuffle, and its enqueue entry): the More-actions entries
/// whose labels match drop at mint time, so the menu names only what no
/// button offers, and an album whose remainder is empty hides the control.
const HERO_BUTTON_LABELS: [&str; 4] = ["Play", "Play All", "Shuffle", "Enqueue"];

/// The Hero's actions, in paint order (design D5): the stable id the core
/// resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 3] = [
    (HERO_PLAY, "Play"),
    (HERO_SHUFFLE, "Shuffle"),
    (HERO_ENQUEUE, "Enqueue"),
];

/// The word a Workspace body's header row names (design D4): the table's
/// accessible name today.
const WORKSPACE_HEADING: &str = "Tracklist";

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

impl GuiMusicDetail {
    /// The Music Hero's neutral frame (design D5): the picked subject's Hero
    /// with its Workspace body, `None` while the detail holds no Hero.
    #[must_use]
    pub fn hero_frame(&self) -> Option<GuiHeroFrame> {
        let hero = self.hero.as_ref()?;
        Some(GuiHeroFrame {
            header: hero_header(hero),
            detail: hero_detail(hero),
            art_shape: GuiArtShapeFrame::Square,
            art: self.art.clone(),
            overview: None,
            cast: Vec::new(),
            actions: hero_actions(),
            menu: hero_menu(&hero.menu),
            favourite: None,
            backdrop: None,
            body: GuiHeroBodyFrame::Workspace(hero_body(hero, self.playing_track_id.as_deref())),
        })
    }
}

/// The list header's facts (design D6): the Emby mark, the collection
/// dropdown, the refresh control, a tree list's Expand all and Collapse all
/// controls, and the `/` filter field, whose placeholder names the selection
/// the filter narrows. Music sorts by name, so it carries no sort control.
fn list_header(collections: &GuiCollections) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark(GuiServiceMarkFrame::Emby),
        sort: None,
        choices: vec![collections_choice(COLLECTIONS_CHOICE_ID, collections)],
        filter: Some(GuiListFilterFrame {
            placeholder: filter_placeholder(collections),
            label: "Filter artists".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        expand_all: true,
        collapse_all: true,
    }
}

/// The filter field's placeholder (design D6): the selection's names, as the
/// canvas words it, and `All` while the selection is the whole library.
fn filter_placeholder(collections: &GuiCollections) -> String {
    match collections.selected_names().as_slice() {
        [] => "Filter All".to_owned(),
        names => format!("Filter {}", names.join(" + ")),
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
        playing: false,
        span: None,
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
        playing: false,
        span: None,
        art: Some(row_thumb_frame(&artist.art, artist.media)),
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
            trailing: Some(GuiMetaSegmentFrame {
                text: album.year.clone(),
                kind: GuiMetaKindFrame::Date,
            }),
        },
        play: None,
        playing: false,
        span: None,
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
/// row's own `track:{track_id}` encoding. The tree paints no playing mark, so
/// its rows are never the playing row.
fn tree_track_row(track: &GuiMusicTrackFrame) -> GuiListRowFrame {
    track_row(
        GuiRowKey::new(format!("track:{}", track.track_id)),
        2,
        track,
        false,
    )
}

/// One track row of a Workspace body: a leaf whose key is the track's own
/// stable id, the value the destination's commands name. `playing` is the
/// carried playhead fact: the row that plays paints its own mark.
fn workspace_track_row(track: &GuiMusicTrackFrame, playing: bool) -> GuiListRowFrame {
    track_row(GuiRowKey::new(track.track_id.clone()), 0, track, playing)
}

/// The cells a track row carries, on a list or in a Workspace body: the
/// number and the duration in the number and trailing cells. A track is no
/// collection, so it offers no shuffle.
fn track_row(
    key: GuiRowKey,
    depth: usize,
    track: &GuiMusicTrackFrame,
    playing: bool,
) -> GuiListRowFrame {
    GuiListRowFrame {
        key,
        role: GuiRowRole::Leaf,
        depth,
        cells: GuiRowCellsFrame {
            number: Some(track.number.to_string()),
            title: track.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: Some(GuiMetaSegmentFrame {
                text: track.duration.clone(),
                kind: GuiMetaKindFrame::Time,
            }),
        },
        play: None,
        playing,
        span: None,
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

/// The Hero's header band (design D5): the artist's name, and the artist
/// page's fact pills. An album subject's header carries no pill.
fn hero_header(hero: &GuiMusicHeroFrame) -> GuiHeroHeaderFrame {
    GuiHeroHeaderFrame {
        title: hero.artist.clone(),
        pills: artist_page_pills(hero),
    }
}

/// The Hero's detail block (design D5): the album block for an album subject,
/// and the artist's name alone for an artist page.
fn hero_detail(hero: &GuiMusicHeroFrame) -> GuiHeroDetailFrame {
    match &hero.subject {
        GuiMusicHeroSubjectFrame::Album(album) => GuiHeroDetailFrame {
            label: album.name.clone(),
            eyebrow: Some(vec![GuiMetaSegmentFrame {
                text: album.year.clone(),
                kind: GuiMetaKindFrame::Date,
            }]),
            name: Some(album.name.clone()),
            name_episode: false,
            pills: album_pills(hero),
            rows: Vec::new(),
        },
        GuiMusicHeroSubjectFrame::Artist(_) => GuiHeroDetailFrame {
            label: hero.artist.clone(),
            eyebrow: None,
            name: None,
            name_episode: false,
            pills: Vec::new(),
            rows: Vec::new(),
        },
    }
}

/// The Hero's action row (design D5): the album's or the artist page's Play,
/// Shuffle, and Enqueue, in paint order.
fn hero_actions() -> Vec<GuiHeroActionFrame> {
    HERO_ACTIONS
        .iter()
        .map(|(id, label)| GuiHeroActionFrame {
            id: GuiHeroActionId::new(*id),
            label: (*label).to_owned(),
        })
        .collect()
}

/// The Hero's More-actions menu (design D8): the frame's entries in the
/// shared builder's order — the order the core's execution rebuild indexes —
/// minus the entries the Hero's own buttons already send. The artist page's
/// frame carries none, so its Hero paints no More actions control.
fn hero_menu(menu: &[GuiMusicMenuEntryFrame]) -> Vec<GuiHeroMenuEntryFrame> {
    menu.iter()
        .filter(|entry| !HERO_BUTTON_LABELS.contains(&entry.label.as_str()))
        .map(GuiHeroMenuEntryFrame::from)
        .collect()
}

/// The Hero's body band (design D5): the picked album's tracklist, or the
/// artist page's tracks grouped by album. Both are one Workspace list, and
/// `playing` names the track that plays at the playhead.
fn hero_body(hero: &GuiMusicHeroFrame, playing: Option<&str>) -> GuiListFrame {
    match &hero.subject {
        GuiMusicHeroSubjectFrame::Album(album) => GuiListFrame {
            id: GuiListId::new(format!("music-hero:{}", gui_album_row_id(&album.album_id))),
            shape: GuiListShape::Flat,
            header: Box::new(workspace_header()),
            rows: Arc::from(
                album
                    .tracks
                    .iter()
                    .flatten()
                    .map(|track| workspace_track_row(track, plays(track, playing)))
                    .collect::<Vec<_>>(),
            ),
            letters: None,
            notice: None,
        },
        GuiMusicHeroSubjectFrame::Artist(page) => GuiListFrame {
            id: GuiListId::new(format!(
                "music-hero:{}",
                gui_artist_row_id(&page.artist_key)
            )),
            shape: GuiListShape::Flat,
            header: Box::new(workspace_header()),
            rows: Arc::from(artist_page_rows(page, playing)),
            letters: None,
            notice: None,
        },
    }
}

/// A Workspace list's header (design D4): the table's name, and no sort,
/// choice, filter, refresh, or tree control.
fn workspace_header() -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title(WORKSPACE_HEADING.to_owned()),
        sort: None,
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::None,
        expand_all: false,
        collapse_all: false,
    }
}

/// The artist page's body rows (design D5): one `Heading` row per album, over
/// the album's track rows while the cache holds them.
fn artist_page_rows(page: &GuiMusicArtistPageFrame, playing: Option<&str>) -> Vec<GuiListRowFrame> {
    let mut rows = Vec::new();
    for album in &page.albums {
        rows.push(album_heading_row(album));
        rows.extend(
            album
                .tracks
                .iter()
                .flatten()
                .map(|track| workspace_track_row(track, plays(track, playing))),
        );
    }
    rows
}

/// Whether `track` is the track playing at the playhead.
fn plays(track: &GuiMusicTrackFrame, playing: Option<&str>) -> bool {
    playing == Some(track.track_id.as_str())
}

/// One album label of the artist page: a `Heading` row that no press selects.
fn album_heading_row(album: &GuiMusicAlbumFrame) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(format!("album-label:{}", album.album_id)),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: album_label(album),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The album label's text: the album's name, and its release year after a
/// separator while the Service names one.
fn album_label(album: &GuiMusicAlbumFrame) -> String {
    if album.year.is_empty() {
        album.name.clone()
    } else {
        format!("{} · {}", album.name, album.year)
    }
}

/// One fact pill over its typed segments (design D1): a plain fact, no link.
fn fact_pill(segments: Vec<GuiMetaSegmentFrame>) -> GuiHeroPillFrame {
    GuiHeroPillFrame {
        segments,
        link: None,
    }
}

/// `13 tracks` and `44:25` as two pills: the track count, then the total time.
/// The count is singular when it is one, and each value carries its own type
/// (design D14 of `add-gui-settings-screen`).
pub fn track_total_pills(total: &GuiMusicTrackTotalFrame) -> Vec<GuiHeroPillFrame> {
    vec![
        fact_pill(vec![
            GuiMetaSegmentFrame {
                text: total.count.to_string(),
                kind: GuiMetaKindFrame::Count,
            },
            GuiMetaSegmentFrame {
                text: match total.count {
                    1 => " track",
                    _ => " tracks",
                }
                .to_owned(),
                kind: GuiMetaKindFrame::Plain,
            },
        ]),
        fact_pill(vec![GuiMetaSegmentFrame {
            text: total.duration.clone(),
            kind: GuiMetaKindFrame::Time,
        }]),
    ]
}

/// An album count's pill, `3 albums` in the singular when the count is one.
fn album_count_pill(count: usize) -> GuiHeroPillFrame {
    fact_pill(vec![
        GuiMetaSegmentFrame {
            text: count.to_string(),
            kind: GuiMetaKindFrame::Count,
        },
        GuiMetaSegmentFrame {
            text: match count {
                1 => " album",
                _ => " albums",
            }
            .to_owned(),
            kind: GuiMetaKindFrame::Plain,
        },
    ])
}

/// A year span's text (gui-music-artist-page design D6): the year alone when
/// the span's ends meet, `1986–1989` otherwise.
fn year_span_text(first: &str, last: &str) -> String {
    if first == last {
        first.to_owned()
    } else {
        format!("{first}\u{2013}{last}")
    }
}

/// The album block's pills (design D5): the album's track count and total
/// time, empty while the album's tracklist has not landed and while the
/// subject is the artist page.
#[must_use]
pub fn album_pills(hero: &GuiMusicHeroFrame) -> Vec<GuiHeroPillFrame> {
    hero.album()
        .and_then(|album| album.total.as_ref())
        .map_or_else(Vec::new, track_total_pills)
}

/// The artist page header's pills (gui-music-artist-page design D6, design
/// D5): the selected collections as a label pill, the artist's album count in
/// the union, the span of the artist's release years, and the track count and
/// total time once every album of the artist has loaded its tracks. Empty
/// while the subject is an album.
#[must_use]
pub fn artist_page_pills(hero: &GuiMusicHeroFrame) -> Vec<GuiHeroPillFrame> {
    let GuiMusicHeroSubjectFrame::Artist(page) = &hero.subject else {
        return Vec::new();
    };
    let mut pills = Vec::new();
    if !hero.collections.is_empty() {
        pills.push(fact_pill(vec![GuiMetaSegmentFrame {
            text: hero.collections.join(" + "),
            kind: GuiMetaKindFrame::Label,
        }]));
    }
    pills.push(album_count_pill(hero.album_count));
    if let Some((first, last)) = page.years.as_ref() {
        pills.push(fact_pill(vec![GuiMetaSegmentFrame {
            text: year_span_text(first, last),
            kind: GuiMetaKindFrame::Date,
        }]));
    }
    if let Some(total) = hero.artist_tracks.as_ref() {
        pills.extend(track_total_pills(total));
    }
    pills
}
