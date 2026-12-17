//! The Music Hero's facts and the subject a Music list or Hero act names (design
//! D5, D11, D13; gui-music-artist-page design D1; change
//! `tree-accordion-library-roots` design D5, D9): the one pick rule over the
//! per-collection artist lists — the artist page first, then the destination's
//! kept album — the Hero's subject from it, the row key the list fills, and the
//! neighbour art the pick warms. The lists themselves are [`super`]'s.

use mbv_client_core::App;
use mbv_ui_model::library_hero::producers::music_album_source;
use mbv_ui_model::ui_util::fmt_duration_short;

use super::super::music::GuiMusicArtistPagePick;
use super::super::pick::Pick;
use super::super::tabs::MusicDestination;
use super::{GuiMusicAlbum, GuiMusicArtist, GuiMusicArtistPage, GuiMusicCollection};
use super::{GuiMusicHero, GuiMusicHeroSubject, GuiMusicProjection, GuiMusicTrackTotal};
use super::{album_key, duration_secs};
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_music_model::MusicAlbum;

/// Warm the Hero artwork of the album leaves neighbouring the picked one in
/// the painted tree order (collections in order, each collection's artists and
/// their albums in order): the TUI's grouped-Music neighbour window over the
/// GUI's own projection, through the shared navigation-idle gate. The pick's own
/// art is the frame's fetch, so the picked album is never warmed here.
pub(super) fn warm_music_hero_neighbours(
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
        .collection_artists
        .iter()
        .flat_map(|collection| &collection.artists)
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
    super::super::artwork::warm_hero_neighbours(app, &ids, picked_index, |_app, album_id| {
        albums
            .iter()
            .copied()
            .find(|album| album.id == album_id)
            .and_then(|album| music_album_source(album, dest.service))
    });
}

/// The Hero's facts for the picked subject (design D5, D13;
/// gui-music-artist-page design D1; change `tree-accordion-library-roots`
/// design D5, D9): the artist page first — when the library's page pick names
/// an artist the picked collection still lists, the subject is that artist's
/// page, built from that collection's row for it, so one artist's page under
/// Jazz holds Jazz's albums alone. Otherwise the subject is the destination's
/// kept album, and the header reads the album's own artist. Each pick is read
/// through [`Pick::resolve`] against these collections — the one rule that
/// drops a pick — so a collection change clears no entry and a dropped
/// artist's page or lost album simply stops resolving.
pub(super) fn music_hero(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    collections: &[GuiMusicCollection],
) -> Option<GuiMusicHero> {
    if let Some((collection, artist)) = gui
        .music_artist_pages
        .get(&dest)
        .and_then(|pick| listed_artist(collections, pick))
    {
        return Some(GuiMusicHero {
            artist: artist.name.clone(),
            album_count: artist.albums.len(),
            artist_tracks: artist_tracks(app, dest, artist),
            subject: GuiMusicHeroSubject::Artist(GuiMusicArtistPage {
                collection: collection.key.clone(),
                artist_key: artist.artist_key.clone(),
                albums: artist.albums.clone(),
                years: artist_years(artist),
            }),
        });
    }
    let picked = kept_album_id(gui, dest, collections)?;
    let (artist, album) = find_album(collections, &picked)?;
    Some(GuiMusicHero {
        artist: artist.name.clone(),
        album_count: artist.albums.len(),
        artist_tracks: artist_tracks(app, dest, artist),
        subject: GuiMusicHeroSubject::Album(album.clone()),
    })
}

/// The album the Hero shows (change `tree-accordion-library-roots` design D9):
/// the destination's one kept album while the collections list it, then the
/// first album the launch entry's picks named that a collection still lists, so
/// an older entry whose first album is gone shows the album it named next.
/// There is no fallback: `None` while nothing was picked, so the Hero is hidden
/// (user direction 2026-12-11).
fn kept_album_id(
    gui: &GuiClientState,
    dest: MusicDestination,
    collections: &[GuiMusicCollection],
) -> Option<String> {
    let holds = |album_id: &str| {
        collections.iter().any(|collection| {
            collection
                .artists
                .iter()
                .any(|artist| artist.albums.iter().any(|album| album.album_id == album_id))
        })
    };
    if let Some(kept) = gui
        .music_kept_albums
        .get(&dest)
        .and_then(|pick| pick.resolve(|kept| holds(kept)))
    {
        return Some(kept.clone());
    }
    if let Some(saved) = gui
        .music_launch_albums
        .get(&dest)
        .and_then(|albums| albums.iter().find(|album| holds(album)))
    {
        return Some(saved.clone());
    }
    None
}

