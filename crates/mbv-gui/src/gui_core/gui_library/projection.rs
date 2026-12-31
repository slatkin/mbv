//! The GUI Library's Music projection (add-gui-library-panel design D5): one
//! artist list per collection — each collection's artists by `ArtistKey` in
//! artist sort-name order, their albums with the cached tracklists — and the
//! Hero's facts for the picked album. The projection lists every collection, so
//! its rows and filter cover the whole destination (change
//! `tree-accordion-library-roots` design D6). The destination paints no
//! collection dropdown (that change's design D8), so no selector rides here and
//! no set scopes anything: the Hero shows the destination's kept album (that
//! change's design D9). It reads `App` data only, so the TUI's own projections
//! and paint do not change.

mod music_hero;
mod music_sources;

use std::collections::HashMap;

use self::music_hero::{
    listed_artist, music_hero, music_picked_row, music_picked_track, warm_music_hero_neighbours,
};
use self::music_sources::{MusicSource, music_sources};
use mbv_music_model::{MusicAlbum, MusicKey, MusicService, MusicTrack};
use mbv_queue::ServiceKind;
use mbv_ui_model::music_grouping::{ArtistKey, group_album_plan, sorted_group_album_order};
use mbv_ui_model::sort_filter::strip_article;
use mbv_ui_model::ui_util::fmt_duration_short;

use super::GuiGroupAlbums;
use super::artwork::{GuiRowArt, GuiRowMediaKind, artist_row_source, row_art};
use super::list_layout::{GuiLayoutList, GuiListLayout, list_layout};
use super::tabs::MusicDestination;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_client_core::dispatch::library::artist_lookup::ArtistNameLookup;

/// One artist row of the Music list (design D5, D7): a collection's artist with
/// that collection's albums, in artist sort-name order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicArtist {
    /// The stable artist identity the collection groups by (design D5). It
    /// never comes from a display position, so the same artist under two
    /// collections keeps one identity and two rows.
    pub artist_key: ArtistKey,
    /// The artist's display name, the row's label.
    pub name: String,
    /// The letter heading and rail letter above this row (design D7): the
    /// first letter of the article-stripped sort name, or `#`.
    pub sort_letter: char,
    /// The artist's albums in its collection's order.
    pub albums: Vec<GuiMusicAlbum>,
    /// The row's art (gui-delineated-rows design D4).
    pub art: GuiRowArt,
    /// The media kind the row shows when it has no image (design D4).
    pub media: GuiRowMediaKind,
}

/// One collection of the Music list (change `tree-accordion-library-roots`
/// design D5, D6): the collection's stable Service id, its display name, and its
/// own artists. A destination with no collections — the album-only shape, whose
/// one group is the library itself — carries one list whose key and name are
/// empty, and the painter then emits its artists at the list's top level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicCollection {
    /// The collection's stable Service id, the collection row's key: a group
    /// id for a single library, a member library id for an aggregate.
    pub key: String,
    /// The collection's display name, the collection row's title.
    pub name: String,
    /// The collection's artists in artist sort-name order.
    pub artists: Vec<GuiMusicArtist>,
    /// Whether the collection's albums have landed. A collection still loading
    /// and one that failed carry no artist, so the collection row reads this to
    /// tell them from a loaded collection that holds no album.
    pub loaded: bool,
}

/// One album row of the Music list, and the Hero's picked album (design D5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicAlbum {
    /// The Service-neutral row this album is built from (add-subsonic-service
    /// design D1, D2): the Hero art and the track reads address it, so a
    /// display field and the row it came from cannot disagree.
    pub album: MusicAlbum,
    /// The album's stable Service id: a command names it, and the track
    /// fetch and the artwork are keyed by it.
    pub album_id: String,
    /// The album's display name (the folder-name parse when Emby names the
    /// item by its release folder).
    pub name: String,
    /// The album's release year, empty when the Service holds none.
    pub year: String,
    /// The cached tracklist in the cache's disc and track order; `None`
    /// until the album node's open lands `App::fetch_album_tracks`.
    pub tracks: Option<Vec<GuiMusicTrack>>,
    /// Whether the Service's track list has landed in the cache, even when it
    /// holds no track (change `artist-page-album-sections` design D4). `tracks`
    /// cannot say this: an album that landed empty carries `None` as well.
    pub tracks_landed: bool,
    /// The album's track count and total time, present exactly when `tracks`
    /// is (the tracklist header's facts).
    pub total: Option<GuiMusicTrackTotal>,
    /// How many tracks the album row says it holds: the cached tracklist's
    /// length, else the count the Service gave before that load; `None` while
    /// neither is known.
    pub track_count: Option<usize>,
    /// The album row's thumb (change `add-filesystem-service`, design D4): the
    /// Filesystem album's resolved cover, and nothing for a Service whose album
    /// rows carry no art. The read is the cache's alone, so the projection
    /// fetches nothing.
    pub art: Option<GuiRowArt>,
}

