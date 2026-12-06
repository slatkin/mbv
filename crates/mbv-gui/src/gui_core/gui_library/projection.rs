//! The GUI Library's Music projection (add-gui-library-panel design D5): the
//! group collection selector, the union of the selected groups' artists by
//! `ArtistKey` in artist sort-name order, their albums with the cached
//! tracklists, and the Hero's facts for the picked album. The selection is All
//! or a set of checked groups (gui-collection-dropdown design D1, D2, D11).
//! The projection reads `App` data only, so the TUI's own projections and paint
//! do not change.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use mbv_music_model::{MusicAlbum, MusicKey, MusicTrack};
use mbv_queue::ServiceKind;
use mbv_ui_model::library_hero::producers::music_album_source;
use mbv_ui_model::music_grouping::{ArtistKey, group_album_plan, sorted_group_album_order};
use mbv_ui_model::sort_filter::strip_article;
use mbv_ui_model::ui_util::fmt_duration_short;

use super::artwork::{GuiRowArt, GuiRowMediaKind, artist_row_source, row_art};
use super::collection::{GuiCollectionSet, GuiCollectionTarget, GuiCollections};
use super::collection_command::GuiCollectionSite;
use super::tabs::MusicDestination;
use super::{GuiGroupAlbums, GuiMusicCollectionSite};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_client_core::dispatch::library::artist_lookup::ArtistNameLookup;

/// One artist row of the Music list (design D5, D7): the union's artist with
/// its albums, in artist sort-name order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicArtist {
    /// The stable artist identity the union groups by (design D5). It never
    /// comes from a display position.
    pub artist_key: ArtistKey,
    /// The artist's display name, the row's label.
    pub name: String,
    /// The letter heading and rail letter above this row (design D7): the
    /// first letter of the article-stripped sort name, or `#`.
    pub sort_letter: char,
    /// The artist's albums in the union's order.
    pub albums: Vec<GuiMusicAlbum>,
    /// The row's art (gui-delineated-rows design D4).
    pub art: GuiRowArt,
    /// The media kind the row shows when it has no image (design D4).
    pub media: GuiRowMediaKind,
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
    /// The album's track count and total time, present exactly when `tracks`
    /// is (the tracklist header's facts).
    pub total: Option<GuiMusicTrackTotal>,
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
/// or the picked artist's page while the union still holds the artist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiMusicHeroSubject {
    /// The picked album, with its tracklist when the cache holds it.
    Album(GuiMusicAlbum),
    /// The picked artist's page.
    Artist(GuiMusicArtistPage),
}

/// The artist page the Hero shows while an artist is picked
/// (gui-music-artist-page design D1): the union's albums of the artist in the
/// union's order, with the span of their release years.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicArtistPage {
    /// The artist's stable identity, the row the page pick names.
    pub artist_key: ArtistKey,
    /// The union's albums of the artist, in the union's order, with their
    /// tracklists when the cache holds them.
    pub albums: Vec<GuiMusicAlbum>,
    /// The first and last release year of the albums that name one, in the
    /// union's album order; `None` when no album names a year.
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
    /// The selected collection names in pill order, the header's
    /// `ARTIST · <collections>` line (design D6).
    pub collections: Vec<String>,
    /// The artist's album count in the union.
    pub album_count: usize,
    /// The artist's track count and total time, present once every one of the
    /// artist's union albums holds a cached tracklist (design D5).
    pub artist_tracks: Option<GuiMusicTrackTotal>,
    /// The picked subject: the artist page while the union holds the page's
    /// artist, else the picked album (gui-music-artist-page design D1).
    pub subject: GuiMusicHeroSubject,
}

