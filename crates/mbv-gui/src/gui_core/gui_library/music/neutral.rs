//! The Music destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the artist tree as one [`GuiListFrame`] and
//! the picked subject's Hero as one [`GuiHeroFrame`]. The window paints these
//! frames and sends a `GuiListAct` or a `GuiHeroAct` back (design D7); this
//! module resolves each act to the command the destination runs today.
//!
//! The tree frame holds every row the projection carries. The window's open
//! nodes and its filter text pick the rows it paints (design D11), so the frame
//! carries no open state and no filtered subset. The tree's rows are
//! [`tree`]'s own; the Hero's frames and the row cells both halves share are
//! this module's.
//!
//! ## The projection's facts, and the neutral field each one goes to
//!
//! [`GuiMusicProjection`] → [`GuiListFrame`]:
//!
//! | projection fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `music:{service}:{lib_idx}`; the index and the Service are the destination's |
//! | `loading` | the list's one notice, `Loading`, while no failure line outranks it |
//! | `failure` | the notice, `Failed`, with the line's own text: the highest priority |
//! | `collection_artists` with every list empty | the notice, `Empty`, with `No artists` |
//! | each collection's `key` and `name` | a `Collection` row at the list's top level (key `collection:{key}`, title the name, expandable, no art, no actions but the toggle), and, for a list whose key is empty, no row at all |
//! | each collection's `artists` | the collection's own artist rows one depth deeper, at the list's top level for the empty key |
//! | each artist's `sort_letter` | a `Heading` row above the first artist of the letter (key `{collection}/letter:{letter}`), and the rail's entry |
//! | each artist's `artist_key` | the row's key, in the shared `artist_row_id` encoding inside its collection |
//! | each artist's `name` | the row's title cell |
//! | each artist's `albums` | `Branch` rows under the artist row |
//! | each artist's `art` | the row's `art` thumb, with the image's fit and, while the row holds no image, its loading state |
//! | each artist's `media` | the thumb frame's media kind, which the thumb paints in place of a missing image |
//! | each album's `album_id` | the row's key, in the shared `album_row_id` encoding inside its collection |
//! | each album's `name` | the row's title cell |
//! | each album's `year` | the row's subtitle, empty while the Service holds none |
//! | each album's `tracks` | `Leaf` rows under the album row |
//! | each album's `total` | the row's typed facts, the track count and total time, empty until the tracklist lands; the Hero's pills carry it too |
//! | each track's `track_id` | the row's key, `track:{track_id}` inside its collection |
//! | each track's `name` | the row's title cell |
//! | each track's `number` | the row's number cell |
//! | each track's `duration` | the row's trailing segment, typed as a time |
//! | the tree itself | `shape: Tree`, and `expandable` on the collection, artist, and album rows |
//! | `open_collection` | the list's `open_seed`: the collection row the window opens one time |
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
//! | the subject's albums and tracks | the body's `Tracklist` list: the album's tracklist for an album subject, and one expandable `Heading` row per album — the album's name as its title and its year as its subtitle, absent while the Service names none — over its `Leaf` rows for an artist page |
//! | the picked item's artwork | the Hero's `art`, in the square shape |
//! | the playing track's id | `playing` on the body row whose track id it names: the playing tracklist row keeps its own mark |
//! | the picked item's menu entries | the Hero's `menu`: the More-actions entries the action buttons do not already offer, which the control paints and a press sends as `MenuEntry` |
//! | the action row | `Play`, `Shuffle`, and `Enqueue`, as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast, the overview, and the favourite heart | none on Music: empty, `None`, and `None` |

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFrame, GuiHeroMenuEntryFrame, GuiHeroMetaFrame,
    GuiSectionRowsFrame,
};
use crate::bridge::frame::library::{GuiArtShapeFrame, GuiLibrarySection};
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame, GuiListRowFrame, GuiListShape,
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowKey, GuiRowRole, GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, offered_layout};
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::{
    GuiCore, GuiLibraryMenuItem, GuiMusicAlbum, GuiMusicArtist, GuiMusicArtistPage,
    GuiMusicCollection, GuiMusicHero, GuiMusicHeroSubject, GuiMusicProjection, GuiMusicTrack,
    GuiMusicTrackTotal, MusicDestination, MusicRowTarget,
};
use mbv_queue::ServiceKind;