/// One tracklist row of the album block (design D5, D7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicTrack {
    /// The track's stable Service id, the identity a Play next, an Add to
    /// queue, or a pick sends.
    pub track_id: String,
    /// The track's display name.
    pub name: String,
    /// The track number the row paints: the Service's index number, or the
    /// track's position when it holds none.
    pub number: i64,
    /// The track's runtime, `M:SS` or `H:MM:SS`; empty when the Service holds
    /// none.
    pub duration: String,
}

/// A track count with its total time, as the Hero's artist header and album
/// block paint them (design D5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicTrackTotal {
    /// How many tracks the count covers.
    pub count: usize,
    /// Their summed runtime, `M:SS` or `H:MM:SS`.
    pub duration: String,
}

/// The Hero's subject (gui-music-artist-page design D1): the picked album,
/// or the picked artist's page while the projection still lists the artist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiMusicHeroSubject {
    /// The picked album, with its tracklist when the cache holds it.
    Album(GuiMusicAlbum),
    /// The picked artist's page.
    Artist(GuiMusicArtistPage),
}

/// The artist page the Hero shows while an artist is picked
/// (gui-music-artist-page design D1): the artist's albums in its collection's
/// order, with the span of their release years.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicArtistPage {
    /// The collection whose artist list holds the page (change
    /// `tree-accordion-library-roots` design D5): the page covers that
    /// collection's albums only, and its picked row key carries its prefix.
    pub collection: String,
    /// The artist's stable identity, the row the page pick names.
    pub artist_key: ArtistKey,
    /// The artist's albums in their collection's order, with their
    /// tracklists when the cache holds them.
    pub albums: Vec<GuiMusicAlbum>,
    /// The first and last release year of the albums that name one, in the
    /// collection's album order; `None` when no album names a year.
    pub years: Option<(String, String)>,
}

/// The Hero's facts for the picked subject (design D5; gui-music-artist-page
/// design D1): the artist header, and the subject — the picked album's block
/// and tracklist, or the artist page. The artwork is not here: the frame
/// carries it from the image cache (row 3.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicHero {
    /// The subject's artist.
    pub artist: String,
    /// The artist's album count in its collection.
    pub album_count: usize,
    /// The artist's track count and total time, present once every one of the
    /// artist's collection albums holds a cached tracklist (design D5).
    pub artist_tracks: Option<GuiMusicTrackTotal>,
    /// The picked subject: the artist page while the projection lists the
    /// page's artist, else the picked album (gui-music-artist-page design D1).
    pub subject: GuiMusicHeroSubject,
}

/// The Music projection the GUI Library panel paints (design D5): one artist
/// list per collection and the Hero's facts. Music carries no collection
/// selector (change `tree-accordion-library-roots` design D8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicProjection {
    /// Whether one of the collections' album lists has not landed yet.
    pub loading: bool,
    /// The failure line naming every collection whose album list failed to
    /// load; the collections that loaded keep their albums (design D5). The
    /// store's failure carries no Service message, so the line is worded here.
    pub failure: Option<String>,
    /// One artist list per collection, in catalog order (change
    /// `tree-accordion-library-roots` design D6): every collection's loaded
    /// albums, so one artist can show under two collections with each
    /// collection's own albums.
    pub collection_artists: Vec<GuiMusicCollection>,
    /// The Hero's facts for the picked album; `None` until the window content
    /// picks one of the projection's albums (design D2, D5).
    pub hero: Option<GuiMusicHero>,
    /// The picked subject's row key in the artist tree (design D6): the artist
    /// page's artist row, or the picked album's row, inside its collection. The
    /// window fills that row from it, so the filled row and the Hero's subject
    /// cannot disagree.
    pub selected: Option<String>,
    /// The track a "Find in Library" landing selects in the picked album's
    /// tracklist (change `add-subsonic-service`, design D13): the landing's
    /// own track id while the picked subject is the album it landed on, so the
    /// Hero's tracklist fills that row once its tracks are available. `None`
    /// for an artist page, and for an album no landing armed a track of.
    pub track: Option<String>,
    /// The collection the core keeps open for the destination, as the frame's
    /// open seed (change `tree-accordion-library-roots` design D9, D10): the
    /// collection the launch entry saved while the destination still lists it.
    /// `None` on the album-only shape, which paints no collection row, and for
    /// a saved collection the destination has dropped.
    pub open_collection: Option<String>,
}