/// The Music projection the GUI Library panel paints (design D5): the group
/// collection selector, the artist union, and the Hero's facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiMusicProjection {
    /// The destination's collection selector (design D6): All, every group in
    /// the group level's order with its checked flag, the Groups noun, and no
    /// date order — Music sorts by name. The bridge's collections frame rides
    /// here.
    pub collections: GuiCollections,
    /// Whether one of the selected groups' album lists has not landed yet.
    pub loading: bool,
    /// The failure line naming every selected group whose album list failed
    /// to load; the groups that loaded keep their albums (design D5). The
    /// store's failure carries no Service message, so the line is worded here.
    pub failure: Option<String>,
    /// The union of the selected groups' artists, one row per `ArtistKey`, in
    /// artist sort-name order (design D5).
    pub artists: Vec<GuiMusicArtist>,
    /// The Hero's facts for the picked album; `None` until the window content
    /// picks one of the union's albums (design D2, D5).
    pub hero: Option<GuiMusicHero>,
    /// The picked subject's row key in the artist tree (design D6): the artist
    /// page's artist row, or the picked album's row. The window fills that row
    /// from it, so the filled row and the Hero's subject cannot disagree.
    pub selected: Option<String>,
}

/// The de-duplicated union of the selected groups' albums, with each album's
/// `(artist, year, name)` facts and stable `ArtistKey`, in pill order (design
/// D5), plus the groups that failed or are still loading.
#[derive(Default)]
struct GuiMusicUnion<'a> {
    albums: Vec<&'a MusicAlbum>,
    facts: Vec<(String, String, String)>,
    keys: Vec<ArtistKey>,
    failed: Vec<String>,
    loading: bool,
}

impl GuiCore {
    /// The active destination's Music library (design D2, D5; the
    /// Service-qualified address of add-subsonic-service design D3).
    #[must_use]
    pub fn gui_music_destination(&self) -> Option<MusicDestination> {
        music_destination(&self.app)
    }

    /// The Music projection the GUI Library panel paints (design D5): the
    /// Grouped Music library's pills, the union of the checked groups' artists
    /// with their albums and cached tracklists, and the Hero's facts for the
    /// picked album (gui-collection-dropdown design D1, D2, D11).
    pub fn gui_music_projection(&mut self, dest: MusicDestination) -> GuiMusicProjection {
        music_projection(&mut self.app, &mut self.gui, dest)
    }
}

/// The active destination's Music library (design D2, D5): the destination
/// whose Music content the GUI Library panel paints. `None` for every other
/// destination, which presents no Music section.
#[must_use]
pub(in crate::gui_core::gui_library) fn music_destination(app: &App) -> Option<MusicDestination> {
    let mbv_ui_model::tab_selection::TabSelection::EmbyLibrary(lib_idx) = app.active_tab() else {
        return None;
    };
    (lib_idx < app.emby_library_count() && app.is_grouped_music_library(lib_idx))
        .then(|| MusicDestination::emby(lib_idx))
}

/// The Music projection over the `App` the GUI core owns (design D5): the
/// Grouped Music library's pills, the union of the checked groups' artists
/// with their albums and cached tracklists, and the Hero's facts for the
/// picked album (gui-collection-dropdown design D1, D2, D11).
#[must_use]
pub(in crate::gui_core::gui_library) fn music_projection(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
) -> GuiMusicProjection {
    // The one effective-set read the frame takes: the helpers read the set it
    // borrows, so the frame never recomputes the retention.
    let set = effective_music_set(app, gui, dest);
    let collections =
        super::collection_command::collections(app, gui, GuiCollectionTarget::Music(dest.lib_idx));
    let sources = music_sources(app, dest, set.as_ref());
    let union = music_union(app, gui, dest, &sources);
    let artists = music_artists(app, dest, &union);
    let hero = music_hero(app, gui, dest, set.as_ref(), &artists, &collections);
    let selected = music_picked_row(hero.as_ref());
    let projection = GuiMusicProjection {
        collections,
        loading: union.loading,
        failure: failure_line(&union.failed),
        artists,
        hero,
        selected,
    };
    warm_music_hero_neighbours(app, dest, &projection);
    projection
}