use super::super::music::{album_row_id, artist_row_id, collection_row_id};

/// The tree's own rows: the collection rows and the artist tree each holds.
mod tree;

#[cfg(test)]
mod tests;

/// The word the empty Music list paints: the collections landed holding no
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

/// The Music destination's section frames (design D6, D5): the artist tree and
/// the picked subject's Hero. The section's chrome (the tabs, the current tab, and the Home fact) is the
/// Library's, not one destination's, so the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    dest: MusicDestination,
    label: Option<&str>,
) -> GuiLibrarySection {
    if dest.service == ServiceKind::Filesystem
        && core.gui.filesystem_view_mode(dest)
            == crate::gui_core::gui_library::filesystem_folders::FilesystemViewMode::Folders
    {
        return crate::gui_core::gui_library::filesystem_folders::section(core, dest, label);
    }
    let projection = core.gui_music_projection(dest);
    // The Hero's art and menu follow the subject (gui-music-artist-page design
    // D5): the album subject keeps the album's art and the picked item's menu;
    // the artist page paints the artist's art and has no More actions, so its
    // menu is empty.
    let (art, menu, section_art) = match projection.hero.as_ref().map(|hero| &hero.subject) {
        Some(GuiMusicHeroSubject::Album(album)) => (
            Some(crate::art::GuiArtRef::from(
                &core.gui_library_artwork(dest, &album.album),
            )),
            core.gui_library_menu(dest, &MusicRowTarget::Album(album.album_id.clone())),
            Vec::new(),
        ),
        Some(GuiMusicHeroSubject::Artist(page)) => {
            let section_art: Vec<(GuiRowKey, crate::art::GuiArtRef)> = page
                .albums
                .iter()
                .map(|album| {
                    (
                        album_section_key(&album.album_id),
                        crate::art::GuiArtRef::from(&core.gui_library_artwork(dest, &album.album)),
                    )
                })
                .collect();
            let subsonic_default = (dest.service == ServiceKind::Subsonic).then(|| {
                page.albums
                    .iter()
                    .zip(&section_art)
                    .find(|(album, _)| {
                        album
                            .album
                            .cover_id
                            .as_deref()
                            .is_some_and(|id| !id.is_empty())
                    })
                    .map(|(_, (_, art))| art.clone())
            });
            let default_art = if let Some(Some(art)) = subsonic_default {
                art
            } else {
                crate::art::GuiArtRef::from(
                    &core.gui_artist_artwork(dest.service, &page.artist_key),
                )
            };
            (Some(default_art), Vec::new(), section_art)
        }
        None => (None, Vec::new(), Vec::new()),
    };
    let playing_track_id = crate::gui_core::playing_track_id_for_shell(core.app());
    GuiLibrarySection::without_chrome(
        list_frame(dest, &projection, label, playing_track_id.as_deref()),
        hero_frame(
            &projection,
            art,
            &menu,
            section_art,
            playing_track_id.as_deref(),
        ),
        None,
    )
}

/// The Music list's neutral frame (design D6): the collections' artist trees
/// with their letter headings and rail, the header facts, and the one notice.
fn list_frame(
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    label: Option<&str>,
    playing_track_id: Option<&str>,
) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new(dest.list_id()),
        shape: GuiListShape::Tree,
        selected: projection.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(dest.service, label)),
        rows: Arc::from(tree::list_rows(
            &projection.collection_artists,
            playing_track_id,
        )),
        letters: Some(tree::list_letters(&projection.collection_artists)),
        notice: list_notice(projection),
        // The collection the user left open, which the window opens one time
        // (change `tree-accordion-library-roots` design D10).
        open_seed: projection
            .open_collection
            .as_deref()
            .map(|collection| GuiRowKey::new(collection_row_id(collection))),
        reveal: None,
    }
}