/// One destination's per-collection artist lists, with the collections whose
/// album list failed and whether one is still loading (design D5, D6).
#[derive(Default)]
struct GuiMusicLists {
    collections: Vec<GuiMusicCollection>,
    failed: Vec<String>,
    loading: bool,
    /// The collection row the frame seeds open (change
    /// `tree-accordion-library-roots` design D9, D10), once the destination
    /// still lists the collection the core keeps open.
    open_collection: Option<String>,
}

impl GuiCore {
    /// The active destination's Music library (design D2, D5; the
    /// Service-qualified address of add-subsonic-service design D3).
    #[must_use]
    pub fn gui_music_destination(&self) -> Option<MusicDestination> {
        music_destination(&self.app)
    }

    /// The Music projection the GUI Library panel paints (design D5): one artist
    /// list per collection with its albums and cached tracklists, and the Hero's
    /// facts for the album the destination keeps (change
    /// `tree-accordion-library-roots` design D6, D8, D9).
    pub fn gui_music_projection(&mut self, dest: MusicDestination) -> GuiMusicProjection {
        music_projection(&mut self.app, &mut self.gui, dest)
    }
}

/// The active destination's Music library (design D2, D5; the
/// Service-qualified address of add-subsonic-service design D3, D13): the
/// Music destination the Library panel paints. `None` for every other
/// destination, which presents no Music section.
#[must_use]
pub(in crate::gui_core::gui_library) fn music_destination(app: &App) -> Option<MusicDestination> {
    match app.active_tab() {
        mbv_ui_model::tab_selection::TabSelection::Home
        | mbv_ui_model::tab_selection::TabSelection::OpdsBooks
        | mbv_ui_model::tab_selection::TabSelection::Feeds => None,
        mbv_ui_model::tab_selection::TabSelection::Library { service, index } => match service {
            ServiceKind::Emby => (index < app.emby_library_count()
                && app.is_grouped_music_library(index))
            .then(|| MusicDestination::emby(index)),
            // A Subsonic Music tab resolves to the destination that holds its
            // folder, which is the aggregate's lead for a member of one.
            ServiceKind::Subsonic => (index < app.subsonic_music_folder_count()).then(|| {
                super::aggregate::music_destination_of(app, MusicDestination::subsonic(index))
            }),
            // A readable Filesystem folder resolves to the destination that
            // holds it, which is the aggregate's lead for a member of one
            // (change `add-filesystem-service`, design D4).
            ServiceKind::Filesystem => (index < app.filesystem_music_folder_count()).then(|| {
                super::aggregate::music_destination_of(app, MusicDestination::filesystem(index))
            }),
            // The Audiobookshelf Service holds books and podcasts, never Music.
            ServiceKind::Audiobookshelf => None,
        },
    }
}

/// The Music projection over the `App` the GUI core owns (design D5): one artist
/// list per collection with its albums and cached tracklists, and the Hero's
/// facts for the album the destination keeps (change
/// `tree-accordion-library-roots` design D6, D8, D9).
#[must_use]
pub(in crate::gui_core::gui_library) fn music_projection(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
) -> GuiMusicProjection {
    let lists = music_collection_artists(app, gui, dest);
    let hero = music_hero(app, gui, dest, &lists.collections);
    let track = music_picked_track(gui, dest, hero.as_ref());
    let selected = music_picked_row(&lists.collections, hero.as_ref(), track.as_deref());
    let projection = GuiMusicProjection {
        loading: lists.loading,
        failure: failure_line(&lists.failed),
        collection_artists: lists.collections,
        hero,
        selected,
        track,
        open_collection: lists.open_collection,
    };
    warm_music_hero_neighbours(app, dest, &projection);
    projection
}