/// Warm the Hero artwork of the album leaves neighbouring the picked one in
/// the painted tree order (artists in order, each artist's albums in order):
/// the TUI's grouped-Music neighbour window over the GUI's own projection,
/// through the shared navigation-idle gate. The pick's own art is the frame's
/// fetch, so the picked album is never warmed here.
fn warm_music_hero_neighbours(
    app: &mut App,
    dest: MusicDestination,
    projection: &GuiMusicProjection,
) {
    let Some(picked) = projection.hero.as_ref() else {
        return;
    };
    // The neighbour window follows the picked album through the tree. The
    // artist page picks no album, so nothing warms while it shows.
    let GuiMusicHeroSubject::Album(picked_album) = &picked.subject else {
        return;
    };
    let albums: Vec<&MusicAlbum> = projection
        .artists
        .iter()
        .flat_map(|artist| &artist.albums)
        .map(|album| &album.album)
        .collect();
    let Some(picked_index) = albums
        .iter()
        .position(|album| album.id == picked_album.album_id)
    else {
        return;
    };
    let ids: Vec<&str> = albums.iter().map(|album| album.id.as_str()).collect();
    super::artwork::warm_hero_neighbours(app, &ids, picked_index, |_app, album_id| {
        albums
            .iter()
            .copied()
            .find(|album| album.id == album_id)
            .and_then(|album| music_album_source(album, dest.service))
    });
}

/// The Grouped Music library's groups as the collection selector's catalog in
/// the group level's order (design D5, D6): each group's stable Service id and
/// its display name, read through the App's Service-dispatched group read
/// (add-subsonic-service D2).
pub(in crate::gui_core::gui_library) fn music_groups(
    app: &App,
    dest: MusicDestination,
) -> Vec<(String, String)> {
    let Some(library) = dest.library_ref(app) else {
        return Vec::new();
    };
    app.music_groups(&library)
        .into_iter()
        .map(|group| (group.id, group.name))
        .collect()
}

/// The Grouped Music library's effective selection (design D1): the stored
/// set, or All when none is stored. A checked set whose keys the library no
/// longer holds falls back to All (the spec's vanish rule); a group list that
/// has not landed admits the stored set as it is, since the list is what would
/// name its keys stale. A set nothing drops is returned borrowed, so a
/// per-frame reader clones nothing.
pub(crate) fn effective_music_set<'a>(
    app: &'a App,
    gui: &'a GuiClientState,
    dest: MusicDestination,
) -> Cow<'a, GuiCollectionSet> {
    GuiMusicCollectionSite(dest).effective_set(app, gui)
}

/// The selected collections of a Music destination as the album store keys
/// them (design D3): `(store destination, key)` pairs in pill order — a single
/// library's `(itself, group id)` pairs, an aggregate's per-member
/// `(member destination, member library id)` pairs. The ensure pass's
/// selection step, the install's failed-mark clearing, and the header refresh
/// share it, so the three album-fetch sites fan out under one mapping.
pub(in crate::gui_core::gui_library) fn music_source_keys(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
) -> Vec<(MusicDestination, String)> {
    let set = effective_music_set(app, gui, dest);
    music_sources(app, dest, set.as_ref())
        .into_iter()
        .map(|source| (source.store, source.key.to_owned()))
        .collect()
}

/// One selected collection of a Music destination as the album store keys it
/// (design D3): the destination whose `music_albums` entry holds the list, the
/// group or member key inside it, and the display name a failure line paints.
/// A single library reads its own entry under each group id; an aggregate
/// reads each member's own entry under that member's library id, which is the
/// member's implicit group id once it is album-only.
struct MusicSource<'a> {
    store: MusicDestination,
    key: &'a str,
    label: String,
}

/// The selected collections of a Music destination in pill order (design D1,
/// D2, D3): a single library's groups, or an aggregate destination's member
/// libraries, whose album-only shape makes each library its own implicit
/// group. All selects every collection and a checked set narrows the list to
/// its keys. `None`'s case for a single library — the group list has not
/// landed or the library holds no group — selects nothing, so the frame path
/// starts no fetch until the list lands.
fn music_sources<'a>(
    app: &'a App,
    dest: MusicDestination,
    set: &GuiCollectionSet,
) -> Vec<MusicSource<'a>> {
    let Some(lib_idx) = dest.emby_library_index() else {
        // Only an Emby destination aggregates Music today (add-subsonic-service
        // design D13), so a destination of another Service selects nothing
        // until its own mapping lands.
        return Vec::new();
    };
    if let Some(members) = super::aggregate::aggregate_members(app, lib_idx) {
        return members
            .into_iter()
            .filter_map(|member| {
                let id = app.emby_library_id(member)?;
                let selected = match set {
                    GuiCollectionSet::All => true,
                    GuiCollectionSet::Checked(keys) => keys.iter().any(|key| key == id),
                };
                selected.then(|| MusicSource {
                    store: dest.with_library_index(member),
                    key: id,
                    label: app.emby_library_name(member).unwrap_or(id).to_string(),
                })
            })
            .collect();
    }
    let Some(group_level) = super::launch::music_group_level(app, lib_idx) else {
        return Vec::new();
    };
    group_level
        .items
        .iter()
        .filter(|group| match set {
            GuiCollectionSet::All => true,
            GuiCollectionSet::Checked(keys) => keys.contains(&group.id),
        })
        .map(|group| MusicSource {
            store: dest,
            key: group.id.as_str(),
            label: group.name.clone(),
        })
        .collect()
}

