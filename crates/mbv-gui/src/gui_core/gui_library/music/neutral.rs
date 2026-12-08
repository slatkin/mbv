//! The Music destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the artist tree as one [`GuiListFrame`] and
//! the picked subject's Hero as one [`GuiHeroFrame`], beside the Status bar's
//! location line. The window paints these frames and sends a `GuiListAct` or a
//! `GuiHeroAct` back (design D7); this module resolves each act to the command
//! the destination runs today.
//!
//! The tree frame holds every row the union carries. The window's open nodes
//! and its filter text pick the rows it paints (design D11), so the frame
//! carries no open state and no filtered subset.
//!
//! ## The projection's facts, and the neutral field each one goes to
//!
//! [`GuiMusicProjection`] → [`GuiListFrame`]:
//!
//! | projection fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `music:{service}:{lib_idx}`; the index and the Service are the destination's |
//! | `collections` | the header's one `GuiChoiceFrame` (id `collections`, the selector's trigger label, the checkbox its entries paint, the filter row that narrows them, the All row, and every collection with its checked flag) |
//! | `loading` | the list's one notice, `Loading`, while no failure line outranks it |
//! | `failure` | the notice, `Failed`, with the line's own text: the highest priority |
//! | an empty `artists` | the notice, `Empty`, with `No artists` |
//! | each artist's `sort_letter` | a `Heading` row above the first artist of the letter (key `letter:{letter}`), and the rail's entry |
//! | each artist's `artist_key` | the row's key, in the shared `artist_row_id` encoding |
//! | each artist's `name` | the row's title cell |
//! | each artist's `albums` | `Branch` rows at depth one |
//! | each artist's `art` | the row's `art` thumb, with the image's fit and, while the row holds no image, its loading state |
//! | each artist's `media` | the thumb frame's media kind, which the thumb paints in place of a missing image |
//! | each album's `album_id` | the row's key, in the shared `album_row_id` encoding |
//! | each album's `name` | the row's title cell |
//! | each album's `year` | the row's subtitle, empty while the Service holds none |
//! | each album's `tracks` | `Leaf` rows at depth two |
//! | each album's `total` | the row's typed facts, the track count and total time, empty until the tracklist lands; the Hero's pills carry it too |
//! | each track's `track_id` | the row's key, `track:{track_id}` |
//! | each track's `name` | the row's title cell |
//! | each track's `number` | the row's number cell |
//! | each track's `duration` | the row's trailing segment, typed as a time |
//! | the tree itself | `shape: Tree`, and `expandable` on the artist and album rows |
//! | the hover controls | `Play`, `Enqueue`, and `Shuffle` with a toggle on an artist and an album, and `Play` and `Enqueue` on a track; an artist the Service does not resolve offers the toggle alone |
//!
//! [`GuiMusicHero`] → [`GuiHeroFrame`]:
//!
//! | projection fact | neutral field |
//! | --- | --- |
//! | `hero` (`None`) | no Hero frame |
//! | `hero.subject`, album | the title: the album's own name |
//! | `hero.subject`, artist page | the title: the artist's name |
//! | `hero.artist` | the album Hero's first meta entry |
//! | the album's `year` | the album Hero's next meta entry, typed as a date |
//! | the album's track count and total time | the album Hero's remaining meta entries |
//! | `hero.album_count`, the artist page's year span, and `hero.artist_tracks` | the artist page's meta entries, in that order |
//! | `hero.collections` | none: the Library's Status bar carries the selected collections |
//! | the subject's albums and tracks | the body's `Workspace` list: the album's tracklist for an album subject, and one `Heading` row per album over its `Leaf` rows for an artist page |
//! | the picked item's artwork | the Hero's `art`, in the square shape |
//! | the playing track's id | `playing` on the body row whose track id it names: the playing Workspace row keeps its own mark |
//! | the picked item's menu entries | the Hero's `menu`: the More-actions entries the action buttons do not already offer, which the control paints and a press sends as `MenuEntry` |
//! | the action row | `Play`, `Shuffle`, and `Enqueue`, as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast, the overview, and the favourite heart | none on Music: empty, `None`, and `None` |
//!
//! The location line is the destination's tab label, the selected collections,
//! and the picked subject's name (design D10).

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFrame, GuiHeroMenuEntryFrame, GuiHeroMetaFrame,
};
use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiLibrarySection, GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame,
};
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiLetterFrame, GuiLettersFrame, GuiListFilterFrame, GuiListFrame,
    GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListNoticeFrame, GuiListNoticeKind,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
    GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, offered_layout};
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::gui_library::neutral_common::letter_heading;
use crate::gui_core::{
    GuiCollections, GuiCore, GuiLibraryMenuItem, GuiMusicAlbum, GuiMusicArtist, GuiMusicArtistPage,
    GuiMusicHero, GuiMusicHeroSubject, GuiMusicProjection, GuiMusicTrack, GuiMusicTrackTotal,
    MusicDestination, MusicRowTarget,
};
use mbv_queue::ServiceKind;
use mbv_ui_model::music_grouping::ArtistKey;