/// The collections of a Music destination as the album store keys them (design
/// D3): `(store destination, key)` pairs in catalog order — a single library's
/// `(itself, group id)` pairs, an aggregate's per-member `(member destination,
/// member library id)` pairs. The ensure pass's selection step, the install's
/// failed-mark clearing, and the header refresh share it, so the three
/// album-fetch sites fan out under one mapping. Every collection is named, so a
/// destination loads all of them when it opens (change
/// `tree-accordion-library-roots` design D6).
pub(in crate::gui_core::gui_library) fn music_source_keys(
    app: &App,
    dest: MusicDestination,
) -> Vec<(MusicDestination, String)> {
    music_sources(app, dest)
        .into_iter()
        .map(|source| (source.store, source.key))
        .collect()
}

/// One artist list per collection, in catalog order (design D5, D6): every
/// collection, loaded or not, with each loaded collection's albums grouped into its own artist rows, plus the
/// collections that failed and the ones still loading. A destination with no
/// collection rows — the album-only shape, whose one group is the library
/// itself — carries its one list with an empty key and name, so the painter
/// emits its artists at the list's top level.
fn music_collection_artists(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
) -> GuiMusicLists {
    let artists = dest
        .library_ref(app)
        .map_or_else(HashMap::new, |library| app.music_album_artists(&library));
    let layout = music_tree_layout(app, gui);
    let sources = music_sources(app, dest);
    let named = presents_collections(app, dest, &sources);
    let mut lists = GuiMusicLists::default();
    for source in &sources {
        let state = gui
            .music_albums
            .get(&source.store)
            .and_then(|groups| groups.get(&source.key));
        let (rows, loaded) = match state {
            Some(GuiGroupAlbums::Loaded(albums)) => {
                (music_artists(app, layout, dest, &artists, albums), true)
            }
            Some(GuiGroupAlbums::Failed) => {
                lists.failed.push(source.label.clone());
                (Vec::new(), false)
            }
            Some(GuiGroupAlbums::Loading) | None => {
                lists.loading = true;
                (Vec::new(), false)
            }
        };
        // A collection row comes from the catalog, so it is listed at once and
        // its artists fill in when its albums arrive.
        let (key, name) = if named {
            (source.key.clone(), source.label.clone())
        } else {
            (String::new(), String::new())
        };
        lists.collections.push(GuiMusicCollection {
            key,
            name,
            artists: rows,
            loaded,
        });
    }
    lists.open_collection = open_collection(gui, dest, named, &sources);
    lists
}

/// The collection the core keeps open for `dest`, as the frame's open seed
/// (change `tree-accordion-library-roots` design D9, D10): the kept key while
/// the destination paints collection rows and still lists that collection. The
/// album-only shape paints no collection row, and a key no source holds names no
/// row, so neither seeds anything.
fn open_collection(
    gui: &GuiClientState,
    dest: MusicDestination,
    named: bool,
    sources: &[MusicSource],
) -> Option<String> {
    if !named {
        return None;
    }
    let kept = gui.music_open_collections.get(&dest)?;
    sources
        .iter()
        .any(|source| source.key == *kept)
        .then(|| kept.clone())
}

/// Whether the destination paints collection rows (design D5): an aggregate's
/// member libraries, or a single library with a group level. The album-only
/// shape's one group is the library itself, so it names no collection and its
/// artist tree stays at the list's top level.
fn presents_collections(app: &App, dest: MusicDestination, sources: &[MusicSource]) -> bool {
    if super::aggregate::music_aggregate_members(app, dest).is_some() {
        return true;
    }
    let Some(library) = dest.library_ref(app) else {
        return false;
    };
    !matches!(sources, [only] if only.key == library.library_id)
}

