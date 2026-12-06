//! The Music destination's list acts, resolved to the commands the destination
//! runs today (design D7 of `gui-component-architecture`, task 3.1). The
//! window sends a `GuiListAct` keyed by the list and the row's stable identity,
//! and this module maps it to the command the window's own press, key, and
//! hover paths send today, so no destination behaviour moves into the window.
//!
//! The acts the window runs itself resolve to `None`: the open nodes of a
//! `Toggle` or a parent row's `Activate`, the Expand all and Collapse all
//! presses, and the row menu's position stay window list state (design D11).
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6): its Play, Shuffle, and
//! Enqueue follow the picked subject — the album branch acts on the album, and
//! the artist branch on every album of the page — and its body rows are the
//! tracklist's tracks, which resolve the track commands the list's own track
//! rows resolve.

use super::super::GuiLibraryCommand;
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::{
    GuiCore, GuiLibraryMenuRow, GuiMusicAlbum, GuiMusicArtist, GuiMusicArtistPage, GuiMusicHero,
    GuiMusicHeroSubject, GuiMusicProjection, GuiMusicTrack, MusicDestination,
    artist_rows_in_view_id,
};
use mbv_ui_model::music_grouping::ArtistKey;

use super::neutral::{COLLECTIONS_CHOICE_ID, HERO_ENQUEUE, HERO_PLAY, HERO_SHUFFLE};
use super::{album_row_id, artist_row_id};

/// One row of the Music tree that a list act addresses.
enum MusicListRow<'a> {
    /// A top-level artist row, which picks the artist page.
    Artist(&'a GuiMusicArtist),
    /// An album row, which picks the album.
    Album(&'a GuiMusicAlbum),
    /// A track row under an open album, with the album it belongs to.
    Track {
        track: &'a GuiMusicTrack,
        album: &'a GuiMusicAlbum,
    },
}

/// The command a Music list act runs today (design D7, task 3.1).
///
/// `None` while the act runs no core command: the window owns that half of the
/// act (the open nodes a `Toggle` or a parent row's `Activate` flips, the
/// Expand all and Collapse all presses, the row menu's position), the act names
/// no row of the projected union (a letter heading, or a key a repaint no longer
/// holds), the row offers no such control, or Music does not accept the act
/// at all (`Rename`).
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    dest: MusicDestination,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_music_projection(dest);
    match act {
        GuiListAct::Press(key) => press(dest, &projection, key),
        GuiListAct::Activate(key) => activate(&projection, key),
        GuiListAct::Toggle(key, open) => toggle(&projection, key, *open),
        GuiListAct::Menu(key) => menu(&projection, key),
        GuiListAct::RowAction(key, action) => row_action(&projection, key, *action),
        GuiListAct::Header(act) => header(*act, core.gui.music_open_albums_in_view.clone()),
        GuiListAct::Choose(id, key) => choose(&projection, id, key),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&projection, keys)),
        GuiListAct::OpenRowsInView(keys) => Some(open_rows_in_view(&projection, keys)),
        // Music carries no rename draft, and its rows never reorder.
        GuiListAct::Rename(..) | GuiListAct::Reorder(..) => None,
    }
}

/// The open parent rows the list paints in view (`gui-component-architecture`,
/// the tree carrier): the open album rows' own ids, which the core keeps for
/// the header's Refresh to reload the tracks of. An open artist row names
/// nothing — a refresh reloads an artist's albums through the group refetch it
/// already runs — and a track row, a heading, and a stale key name no album.
fn open_rows_in_view(projection: &GuiMusicProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let album_ids = keys
        .iter()
        .filter_map(|key| list_row(projection, key))
        .filter_map(|row| match row {
            MusicListRow::Album(album) => Some(album.album_id.clone()),
            MusicListRow::Artist(_) | MusicListRow::Track { .. } => None,
        })
        .collect();
    GuiLibraryCommand::MusicOpenInView { album_ids }
}

/// The rows in view the list paints (design D3): the Music scope's report,
/// with each painted artist row's identity — the encoding the row-art fetch
/// matches, which differs from the neutral row key the act carries. The tree's
/// only row art is the artist row's thumb (gui-delineated-rows design D7): a
/// nested album or track row names no thumb, and a heading names no item, so
/// they carry no fetch.
fn rows_in_view(projection: &GuiMusicProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| artist_row(projection, key))
        .map(|artist| artist_rows_in_view_id(&artist.artist_key))
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Music,
        ids,
    }
}