/// The Music Hero's neutral frame (design D5): the picked subject's Hero with
/// its Tracklist body, `None` while the projection holds no Hero.
fn hero_frame(
    projection: &GuiMusicProjection,
    art: Option<crate::art::GuiArtRef>,
    menu: &[GuiLibraryMenuItem],
    section_art: Vec<(GuiRowKey, crate::art::GuiArtRef)>,
    playing_track_id: Option<&str>,
) -> Option<GuiHeroFrame> {
    let hero = projection.hero.as_ref()?;
    Some(GuiHeroFrame {
        // The picked album's or artist's own name titles the Hero (design D3).
        title: picked_name(hero),
        // The Music Hero names no library place, so no title is a link.
        title_link: false,
        // The artist page's Hero alone paints its title in capitals (user
        // request 2026-12-10): the album Hero's title keeps the item's case.
        title_caps: matches!(hero.subject, GuiMusicHeroSubject::Artist(_)),
        meta: hero_meta(hero),
        rows: Vec::new(),
        art_shape: GuiArtShapeFrame::Square,
        art,
        overview: None,
        cast: Vec::new(),
        actions: hero_actions(),
        menu: hero_menu(hero, menu),
        favourite: None,
        body: GuiHeroBodyFrame::Tracklist {
            list: hero_body(hero, playing_track_id, projection.track.as_deref()),
            sections_landed: sections_landed(hero),
            section_seed: None,
            // A Music section's rows are its plain track rows (change
            // `shows-hero-season-sections` design D4, D6).
            section_rows: GuiSectionRowsFrame::Plain,
            section_art,
        },
    })
}

/// Whether every section the Hero's body paints has landed (change
/// `artist-page-album-sections` design D4): the picked album's, or each album
/// of the artist page's.
fn sections_landed(hero: &GuiMusicHero) -> bool {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album.tracks_landed,
        GuiMusicHeroSubject::Artist(page) => page.albums.iter().all(|album| album.tracks_landed),
    }
}

/// The picked row's name (gui-music-artist-page design D6): the album's name
/// for an album subject, the artist's name for an artist page, so a reader
/// never matches on the subject. It is the Hero's title (design D3).
fn picked_name(hero: &GuiMusicHero) -> String {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album.name.clone(),
        GuiMusicHeroSubject::Artist(_) => hero.artist.clone(),
    }
}