/// One collection's artist rows in artist sort-name order (design D5, D6): the
/// `sorted_group_album_order` order of the collection's album facts, grouped
/// into one row per `ArtistKey` at its first occurrence. Only the collection's
/// own albums reach it, so an artist of two collections paints one row of each
/// collection's albums.
fn music_artists(
    app: &App,
    layout: Option<GuiListLayout>,
    dest: MusicDestination,
    artists: &HashMap<String, String>,
    albums: &[MusicAlbum],
) -> Vec<GuiMusicArtist> {
    let (facts, keys) = group_album_plan(artists, albums);
    let order = sorted_group_album_order(&facts);
    let mut rows: Vec<GuiMusicArtist> = Vec::new();
    let mut positions: HashMap<&ArtistKey, usize> = HashMap::new();
    for &index in &order {
        let (Some(facts), Some(album), Some(key)) =
            (facts.get(index), albums.get(index), keys.get(index))
        else {
            continue;
        };
        let (artist, year, name) = facts;
        let position = if let Some(position) = positions.get(key).copied() {
            position
        } else {
            rows.push(GuiMusicArtist {
                artist_key: key.clone(),
                name: artist.clone(),
                sort_letter: sort_letter(artist),
                albums: Vec::new(),
                art: music_artist_row_art(app, layout, dest.service, key),
                media: GuiRowMediaKind::Audio,
            });
            let position = rows.len() - 1;
            positions.insert(key, position);
            position
        };
        rows[position]
            .albums
            .push(music_album(app, layout, dest, album, year, name));
    }
    let subsonic_library = match dest.service {
        MusicService::Subsonic => dest.library_ref(app),
        MusicService::Emby | MusicService::Filesystem => None,
    };
    if let Some(library) = subsonic_library {
        for artist in &mut rows {
            let source = artist
                .albums
                .iter()
                .find_map(|album| album.album.cover_id.as_deref().filter(|id| !id.is_empty()))
                .map(|cover_id| super::artwork::GuiRowSource::Subsonic {
                    library_id: library.library_id.clone(),
                    cover_id: cover_id.to_owned(),
                });
            artist.art = row_art(app, layout, source.as_ref());
        }
    }
    rows
}

/// One album row of a collection, with its cached tracklist when the Service's
/// track cache holds it (design D5; add-subsonic-service design D2, D3). An
/// opened album's fetch fills that cache, and its drain sorts it into disc and
/// track order. The App read answers no track for an album whose list has not
/// landed, and such an album paints no block.
fn music_album(
    app: &App,
    layout: Option<GuiListLayout>,
    dest: MusicDestination,
    album: &MusicAlbum,
    year: &str,
    name: &str,
) -> GuiMusicAlbum {
    let key = album_key(dest, &album.id);
    let tracks = app.music_album_tracks(&key);
    let landed = (!tracks.is_empty()).then_some(tracks.as_slice());
    let track_count = landed.map(<[MusicTrack]>::len).or_else(|| {
        app.music_album_track_count(&key)
            .or(album.child_count)
            .and_then(|count| usize::try_from(count).ok())
    });
    GuiMusicAlbum {
        album: album.clone(),
        album_id: album.id.clone(),
        name: name.to_string(),
        year: year.to_string(),
        total: landed.map(track_total),
        tracks: landed.map(gui_music_tracks),
        tracks_landed: app.music_album_landed(&key),
        track_count,
        art: music_album_row_art(app, layout, dest.service, album),
    }
}

/// One album row's thumb (change `add-filesystem-service`, design D4): a
/// Filesystem album shows its resolved cover, and a Service whose album rows
/// carry no art shows none. The read is the row cache's alone, so a cached
/// cover paints and no fetch starts here.
fn music_album_row_art(
    app: &App,
    layout: Option<GuiListLayout>,
    service: MusicService,
    album: &MusicAlbum,
) -> Option<GuiRowArt> {
    match service {
        MusicService::Filesystem => {}
        MusicService::Emby | MusicService::Subsonic => return None,
    }
    let source = super::artwork::GuiRowSource::Filesystem {
        album: album.id.clone(),
    };
    Some(row_art(app, layout, Some(&source)))
}

/// The List layout the Music tree carries (design D10): the tree offers no
/// List layout, so its artist rows read the Compact size today, and the read is
/// the store's all the same.
fn music_tree_layout(app: &App, gui: &GuiClientState) -> Option<GuiListLayout> {
    list_layout(app, gui, GuiLayoutList::MusicTree)
}

/// The identity one album row's Service cache is read by: the destination's
/// Service and the album's own id (add-subsonic-service design D3).
pub(super) fn album_key(dest: MusicDestination, album_id: &str) -> MusicKey {
    MusicKey {
        service: dest.service,
        id: album_id.to_string(),
    }
}