/// The albums of the selected collections (design D1, D2, D3): each source's
/// whole album list, with the `(artist, year, name)` facts and stable
/// `ArtistKey` that `group_album_plan` derives from the App's album-artist
/// read (add-subsonic-service D2). All is every collection's list; a failed
/// fetch names the collection in the failure line.
fn music_union<'a>(
    app: &App,
    gui: &'a GuiClientState,
    dest: MusicDestination,
    sources: &[MusicSource<'_>],
) -> GuiMusicUnion<'a> {
    let artists = dest
        .library_ref(app)
        .map_or_else(HashMap::new, |library| app.music_album_artists(&library));
    let mut union = GuiMusicUnion::default();
    let mut seen: HashSet<&str> = HashSet::new();
    for source in sources {
        let Some(state) = gui
            .music_albums
            .get(&source.store)
            .and_then(|groups| groups.get(source.key))
        else {
            union.loading = true;
            continue;
        };
        match state {
            GuiGroupAlbums::Loaded(albums) => {
                extend_music_union(&artists, &mut union, &mut seen, albums);
            }
            GuiGroupAlbums::Failed => union.failed.push(source.label.clone()),
            GuiGroupAlbums::Loading => union.loading = true,
        }
    }
    union
}

/// Append one loaded group's albums to the union, de-duplicated by album id,
/// with the facts and stable identity `group_album_plan` derives from the
/// album-artist rows the App read returned (design D5; add-subsonic-service
/// design D2, D3).
fn extend_music_union<'a>(
    artists: &HashMap<String, String>,
    union: &mut GuiMusicUnion<'a>,
    seen: &mut HashSet<&'a str>,
    albums: &'a [MusicAlbum],
) {
    let (facts, keys) = group_album_plan(artists, albums);
    for ((facts, key), album) in facts.into_iter().zip(keys).zip(albums) {
        if seen.insert(album.id.as_str()) {
            union.albums.push(album);
            union.facts.push(facts);
            union.keys.push(key);
        }
    }
}

/// The union's artist rows in artist sort-name order (design D5): the
/// `sorted_group_album_order` order of the union's facts, grouped into one row
/// per `ArtistKey` at its first occurrence.
fn music_artists(
    app: &App,
    dest: MusicDestination,
    union: &GuiMusicUnion<'_>,
) -> Vec<GuiMusicArtist> {
    let order = sorted_group_album_order(&union.facts);
    let mut artists: Vec<GuiMusicArtist> = Vec::new();
    let mut positions: HashMap<&ArtistKey, usize> = HashMap::new();
    for &index in &order {
        let (Some(facts), Some(album), Some(key)) = (
            union.facts.get(index),
            union.albums.get(index),
            union.keys.get(index),
        ) else {
            continue;
        };
        let (artist, year, name) = facts;
        let position = if let Some(position) = positions.get(key).copied() {
            position
        } else {
            artists.push(GuiMusicArtist {
                artist_key: key.clone(),
                name: artist.clone(),
                sort_letter: sort_letter(artist),
                albums: Vec::new(),
                art: music_artist_row_art(app, dest.service, key),
                media: GuiRowMediaKind::Audio,
            });
            let position = artists.len() - 1;
            positions.insert(key, position);
            position
        };
        artists[position]
            .albums
            .push(music_album(app, dest, album, year, name));
    }
    artists
}