/// The artist row the key names, or `None` for a nested row, a heading, or a
/// key a repaint no longer holds.
fn artist_row<'a>(
    projection: &'a GuiMusicProjection,
    key: &GuiRowKey,
) -> Option<&'a GuiMusicArtist> {
    projection
        .artists
        .iter()
        .find(|artist| artist_row_id(&artist.artist_key) == key.as_str())
}

/// A press picks the row (gui-music-artist-page design D6): an artist row picks
/// the artist page, and an album or track row picks its album — a track's pick
/// is its album.
fn press(
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    match list_row(projection, key)? {
        MusicListRow::Artist(artist) => Some(GuiLibraryCommand::ShowArtist {
            lib_idx: dest.lib_idx,
            artist_key: artist.artist_key.clone(),
        }),
        MusicListRow::Album(album) | MusicListRow::Track { album, .. } => {
            Some(show_detail(&album.album_id))
        }
    }
}

/// The detail command the pick sends.
fn show_detail(item_id: &str) -> GuiLibraryCommand {
    GuiLibraryCommand::ShowDetail {
        item_id: item_id.to_owned(),
    }
}

/// A double-click runs the row's activate path (design D3, D7): a track plays,
/// and a parent row flips its open node, which the window owns — the `Toggle`
/// act carries the state it wants.
fn activate(projection: &GuiMusicProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    match list_row(projection, key)? {
        MusicListRow::Artist(_) | MusicListRow::Album(_) => None,
        MusicListRow::Track { track, .. } => {
            Some(play_track(projection.hero.as_ref(), &track.track_id))
        }
    }
}

/// The list's track activate (gui-music-artist-page design D6): the picked
/// subject decides it. While the Hero shows the artist page, the command is
/// `PlayArtistTrack` over the page's albums in their shown order; otherwise it
/// is the track's own play, the command Enter sends.
fn play_track(hero: Option<&GuiMusicHero>, track_id: &str) -> GuiLibraryCommand {
    let page = hero.and_then(|hero| match &hero.subject {
        GuiMusicHeroSubject::Artist(page) => Some(page),
        GuiMusicHeroSubject::Album(_) => None,
    });
    page.map_or_else(
        || GuiLibraryCommand::Play {
            item_id: track_id.to_owned(),
        },
        |page| GuiLibraryCommand::PlayArtistTrack {
            album_ids: page
                .albums
                .iter()
                .map(|album| album.album_id.clone())
                .collect(),
            track_id: track_id.to_owned(),
        },
    )
}

/// The open control's press: opening an album whose tracklist the projection
/// does not hold asks the core to load it. The window flips the open node
/// itself, so closing a node, opening a loaded album, and opening an artist row
/// send no command.
fn toggle(
    projection: &GuiMusicProjection,
    key: &GuiRowKey,
    open: bool,
) -> Option<GuiLibraryCommand> {
    let MusicListRow::Album(album) = list_row(projection, key)? else {
        return None;
    };
    (open && album.tracks.is_none()).then(|| GuiLibraryCommand::OpenAlbum {
        album_id: album.album_id.clone(),
    })
}

/// The context menu's press: the core builds the row's entries, and the window
/// keeps the position it paints the menu at. A row that names no item — a
/// fallback artist, a letter heading — opens no menu.
fn menu(projection: &GuiMusicProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    row_item_id(&list_row(projection, key)?).map(|item_id| GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Emby(item_id),
    })
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run, and Shuffle runs the row's own
/// menu entry. A track is no collection, so its row offers no Shuffle, and a row
/// that names no item offers none of the three.
fn row_action(
    projection: &GuiMusicProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = list_row(projection, key)?;
    let item_id = row_item_id(&row)?;
    match action {
        GuiRowActionId::Play => Some(GuiLibraryCommand::Play { item_id }),
        GuiRowActionId::Enqueue => Some(GuiLibraryCommand::AddToQueue { item_id }),
        GuiRowActionId::Shuffle => match row {
            MusicListRow::Artist(_) | MusicListRow::Album(_) => Some(GuiLibraryCommand::Shuffle {
                row: GuiLibraryMenuRow::Emby(item_id),
            }),
            MusicListRow::Track { .. } => None,
        },
        // Music offers no delete control on a row.
        GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Refresh reloads the destination in place
/// and the open album rows it names reload their tracks. Music carries no sort
/// control, and Expand all and Collapse all change only the window's open
/// nodes, so they run no core command.
fn header(act: GuiListHeaderAct, open_albums_in_view: Vec<String>) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: open_albums_in_view,
        }),
        GuiListHeaderAct::Sort(_) | GuiListHeaderAct::ExpandAll | GuiListHeaderAct::CollapseAll => {
            None
        }
    }
}