/// One artist row's art (gui-delineated-rows design D5; add-subsonic-service
/// design D2): a Service-named artist shows its own `Primary` image, read from
/// the row cache alone, and the fallback identity — a name the Service never
/// named — has no source. The Service owns the source, so an artist of a
/// Service that holds no Music paints no art.
pub(crate) fn music_artist_row_art(
    app: &App,
    layout: Option<GuiListLayout>,
    service: MusicService,
    key: &ArtistKey,
) -> GuiRowArt {
    match service {
        MusicService::Emby => match key {
            ArtistKey::Service(id) => row_art(app, layout, Some(&artist_row_source(id))),
            ArtistKey::Fallback(name) => ArtistNameLookup::item_id(app, name)
                .map_or(GuiRowArt::NoSource, |id| {
                    row_art(app, layout, Some(&artist_row_source(id)))
                }),
        },
        // Subsonic artist row art arrives with its `ImageSource` in task 9.5. A
        // Filesystem artist's art awaits the `File` and `EmbeddedPicture` image
        // sources (`add-filesystem-service` task 8.4).
        MusicService::Filesystem | MusicService::Subsonic => GuiRowArt::NoSource,
    }
}

/// The album ids of the shown artist page, in the collection's order
/// (gui-music-artist-page design D3; change `tree-accordion-library-roots`
/// design D5): the albums whose track loads the `ShowArtist` command and the
/// Music ensure pass start, read from the collection the pick names alone.
/// Empty while no page shows, and empty for a page pick the projection no
/// longer lists — that test is the one rule that drops the page, so its loads
/// drop with it.
pub(in crate::gui_core::gui_library) fn artist_page_album_ids(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
) -> Vec<String> {
    let Some(pick) = gui.music_artist_pages.get(&dest) else {
        return Vec::new();
    };
    let lists = music_collection_artists(app, gui, dest);
    listed_artist(&lists.collections, pick)
        .map(|(_, artist)| {
            artist
                .albums
                .iter()
                .map(|album| album.album_id.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// One track's runtime in whole seconds, clamped to the formatter's range.
pub(super) fn duration_secs(track: &MusicTrack) -> i64 {
    i64::try_from(track.duration_secs).unwrap_or(i64::MAX)
}

/// The album's tracklist rows (design D5, D7; add-subsonic-service design D2).
fn gui_music_tracks(tracks: &[MusicTrack]) -> Vec<GuiMusicTrack> {
    tracks
        .iter()
        .enumerate()
        .map(|(position, track)| GuiMusicTrack {
            track_id: track.id.clone(),
            name: track.title.clone(),
            number: track_number(track, position),
            duration: if track.duration_secs > 0 {
                fmt_duration_short(duration_secs(track))
            } else {
                String::new()
            },
        })
        .collect()
}

/// The track number a row paints: the Service's index number, or the track's
/// position when the Service holds none (the TUI's row rule).
fn track_number(track: &MusicTrack, position: usize) -> i64 {
    if track.number > 0 {
        i64::from(track.number)
    } else {
        i64::try_from(position)
            .unwrap_or(i64::MAX)
            .saturating_add(1)
    }
}

/// An album's track count and total time.
fn track_total(tracks: &[MusicTrack]) -> GuiMusicTrackTotal {
    let secs: i64 = tracks.iter().map(duration_secs).sum();
    GuiMusicTrackTotal {
        count: tracks.len(),
        duration: fmt_duration_short(secs),
    }
}

/// The failure line for the selected groups whose album list failed to load
/// (design D5). The store's `Failed` carries no message, so the groups are
/// named and the line is worded here.
fn failure_line(failed: &[String]) -> Option<String> {
    if failed.is_empty() {
        None
    } else {
        Some(format!("Couldn't load albums: {}", failed.join(", ")))
    }
}

/// An artist row's letter heading and rail letter (design D7): the first
/// letter of the article-stripped sort name that the artist order uses,
/// uppercased, or `#` for a name that starts with a digit or a non-ASCII
/// letter. Shared with the Shows rows' rail letters (design D12), which use
/// the same rule over the item's sort name.
pub(in crate::gui_core::gui_library) fn sort_letter(name: &str) -> char {
    mbv_ui_model::ui_util::sort_letter(strip_article(name))
}