/// One album row of the union, with its cached tracklist when the Service's
/// track cache holds it (design D5; add-subsonic-service design D2, D3). An
/// opened album's fetch fills that cache, and its drain sorts it into disc and
/// track order. The App read answers no track for an album whose list has not
/// landed, and such an album paints no block.
fn music_album(
    app: &App,
    dest: MusicDestination,
    album: &MusicAlbum,
    year: &str,
    name: &str,
) -> GuiMusicAlbum {
    let tracks = app.music_album_tracks(&album_key(dest, &album.id));
    let landed = (!tracks.is_empty()).then_some(tracks.as_slice());
    GuiMusicAlbum {
        album: album.clone(),
        album_id: album.id.clone(),
        name: name.to_string(),
        year: year.to_string(),
        total: landed.map(track_total),
        tracks: landed.map(gui_music_tracks),
    }
}

/// The identity one album row's Service cache is read by: the destination's
/// Service and the album's own id (add-subsonic-service design D3).
fn album_key(dest: MusicDestination, album_id: &str) -> MusicKey {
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
pub(crate) fn music_artist_row_art(app: &App, service: ServiceKind, key: &ArtistKey) -> GuiRowArt {
    match service {
        ServiceKind::Emby => match key {
            ArtistKey::Service(id) => row_art(app, Some(&artist_row_source(id))),
            ArtistKey::Fallback(name) => ArtistNameLookup::item_id(app, name)
                .map_or(GuiRowArt::NoSource, |id| {
                    row_art(app, Some(&artist_row_source(id)))
                }),
        },
        // The Audiobookshelf Service holds books and podcasts, never Music, so
        // it names no artist row with art. Subsonic artist row art arrives
        // with its `ImageSource` in task 9.5.
        ServiceKind::Audiobookshelf | ServiceKind::Subsonic => GuiRowArt::NoSource,
    }
}

/// The picked album id under the selection (gui-collection-dropdown design
/// D11): one checked group's kept pick while the union holds it; All or
/// several groups' session union pick while the union holds it; else the
/// union's first album in list order. `None` while the union holds no album.
/// The group's pick is read through its borrowed id, so the per-frame Hero
/// clones nothing for the lookup.
fn picked_album_id(
    _app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    set: &GuiCollectionSet,
    artists: &[GuiMusicArtist],
) -> Option<String> {
    let holds = |album_id: &str| {
        artists
            .iter()
            .any(|artist| artist.albums.iter().any(|album| album.album_id == album_id))
    };
    let single_group = match set {
        GuiCollectionSet::Checked(keys) if keys.len() == 1 => keys.first().map(String::as_str),
        _ => None,
    };
    if let Some(group_id) = single_group
        && let Some(pick) = library_group_pick(gui, dest, group_id)
        && holds(pick.as_str())
    {
        return Some(pick.clone());
    }
    if single_group.is_none()
        && let Some(pick) = gui.music_union_picks.get(&dest)
        && holds(pick.as_str())
    {
        return Some(pick.clone());
    }
    artists
        .iter()
        .find_map(|artist| artist.albums.first())
        .map(|album| album.album_id.clone())
}

/// The kept pick of one checked group (design D11): the pick the launch file
/// saves, that the group's album list keeps. The pick map is keyed by the
/// owned id pair, so the lookup scans its few entries against the borrowed id
/// instead of cloning the id for a key.
fn library_group_pick<'a>(
    gui: &'a GuiClientState,
    dest: MusicDestination,
    group_id: &str,
) -> Option<&'a String> {
    gui.library_picks
        .iter()
        .find(|((pick_dest, id), _)| *pick_dest == dest && id == group_id)
        .map(|(_, pick)| pick)
}