/// A header dropdown's press (design D7): Music's one dropdown is the
/// collection selector, whose All row selects All and whose other rows toggle
/// their collection. A choice id the destination carries no control for runs
/// nothing.
fn choose(
    projection: &GuiMusicProjection,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    (id.as_str() == COLLECTIONS_CHOICE_ID).then(|| projection.collections.pressed(key.as_str()))
}

/// The item a row names for a command (gui-row-hover-actions design D3, D8): a
/// Service artist's own item, an album's id, or a track's id. A fallback artist
/// and a letter heading name none.
fn row_item_id(row: &MusicListRow<'_>) -> Option<String> {
    match row {
        MusicListRow::Artist(artist) => match &artist.artist_key {
            ArtistKey::Service(id) => Some(id.clone()),
            ArtistKey::Fallback(_) => None,
        },
        MusicListRow::Album(album) => Some(album.album_id.clone()),
        MusicListRow::Track { track, .. } => Some(track.track_id.clone()),
    }
}

/// The row a key names in the tree (design D6): the key encodings the
/// projection mints, matched through the same functions. A key the projected
/// union does not hold — a letter heading, or a row a repaint no longer carries
/// — names no row.
fn list_row<'a>(projection: &'a GuiMusicProjection, key: &GuiRowKey) -> Option<MusicListRow<'a>> {
    let key = key.as_str();
    for artist in &projection.artists {
        if artist_row_id(&artist.artist_key) == key {
            return Some(MusicListRow::Artist(artist));
        }
        for album in &artist.albums {
            if album_row_id(&album.album_id) == key {
                return Some(MusicListRow::Album(album));
            }
            if let Some(track_id) = key.strip_prefix("track:")
                && let Some(track) = album
                    .tracks
                    .iter()
                    .flatten()
                    .find(|track| track.track_id == track_id)
            {
                return Some(MusicListRow::Track { track, album });
            }
        }
    }
    None
}

/// The command a Music Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the projection holds no Hero
/// (the Hero's controls paint only while it does), the action id names no
/// control the Hero paints, the menu index names no entry of the picked
/// album's menu, the body act names no track of the picked subject (an album
/// label, a key a repaint no longer holds, or an act the tracklist runs in the
/// window alone), or the act is the favourite toggle, which the Music Hero
/// paints no heart for.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    dest: MusicDestination,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_music_projection(dest);
    let hero = projection.hero.as_ref()?;
    match act {
        GuiHeroAct::Action(id) => hero_action(hero, id),
        GuiHeroAct::MenuEntry(index) => hero_menu_entry(hero, *index),
        // The Music Hero is already at the artist's or album's place, so its
        // title is no link; it paints no favourite heart either, so no press
        // sends one.
        GuiHeroAct::Title | GuiHeroAct::SetFavourite(_) => None,
        GuiHeroAct::Body(act) => body_act(hero, act),
    }
}

/// The More-actions menu's press (design D8): the core rebuilds the action for
/// the picked album at that index — the index the menu reports is the entry's
/// own shared-builder index, never a position in the filtered list the Hero
/// paints. An artist page paints no More actions control, so no press names
/// one.
fn hero_menu_entry(hero: &GuiMusicHero, index: usize) -> Option<GuiLibraryCommand> {
    let album = match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album,
        GuiMusicHeroSubject::Artist(_) => return None,
    };
    Some(GuiLibraryCommand::MenuEntry {
        row: GuiLibraryMenuRow::Emby(album.album_id.clone()),
        index,
    })
}