use super::super::music::{album_row_id, artist_row_id, track_row_id};
use crate::bridge::frame::library::collections::collections_choice;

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

/// The Music destination's section frames (design D6, D5): the artist tree,
/// the picked subject's Hero, and the Status bar's location segments. The
/// section's chrome (the tabs, the current tab, and the Home fact) is the
/// Library's, not one destination's, so the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    dest: MusicDestination,
    label: Option<&str>,
) -> GuiLibrarySection {
    let projection = core.gui_music_projection(dest);
    // The Hero's art and menu follow the subject (gui-music-artist-page design
    // D5): the album subject keeps the album's art and the picked item's menu;
    // the artist page paints the artist's art and has no More actions, so its
    // menu is empty.
    let (art, menu) = match projection.hero.as_ref().map(|hero| &hero.subject) {
        Some(GuiMusicHeroSubject::Album(album)) => (
            Some(crate::art::GuiArtRef::from(
                &core.gui_library_artwork(dest, &album.album),
            )),
            core.gui_library_menu(dest, &MusicRowTarget::Album(album.album_id.clone())),
        ),
        Some(GuiMusicHeroSubject::Artist(page)) => (
            Some(crate::art::GuiArtRef::from(
                &core.gui_artist_artwork(dest.service, &page.artist_key),
            )),
            Vec::new(),
        ),
        None => (None, Vec::new()),
    };
    let playing_track_id = crate::gui_core::playing_track_id_for_shell(core.app());
    GuiLibrarySection {
        list: list_frame(dest, &projection, label),
        hero: hero_frame(&projection, art, &menu, playing_track_id.as_deref()),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        location: location(&projection, label),
    }
}

/// The Music list's neutral frame (design D6): the union's artist tree with
/// its letter headings and rail, the header facts, and the one notice.
fn list_frame(
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    label: Option<&str>,
) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new(dest.list_id()),
        shape: GuiListShape::Tree,
        selected: projection.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(dest.service, &projection.collections, label)),
        rows: Arc::from(list_rows(&projection.artists)),
        letters: Some(list_letters(&projection.artists)),
        notice: list_notice(projection),
    }
}

/// The Music Hero's neutral frame (design D5): the picked subject's Hero with
/// its Workspace body, `None` while the projection holds no Hero.
fn hero_frame(
    projection: &GuiMusicProjection,
    art: Option<crate::art::GuiArtRef>,
    menu: &[GuiLibraryMenuItem],
    playing_track_id: Option<&str>,
) -> Option<GuiHeroFrame> {
    let hero = projection.hero.as_ref()?;
    Some(GuiHeroFrame {
        // The picked album's or artist's own name titles the Hero (design D3).
        title: picked_name(hero),
        // The Music Hero names no library place, so no title is a link.
        title_link: false,
        meta: hero_meta(hero),
        rows: Vec::new(),
        art_shape: GuiArtShapeFrame::Square,
        art,
        overview: None,
        cast: Vec::new(),
        actions: hero_actions(),
        menu: hero_menu(hero, menu),
        favourite: None,
        body: GuiHeroBodyFrame::Workspace(hero_body(
            hero,
            playing_track_id,
            projection.track.as_deref(),
        )),
    })
}