/// The Hero's facts for the picked subject (design D5, D13;
/// gui-music-artist-page design D1): the artist page first — when the
/// library's page pick names an `ArtistKey` the union still holds, the subject
/// is that artist's page, built from its union row. Otherwise the subject is
/// the picked album as before, and the header reads the album's union artist.
/// The union test is the one rule that drops the page: a collection change
/// clears no entry, so a dropped artist's page simply stops resolving.
fn music_hero(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    set: &GuiCollectionSet,
    artists: &[GuiMusicArtist],
    collections: &GuiCollections,
) -> Option<GuiMusicHero> {
    if let Some(artist) = gui
        .music_artist_pages
        .get(&dest.lib_idx)
        .and_then(|key| artists.iter().find(|artist| &artist.artist_key == key))
    {
        return Some(GuiMusicHero {
            artist: artist.name.clone(),
            collections: collections.selected_names(),
            album_count: artist.albums.len(),
            artist_tracks: artist_tracks(app, dest, artist),
            subject: GuiMusicHeroSubject::Artist(GuiMusicArtistPage {
                artist_key: artist.artist_key.clone(),
                albums: artist.albums.clone(),
                years: artist_years(artist),
            }),
        });
    }
    let picked = picked_album_id(app, gui, dest, set, artists)?;
    let (artist, album) = artists.iter().find_map(|artist| {
        artist
            .albums
            .iter()
            .find(|album| album.album_id == picked)
            .map(|album| (artist, album))
    })?;
    Some(GuiMusicHero {
        artist: artist.name.clone(),
        collections: collections.selected_names(),
        album_count: artist.albums.len(),
        artist_tracks: artist_tracks(app, dest, artist),
        subject: GuiMusicHeroSubject::Album(album.clone()),
    })
}

/// The picked subject's row key in the artist tree (design D6): the row of the
/// subject the Hero paints, so the list fills exactly the row the Hero shows.
/// `None` while no subject is picked.
fn music_picked_row(hero: Option<&GuiMusicHero>) -> Option<String> {
    match &hero?.subject {
        GuiMusicHeroSubject::Artist(page) => Some(super::music::artist_row_id(&page.artist_key)),
        GuiMusicHeroSubject::Album(album) => Some(super::music::album_row_id(&album.album_id)),
    }
}

/// The album ids of the shown artist page, in the union's order
/// (gui-music-artist-page design D3): the albums whose track loads the
/// `ShowArtist` command and the Music ensure pass start. Empty while no page
/// shows, and empty for a page pick the union no longer holds — the union
/// test is the one rule that drops the page, so its loads drop with it.
pub(in crate::gui_core::gui_library) fn artist_page_album_ids(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
) -> Vec<String> {
    let Some(key) = gui.music_artist_pages.get(&dest.lib_idx) else {
        return Vec::new();
    };
    let set = effective_music_set(app, gui, dest);
    let sources = music_sources(app, dest, set.as_ref());
    let union = music_union(app, gui, dest, &sources);
    let artists = music_artists(app, dest, &union);
    artists
        .iter()
        .find(|artist| &artist.artist_key == key)
        .map(|artist| {
            artist
                .albums
                .iter()
                .map(|album| album.album_id.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// The artist page's year span (gui-music-artist-page design D1): the first
/// and last non-empty release year of the artist's albums in the union's
/// order, `None` when no album names a year.
fn artist_years(artist: &GuiMusicArtist) -> Option<(String, String)> {
    let mut years = artist
        .albums
        .iter()
        .map(|album| album.year.as_str())
        .filter(|year| !year.is_empty());
    let first = years.next()?;
    let last = years.next_back().unwrap_or(first);
    Some((first.to_string(), last.to_string()))
}

/// The picked artist's track count and total time, once every one of its union
/// albums holds a cached tracklist (design D5; add-subsonic-service design D2).
fn artist_tracks(
    app: &App,
    dest: MusicDestination,
    artist: &GuiMusicArtist,
) -> Option<GuiMusicTrackTotal> {
    let mut count = 0;
    let mut secs: i64 = 0;
    for album in &artist.albums {
        let tracks = app.music_album_tracks(&album_key(dest, &album.album_id));
        if tracks.is_empty() {
            return None;
        }
        count += tracks.len();
        secs += tracks.iter().map(duration_secs).sum::<i64>();
    }
    Some(GuiMusicTrackTotal {
        count,
        duration: fmt_duration_short(secs),
    })
}

/// One track's runtime in whole seconds, clamped to the formatter's range.
fn duration_secs(track: &MusicTrack) -> i64 {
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
    match strip_article(name).chars().next() {
        Some(first) if first.is_ascii_alphabetic() => first.to_ascii_uppercase(),
        Some(_) | None => '#',
    }
}