/// The picked subject's row key in the artist tree (design D6; change
/// `tree-accordion-library-roots` design D5): the row of the subject the Hero
/// paints inside the collection that holds it — the picked collection for an
/// artist page, and the album's own collection for an album — so the list fills
/// exactly the row the Hero shows. `None` while no subject is picked.
pub(super) fn music_picked_row(
    collections: &[GuiMusicCollection],
    hero: Option<&GuiMusicHero>,
    picked_track: Option<&str>,
) -> Option<String> {
    let hero = hero?;
    let (collection, id) = match &hero.subject {
        GuiMusicHeroSubject::Artist(page) => (
            page.collection.clone(),
            super::super::music::artist_row_id(&page.artist_key),
        ),
        GuiMusicHeroSubject::Album(album) => {
            let found = collection_and_artist_holding(collections, &album.album_id);
            let collection =
                found.map_or_else(String::new, |(collection, _)| collection.key.clone());
            // When a Find in Library landed on a specific track and its track
            // row is painted in the tree, highlight that exact track row.
            let track_painted = picked_track.filter(|tid| {
                album
                    .tracks
                    .as_ref()
                    .is_some_and(|tracks| tracks.iter().any(|track| track.track_id == *tid))
            });
            let id = if let Some(tid) = track_painted {
                super::super::music::track_row_id(tid)
            } else {
                // A one-album artist is flattened in `music/neutral/tree.rs`: its
                // painted row is the artist row, not a separate album row.
                match found {
                    Some((_, artist)) if artist.albums.len() == 1 => {
                        super::super::music::artist_row_id(&artist.artist_key)
                    }
                    _ => super::super::music::album_row_id(&album.album_id),
                }
            };
            (collection, id)
        }
    };
    Some(super::super::music::in_collection(&collection, &id))
}

/// The collection and artist that list `album_id`: an album id is unique inside
/// its Service, so the first match is the album's own.
fn collection_and_artist_holding<'a>(
    collections: &'a [GuiMusicCollection],
    album_id: &str,
) -> Option<(&'a GuiMusicCollection, &'a GuiMusicArtist)> {
    collections.iter().find_map(|collection| {
        collection
            .artists
            .iter()
            .find(|artist| artist.albums.iter().any(|album| album.album_id == album_id))
            .map(|artist| (collection, artist))
    })
}

/// The track a landing armed for the picked album (change
/// `add-subsonic-service`, design D13): the stored track whose album key names
/// the picked subject's album, so a landing on one album never fills a row of
/// another. `None` for an artist page, and for an album no landing named.
pub(super) fn music_picked_track(
    gui: &GuiClientState,
    dest: MusicDestination,
    hero: Option<&GuiMusicHero>,
) -> Option<String> {
    let GuiMusicHeroSubject::Album(album) = &hero?.subject else {
        return None;
    };
    gui.music_track_picks
        .iter()
        .find(|((pick_dest, album_id), _)| *pick_dest == dest && album_id == &album.album_id)
        .map(|(_, track_id)| track_id.clone())
}

/// The artist page a destination's pick names while the collections still list
/// it (design D5; change `tree-accordion-library-roots` design D5): the
/// collection whose artist list painted the row, and the artist's row there.
/// This is the one rule that drops the page — a collection change clears no
/// entry, so a page whose artist left its collection simply stops resolving.
pub(super) fn listed_artist<'a>(
    collections: &'a [GuiMusicCollection],
    pick: &Pick<GuiMusicArtistPagePick>,
) -> Option<(&'a GuiMusicCollection, &'a GuiMusicArtist)> {
    let page = pick.resolve(|page| find_artist(collections, page).is_some())?;
    find_artist(collections, page)
}

/// The collection the pick names, and the artist row it holds (change
/// `tree-accordion-library-roots` design D5): one artist can show under two
/// collections, so the page reads the pick's own collection alone. `None` while
/// no collection of the destination holds the pick's artist.
pub(super) fn find_artist<'a>(
    collections: &'a [GuiMusicCollection],
    pick: &GuiMusicArtistPagePick,
) -> Option<(&'a GuiMusicCollection, &'a GuiMusicArtist)> {
    let collection = collections
        .iter()
        .find(|collection| collection.key == pick.collection)?;
    let artist = collection
        .artists
        .iter()
        .find(|artist| artist.artist_key == pick.artist_key)?;
    Some((collection, artist))
}

/// The album row `album_id` names, with its artist row, across the collections
/// in catalog order: an album id is unique inside its Service, so the first
/// match is the album's own collection.
fn find_album<'a>(
    collections: &'a [GuiMusicCollection],
    album_id: &str,
) -> Option<(&'a GuiMusicArtist, &'a GuiMusicAlbum)> {
    collections.iter().find_map(|collection| {
        collection.artists.iter().find_map(|artist| {
            artist
                .albums
                .iter()
                .find(|album| album.album_id == album_id)
                .map(|album| (artist, album))
        })
    })
}

/// The artist page's year span (gui-music-artist-page design D1): the first
/// and last non-empty release year of the artist's albums in the collection's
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

/// The picked artist's track count and total time, once every one of its
/// collection albums holds a cached tracklist (design D5; add-subsonic-service
/// design D2).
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