/// The Status bar's location segments (design D10): the destination's tab
/// label, the selected collection names in selector order, and the picked
/// subject's name — the album's title, or the artist's name while the Hero
/// shows the artist page (the `gui-client` spec's words).
fn location(projection: &GuiMusicProjection, label: Option<&str>) -> Vec<String> {
    let mut segments = Vec::new();
    segments.extend(label.map(ToOwned::to_owned));
    segments.extend(projection.collections.selected_names());
    if let Some(hero) = projection.hero.as_ref() {
        segments.push(picked_name(hero));
    }
    segments
}

/// The picked row's name (gui-music-artist-page design D6): the album's name
/// for an album subject, the artist's name for an artist page, so a reader
/// never matches on the subject. The location line ends with it, and it is
/// the Hero's title (design D3).
fn picked_name(hero: &GuiMusicHero) -> String {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album.name.clone(),
        GuiMusicHeroSubject::Artist(_) => hero.artist.clone(),
    }
}

/// The list header's facts (design D6): the owning Service's mark, the
/// collection dropdown, the refresh control, a tree list's Expand all and
/// Collapse all controls, and the `/` filter field, whose placeholder names the
/// selection the filter narrows. Music sorts by name, so it carries no sort
/// control.
fn list_header(
    service: ServiceKind,
    collections: &GuiCollections,
    label: Option<&str>,
) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(service_mark(service), label),
        sort: None,
        layout: offered_layout(GuiLayoutList::MusicTree),
        columns: Vec::new(),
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

/// The destination's Service mark (design D6; change `add-subsonic-service`
/// design D13): the mark of the Service that owns the library, so an Emby
/// destination paints the Emby mark and a Subsonic destination the Subsonic
/// one.
fn service_mark(service: ServiceKind) -> GuiServiceMarkFrame {
    match service {
        ServiceKind::Emby => GuiServiceMarkFrame::Emby,
        ServiceKind::Subsonic => GuiServiceMarkFrame::Subsonic,
        // The Audiobookshelf Service holds books and podcasts, never Music, so
        // no Music destination of its kind reaches this header.
        ServiceKind::Audiobookshelf => GuiServiceMarkFrame::Audiobookshelf,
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
fn list_notice(projection: &GuiMusicProjection) -> Option<GuiListNoticeFrame> {
    if let Some(failure) = &projection.failure {
        return Some(GuiListNoticeFrame {
            kind: GuiListNoticeKind::Failed,
            text: failure.clone(),
        });
    }
    if projection.loading {
        return Some(GuiListNoticeFrame {
            kind: GuiListNoticeKind::Loading,
            text: "Loading…".to_owned(),
        });
    }
    projection.artists.is_empty().then(|| GuiListNoticeFrame {
        kind: GuiListNoticeKind::Empty,
        text: EMPTY_LIST_TEXT.to_owned(),
    })
}

/// The artist tree's rows in paint order (design D6): the letter heading above
/// the first artist of each letter, then the artist, then its albums, then
/// each open album's tracks. The window's open nodes pick the rows it paints.
fn list_rows(artists: &[GuiMusicArtist]) -> Vec<GuiListRowFrame> {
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
    letter_heading(format!("letter:{letter}"), letter)
}

/// One artist row: the tree's top-level row, which opens to show its albums
/// and carries its art thumb.
fn artist_row(artist: &GuiMusicArtist) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(artist_row_id(&artist.artist_key)),
        role: GuiRowRole::Root,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: artist.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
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
        ArtistKey::Service(_) => vec![
            GuiRowActionId::Play,
            GuiRowActionId::Enqueue,
            GuiRowActionId::Shuffle,
        ],
        ArtistKey::Fallback(_) => Vec::new(),
    }
}

/// One album row: a tree parent at depth one, whose year paints the subtitle
/// cell and whose press picks the album. Its facts carry the track count and
/// total time once the album's tracklist lands.
fn album_row(album: &GuiMusicAlbum) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(album_row_id(&album.album_id)),
        role: GuiRowRole::Branch,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: album.name.clone(),
            subtitle: (!album.year.is_empty()).then(|| album.year.clone()),
            facts: album
                .total
                .as_ref()
                .map_or_else(Vec::new, track_total_segments),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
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
fn tree_track_row(track: &GuiMusicTrack) -> GuiListRowFrame {
    track_row(
        GuiRowKey::new(track_row_id(&track.track_id)),
        2,
        track,
        false,
    )
}