/// The Hero's action row (design D8, gui-music-artist-page design D6): the
/// album branch acts on the picked album, and the artist branch on every album
/// of the page in the page's order.
fn hero_action(hero: &GuiMusicHero, id: &GuiHeroActionId) -> Option<GuiLibraryCommand> {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album_action(&album.album_id, id.as_str()),
        GuiMusicHeroSubject::Artist(page) => artist_action(page, id.as_str()),
    }
}

/// The album branch's actions: Play, Shuffle, and Enqueue over the album's own
/// stable id.
fn album_action(album_id: &str, id: &str) -> Option<GuiLibraryCommand> {
    match id {
        HERO_PLAY => Some(GuiLibraryCommand::Play {
            item_id: album_id.to_owned(),
        }),
        HERO_SHUFFLE => Some(GuiLibraryCommand::Shuffle {
            row: GuiLibraryMenuRow::Emby(album_id.to_owned()),
        }),
        HERO_ENQUEUE => Some(GuiLibraryCommand::AddToQueue {
            item_id: album_id.to_owned(),
        }),
        _ => None,
    }
}

/// The artist branch's actions: Play, Shuffle, and Enqueue over every album of
/// the page, in the page's order.
fn artist_action(page: &GuiMusicArtistPage, id: &str) -> Option<GuiLibraryCommand> {
    let album_ids = || {
        page.albums
            .iter()
            .map(|album| album.album_id.clone())
            .collect::<Vec<_>>()
    };
    match id {
        HERO_PLAY => Some(GuiLibraryCommand::PlayArtist {
            album_ids: album_ids(),
        }),
        HERO_SHUFFLE => Some(GuiLibraryCommand::ShuffleArtist {
            album_ids: album_ids(),
        }),
        HERO_ENQUEUE => Some(GuiLibraryCommand::AddArtistToQueue {
            album_ids: album_ids(),
        }),
        _ => None,
    }
}

/// The Hero's body acts (design D5): the body is the tracklist's tracks, which
/// resolve the commands the list's own track rows resolve — the double-click
/// and the hover Play play the track under the picked subject, the hover Add
/// appends it, and the right press opens its menu. A press selects nothing in a
/// tracklist, and an album label is no track.
fn body_act(hero: &GuiMusicHero, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Activate(key) => body_play(hero, key),
        GuiListAct::RowAction(key, action) => body_row_action(hero, key, *action),
        GuiListAct::Menu(key) => body_track(hero, key).map(|track_id| GuiLibraryCommand::RowMenu {
            row: GuiLibraryMenuRow::Emby(track_id.to_owned()),
        }),
        // A tracklist keeps no cursor, so a press changes nothing, and the body
        // carries no open control, no rename draft, no header control, no
        // dropdown, and no rows-in-view report of its own.
        GuiListAct::Press(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Header(_)
        | GuiListAct::Choose(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenRowsInView(_) => None,
    }
}

/// The body's play: the track's own command under the picked subject, which
/// the list's track activate sends too.
fn body_play(hero: &GuiMusicHero, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    body_track(hero, key).map(|track_id| play_track(Some(hero), track_id))
}

/// The body's hover controls: Play plays the track, Enqueue appends it, and a
/// track is no collection, so it offers no Shuffle and no Delete.
fn body_row_action(
    hero: &GuiMusicHero,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let track_id = body_track(hero, key)?;
    match action {
        GuiRowActionId::Play => Some(play_track(Some(hero), track_id)),
        GuiRowActionId::Enqueue => Some(GuiLibraryCommand::AddToQueue {
            item_id: track_id.to_owned(),
        }),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The track the Hero's body carries under `key` (design D5): the album
/// branch's tracklist, or the artist page's per-album tracks. An album label
/// and a key the projected tracklists no longer hold name no track.
fn body_track<'a>(hero: &'a GuiMusicHero, key: &GuiRowKey) -> Option<&'a str> {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album
            .tracks
            .iter()
            .flatten()
            .find(|track| track.track_id == key.as_str())
            .map(|track| track.track_id.as_str()),
        GuiMusicHeroSubject::Artist(page) => page
            .albums
            .iter()
            .flat_map(|album| album.tracks.iter().flatten())
            .find(|track| track.track_id == key.as_str())
            .map(|track| track.track_id.as_str()),
    }
}