/// The list header's facts (design D6): the owning Service's mark, the refresh
/// control, and the `/` filter field, whose placeholder names the destination
/// the filter narrows. Music carries no collection dropdown (change
/// `tree-accordion-library-roots` design D8) and sorts by name, so it carries
/// no choice and no sort control.
fn list_header(service: ServiceKind, label: Option<&str>) -> GuiListHeaderFrame {
    let choices = if service == ServiceKind::Filesystem {
        vec![
            crate::gui_core::gui_library::filesystem_folders::view_choice(
                crate::gui_core::gui_library::filesystem_folders::FilesystemViewMode::Grouped,
            ),
        ]
    } else {
        Vec::new()
    };
    GuiListHeaderFrame {
        heading: destination_heading(service, label),
        sort: None,
        layout: offered_layout(GuiLayoutList::MusicTree),
        columns: Vec::new(),
        choices,
        filter: Some(GuiListFilterFrame {
            placeholder: filter_placeholder(label),
            label: "Filter artists".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
    }
}

/// The destination's heading (design D6; change `add-filesystem-service` design
/// D4): the mark of the Service that owns the library beside the destination's
/// name, and, for a Filesystem destination, the name as a plain text title with
/// no Service mark.
fn destination_heading(service: ServiceKind, label: Option<&str>) -> GuiListHeadingFrame {
    match service_mark(service) {
        Some(mark) => heading_mark(mark, label),
        // The destination names no library yet, and the Filesystem aggregate's
        // default name is `Files` (design D2).
        None => GuiListHeadingFrame::Title(label.unwrap_or("Files").to_owned()),
    }
}

/// The destination's Service mark (design D6; change `add-subsonic-service`
/// design D13): the mark of the Service that owns the library, so an Emby
/// destination paints the Emby mark and a Subsonic destination the Subsonic
/// one. `None` for a Filesystem destination, whose header carries its name as
/// text (change `add-filesystem-service` design D4).
fn service_mark(service: ServiceKind) -> Option<GuiServiceMarkFrame> {
    match service {
        ServiceKind::Emby => Some(GuiServiceMarkFrame::Emby),
        ServiceKind::Subsonic => Some(GuiServiceMarkFrame::Subsonic),
        // The Audiobookshelf Service holds books and podcasts, never Music, so
        // no Music destination of its kind reaches this header.
        ServiceKind::Audiobookshelf => Some(GuiServiceMarkFrame::Audiobookshelf),
        ServiceKind::Filesystem => None,
    }
}

/// The filter field's placeholder (change `tree-accordion-library-roots` design
/// D8): the destination's own label, the name the filter narrows, because the
/// checked set's names went with the collection dropdown.
fn filter_placeholder(label: Option<&str>) -> String {
    label.map_or_else(
        || "Filter artists".to_owned(),
        |label| format!("Filter {label}"),
    )
}

/// The one notice the list paints (design D6): the failure line while one
/// holds, else the load line, else the empty line while no collection lists an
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
    projection
        .collection_artists
        .iter()
        .all(|collection| collection.artists.is_empty())
        .then(|| GuiListNoticeFrame {
            kind: GuiListNoticeKind::Empty,
            text: EMPTY_LIST_TEXT.to_owned(),
        })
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
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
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
/// its collection, the span of the artist's release years, and the track count and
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
/// artist page's tracks grouped by album. Both are one tracklist body, and
/// `playing` names the track that plays at the playhead. `picked_track` is the
/// track a "Find in Library" landing selected (change `add-subsonic-service`,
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
            open_seed: None,
            reveal: None,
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
            open_seed: None,
            reveal: None,
        },
    }
}

/// The body list's header (design D4): an untitled heading, and no sort,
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
    }
}

/// The artist page's body rows (design D5): one expandable `Heading` row per
/// album, over the album's track rows while the cache holds them.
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

/// The section heading row key for an album on the artist page.
fn album_section_key(album_id: &str) -> GuiRowKey {
    GuiRowKey::new(format!("album-label:{album_id}"))
}

/// One album header of the artist page (change `artist-page-album-sections`
/// design D3): an expandable `Heading` row that no press selects, titled by the
/// album's name alone, with its release year as the subtitle while the Service
/// names one.
fn album_heading_row(album: &GuiMusicAlbum) -> GuiListRowFrame {
    GuiListRowFrame {
        key: album_section_key(&album.album_id),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: album.name.clone(),
            subtitle: (!album.year.is_empty()).then(|| album.year.clone()),
            facts: Vec::new(),
            trailing: None,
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
            actions: Vec::new(),
            toggle: false,
        },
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

/// `13 tracks` as typed segments. The count is singular when it is one, and each
/// value carries its own type (design D14 of `add-gui-settings-screen`).
fn track_count_segments(count: usize) -> Vec<GuiMetaSegmentFrame> {
    vec![
        GuiMetaSegmentFrame {
            text: count.to_string(),
            kind: GuiMetaKindFrame::Count,
        },
        GuiMetaSegmentFrame {
            text: match count {
                1 => " track",
                _ => " tracks",
            }
            .to_owned(),
            kind: GuiMetaKindFrame::Plain,
        },
    ]
}

/// The track count's segments and the total time's segment, apart.
fn track_total_parts(
    total: &GuiMusicTrackTotal,
) -> (Vec<GuiMetaSegmentFrame>, GuiMetaSegmentFrame) {
    let count = track_count_segments(total.count);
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