/// One track row of a Workspace body: a leaf whose key is the track's own
/// stable id, the value the destination's commands name. `playing` is the
/// carried playhead fact: the row that plays paints its own mark.
fn workspace_track_row(track: &GuiMusicTrack, playing: bool) -> GuiListRowFrame {
    track_row(GuiRowKey::new(track.track_id.clone()), 0, track, playing)
}

/// The cells a track row carries, on a list or in a Workspace body: the
/// number and the duration in the number and trailing cells. A track is no
/// collection, so it offers no shuffle.
fn track_row(
    key: GuiRowKey,
    depth: usize,
    track: &GuiMusicTrack,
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
        columns: Vec::new(),
        description: None,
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
fn list_letters(artists: &[GuiMusicArtist]) -> GuiLettersFrame {
    GuiLettersFrame {
        letters: GUI_RAIL_LETTERS
            .iter()
            .map(|letter| GuiLetterFrame {
                letter: *letter,
                first: artists
                    .iter()
                    .find(|artist| artist.sort_letter == *letter)
                    .map(|artist| GuiRowKey::new(artist_row_id(&artist.artist_key))),
            })
            .collect(),
    }
}

/// The Hero's meta line (design D3, D6): the larger unit's name first, then
/// the picked item's own short facts. An album belongs to its artist, so the
/// artist leads and the album's year, track count, and total time follow; the
/// artist page belongs to no larger unit, so its album count, release year
/// span, and total track count and time lead. The selected collections stay
/// out of the Hero: the Library's Status bar carries them.
fn hero_meta(hero: &GuiMusicHero) -> Vec<GuiHeroMetaFrame> {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album_meta(hero, album),
        GuiMusicHeroSubject::Artist(page) => artist_page_meta(hero, page),
    }
}

/// The album Hero's meta line (design D3): the artist's name, then the
/// album's year while the Service names one, then its track count and total
/// time once the album's tracklist lands.
fn album_meta(hero: &GuiMusicHero, album: &GuiMusicAlbum) -> Vec<GuiHeroMetaFrame> {
    let mut meta = vec![meta_entry(vec![GuiMetaSegmentFrame {
        text: hero.artist.clone(),
        kind: GuiMetaKindFrame::Plain,
    }])];
    if !album.year.is_empty() {
        meta.push(meta_entry(vec![GuiMetaSegmentFrame {
            text: album.year.clone(),
            kind: GuiMetaKindFrame::Date,
        }]));
    }
    if let Some(total) = album.total.as_ref() {
        meta.extend(track_total_meta(total));
    }
    meta
}

/// The artist page's meta line (design D3, D6): the artist's album count in
/// the union, the span of the artist's release years, and the track count and
/// total time once every album of the artist has loaded its tracks.
fn artist_page_meta(hero: &GuiMusicHero, page: &GuiMusicArtistPage) -> Vec<GuiHeroMetaFrame> {
    let mut meta = vec![album_count_meta(hero.album_count)];
    if let Some((first, last)) = page.years.as_ref() {
        meta.push(meta_entry(vec![GuiMetaSegmentFrame {
            text: year_span_text(first, last),
            kind: GuiMetaKindFrame::Date,
        }]));
    }
    if let Some(total) = hero.artist_tracks.as_ref() {
        meta.extend(track_total_meta(total));
    }
    meta
}

/// The Hero's action row (design D5): the album's or the artist page's Play,
/// Shuffle, and Enqueue, in paint order.
fn hero_actions() -> Vec<GuiHeroActionFrame> {
    actions_of(&HERO_ACTIONS)
}

/// The Hero's More-actions menu (design D8): the shared builder's entries in
/// its own order — the order the core's execution rebuild indexes — minus the
/// entries the Hero's own buttons already send. An artist page carries none, so
/// its Hero paints no More actions control.
fn hero_menu(hero: &GuiMusicHero, menu: &[GuiLibraryMenuItem]) -> Vec<GuiHeroMenuEntryFrame> {
    if !matches!(hero.subject, GuiMusicHeroSubject::Album(_)) {
        return Vec::new();
    }
    menu.iter()
        .filter(|entry| !HERO_BUTTON_LABELS.contains(&entry.label.as_str()))
        .map(|entry| GuiHeroMenuEntryFrame {
            label: entry.label.clone(),
            key_hint: entry.key_hint.clone(),
            index: entry.index,
        })
        .collect()
}

/// The Hero's body band (design D5): the picked album's tracklist, or the
/// artist page's tracks grouped by album. Both are one Workspace list, and
/// `playing` names the track that plays at the playhead. `picked_track` is the
/// track a "Go to Library" landing selected (change `add-subsonic-service`,
/// design D13): the album body fills that row, and a track the body does not
/// paint fills nothing.
fn hero_body(
    hero: &GuiMusicHero,
    playing: Option<&str>,
    picked_track: Option<&str>,
) -> GuiListFrame {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => GuiListFrame {
            id: GuiListId::new(format!("music-hero:{}", album_row_id(&album.album_id))),
            shape: GuiListShape::Flat,
            // The album body fills the track a landing selected; every other
            // row it marks is the one the playhead plays.
            selected: picked_track.map(GuiRowKey::new),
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
        GuiMusicHeroSubject::Artist(page) => GuiListFrame {
            id: GuiListId::new(format!("music-hero:{}", artist_row_id(&page.artist_key))),
            shape: GuiListShape::Flat,
            // A Hero body paints no pick: the rows it marks are the ones the
            // playhead plays.
            selected: None,
            header: Box::new(workspace_header()),
            rows: Arc::from(artist_page_rows(page, playing)),
            letters: None,
            notice: None,
        },
    }
}

/// A Workspace list's header (design D4): an untitled heading, and no sort,
/// choice, filter, refresh, or tree control.
fn workspace_header() -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        // An empty title paints the body bare, with no section label (user
        // direction 2026-11-26: the Music Hero carries no "Tracklist" label).
        heading: GuiListHeadingFrame::Title(String::new()),
        sort: None,
        layout: offered_layout(GuiLayoutList::HeroBody),
        columns: Vec::new(),
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::None,
        expand_all: false,
        collapse_all: false,
    }
}

/// The artist page's body rows (design D5): one `Heading` row per album, over
/// the album's track rows while the cache holds them.
fn artist_page_rows(page: &GuiMusicArtistPage, playing: Option<&str>) -> Vec<GuiListRowFrame> {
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
fn plays(track: &GuiMusicTrack, playing: Option<&str>) -> bool {
    playing == Some(track.track_id.as_str())
}

/// One album label of the artist page: a `Heading` row that no press selects.
fn album_heading_row(album: &GuiMusicAlbum) -> GuiListRowFrame {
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
        columns: Vec::new(),
        description: None,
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
fn album_label(album: &GuiMusicAlbum) -> String {
    if album.year.is_empty() {
        album.name.clone()
    } else {
        format!("{} · {}", album.name, album.year)
    }
}

/// One meta entry over its typed segments (design D3, D6): a plain fact, no
/// external link and no place entry.
fn meta_entry(segments: Vec<GuiMetaSegmentFrame>) -> GuiHeroMetaFrame {
    GuiHeroMetaFrame {
        segments,
        link: None,
        place: false,
    }
}

/// `13 tracks` and `44:25` as typed segments: the track count, then the total
/// time. The count is singular when it is one, and each value carries its own
/// type (design D14 of `add-gui-settings-screen`).
fn track_total_segments(total: &GuiMusicTrackTotal) -> Vec<GuiMetaSegmentFrame> {
    let (mut segments, time) = track_total_parts(total);
    segments.push(time);
    segments
}

/// The track count's segments and the total time's segment, apart.
fn track_total_parts(
    total: &GuiMusicTrackTotal,
) -> (Vec<GuiMetaSegmentFrame>, GuiMetaSegmentFrame) {
    let count = vec![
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
    ];
    let time = GuiMetaSegmentFrame {
        text: total.duration.clone(),
        kind: GuiMetaKindFrame::Time,
    };
    (count, time)
}

/// `13 tracks` and `44:25` as two meta entries: the count, then the total
/// time.
fn track_total_meta(total: &GuiMusicTrackTotal) -> Vec<GuiHeroMetaFrame> {
    let (count, time) = track_total_parts(total);
    vec![meta_entry(count), meta_entry(vec![time])]
}

/// An album count's entry, `3 albums` in the singular when the count is one.
fn album_count_meta(count: usize) -> GuiHeroMetaFrame {
    meta_entry(vec![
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
