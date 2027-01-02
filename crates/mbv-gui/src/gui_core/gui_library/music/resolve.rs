//! The Music destination's list acts, resolved to the commands the destination
//! runs today (design D7 of `gui-component-architecture`, task 3.1). The
//! window sends a `GuiListAct` keyed by the list and the row's stable identity,
//! and this module maps it to the command the window's own press, key, and
//! hover paths send today, so no destination behaviour moves into the window.
//!
//! The acts the window runs itself resolve to `None`: the open nodes of a
//! `Toggle` or a parent row's `Activate`, and the row menu's position stay
//! window list state (design D11).
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6): its Play, Shuffle, and
//! Enqueue follow the picked subject — the album branch acts on the album, and
//! the artist branch on every album of the page — and its body rows are the
//! tracklist's tracks, which resolve the track commands the list's own track
//! rows resolve.

use super::super::GuiLibraryCommand;
use super::super::artwork::{filesystem_cover_rows_in_view_id, subsonic_cover_rows_in_view_id};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::gui_library::command::{GuiGroup, group_command};
use crate::gui_core::{
    GuiCore, GuiLibraryMenuRow, GuiMusicAlbum, GuiMusicArtist, GuiMusicArtistPage,
    GuiMusicCollection, GuiMusicHero, GuiMusicHeroSubject, GuiMusicProjection, GuiMusicTrack,
    MusicDestination, MusicRowTarget, artist_rows_in_view_id,
};

use super::neutral::{HERO_ENQUEUE, HERO_PLAY, HERO_SHUFFLE};
use super::{
    GuiMusicArtistPagePick, album_row_id, artist_row_id, collection_of_row_key, row_in_collection,
};
use mbv_ui_msg::QueueInsertAt;

/// One row of the Music tree that a list act addresses.
enum MusicListRow<'a> {
    /// An artist row of one collection, which picks that collection's page.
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
/// act (the open nodes a `Toggle` or a parent row's `Activate` flips, the row
/// menu's position), the act names no row of the projection (a letter
/// heading, or a key a repaint no longer
/// holds), the row offers no such control, or Music does not accept the act
/// at all (`Rename`).
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    dest: MusicDestination,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match dest.service {
        mbv_music_model::MusicService::Filesystem => {
            if let GuiListAct::Choose(id, key) = act
                && id.as_str() == super::super::filesystem_folders::VIEW_CHOICE_ID
            {
                if let Some(mode) =
                    super::super::filesystem_folders::parse_view_choice(key.as_str())
                {
                    core.gui.set_filesystem_view_mode(dest, mode);
                }
                return None;
            }
            if core.gui.filesystem_folders_shown(dest) {
                return super::super::filesystem_folders::resolve(core, dest, act);
            }
        }
        mbv_music_model::MusicService::Emby | mbv_music_model::MusicService::Subsonic => {}
    }
    let projection = core.gui_music_projection(dest);
    match act {
        GuiListAct::OpenCollection(key) => open_collection(core, dest, key.as_ref()),
        GuiListAct::Press(key) => press(dest, &projection, key),
        GuiListAct::Activate(key) => activate(dest, &projection, key),
        GuiListAct::Toggle(key, open) => toggle(dest, &projection, key, *open),
        GuiListAct::Menu(key) => menu(core, dest, &projection, key),
        GuiListAct::RowAction(key, action) => match collection_row_of(key.as_str()) {
            Some(collection) => collection_action(dest, &projection, collection, *action),
            None => row_action(dest, &projection, key, *action),
        },
        GuiListAct::Header(act) => header(*act, core.gui.music_open_albums_in_view.clone()),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(core, dest, &projection, keys)),
        GuiListAct::OpenRowsInView(keys) => Some(open_rows_in_view(&projection, keys)),
        // Music paints a tree, which offers no List layout (design D7), so its
        // layout switch's act names no list. It carries no header choice either
        // (change `tree-accordion-library-roots` design D8), so no `Choose` act
        // resolves; it also carries no rename draft, and its rows never reorder.
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Choose(..)
        | GuiListAct::Layout(_)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The open parent rows the list paints in view (`gui-component-architecture`,
/// the tree carrier): the open album rows' own ids, which the core keeps for
/// the header's Refresh to reload the tracks of. An open one-album artist row
/// names its album, because the tree flattens that artist into it and paints no
/// album row (design D9). A multi-album artist row names nothing — a refresh
/// reloads an artist's albums through the group refetch it already runs — and a
/// track row, a heading, and a stale key name no album.
fn open_rows_in_view(projection: &GuiMusicProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let album_ids = keys
        .iter()
        .filter_map(|key| list_row(projection, key))
        .filter_map(|row| match row {
            MusicListRow::Album(album) => Some(album.album_id.clone()),
            MusicListRow::Artist(artist) => match artist.albums.as_slice() {
                [album] => Some(album.album_id.clone()),
                _ => None,
            },
            MusicListRow::Track { .. } => None,
        })
        .collect();
    GuiLibraryCommand::MusicOpenInView { album_ids }
}

/// The rows in view the list paints (design D3): the Music scope's report,
/// with each painted artist row's identity — the encoding the row-art fetch
/// matches, which differs from the neutral row key the act carries. A track row
/// names no thumb, and a heading names no item, so they carry no fetch. A
/// Filesystem album row names its own album, so the cover its row paints fetches
/// while it is in view (change `add-filesystem-service`, design D4).
fn rows_in_view(
    core: &GuiCore,
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    keys: &[GuiRowKey],
) -> GuiLibraryCommand {
    let subsonic_library_id = match dest.service {
        mbv_music_model::MusicService::Subsonic => {
            dest.library_ref(core.app()).map(|lib| lib.library_id)
        }
        mbv_music_model::MusicService::Emby | mbv_music_model::MusicService::Filesystem => None,
    };
    let mut ids: Vec<String> = keys
        .iter()
        .filter_map(|key| artist_row(projection, key))
        .filter_map(|artist| match subsonic_library_id.as_deref() {
            Some(library_id) => artist
                .albums
                .iter()
                .find_map(|album| album.album.cover_id.as_deref().filter(|id| !id.is_empty()))
                .map(|cover_id| subsonic_cover_rows_in_view_id(library_id, cover_id)),
            None => Some(artist_rows_in_view_id(&artist.artist_key)),
        })
        .collect();
    match dest.service {
        mbv_music_model::MusicService::Filesystem => {
            ids.extend(
                keys.iter()
                    .filter_map(|key| list_row(projection, key))
                    .filter_map(|row| match row {
                        MusicListRow::Album(album) => Some(album.album_id.clone()),
                        MusicListRow::Artist(artist) => match artist.albums.as_slice() {
                            [album] => Some(album.album_id.clone()),
                            _ => None,
                        },
                        MusicListRow::Track { .. } => None,
                    })
                    .map(|album| filesystem_cover_rows_in_view_id(&album)),
            );
        }
        mbv_music_model::MusicService::Emby | mbv_music_model::MusicService::Subsonic => {}
    }
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Music,
        ids,
    }
}

/// The artist row the key names, inside the collection the key carries (change
/// `tree-accordion-library-roots` design D5), or `None` for a nested row, a
/// heading, a collection row, or a key a repaint no longer holds.
fn artist_row<'a>(
    projection: &'a GuiMusicProjection,
    key: &GuiRowKey,
) -> Option<&'a GuiMusicArtist> {
    let (collection, artist_id) = row_in_collection(key.as_str());
    collection_of(projection, collection)?
        .artists
        .iter()
        .find(|artist| artist_row_id(&artist.artist_key) == artist_id)
}

/// The open-collection report (change `tree-accordion-library-roots` design
/// D10): the tree sends it when a write changes which collection row is open, so
/// the core keeps the collection and asks a failed one again (design D6). The
/// report runs no projection command — the open state is the window's, and the
/// act names no row to pick — so nothing the list shows changes with it.
fn open_collection(
    core: &mut GuiCore,
    dest: MusicDestination,
    key: Option<&GuiRowKey>,
) -> Option<GuiLibraryCommand> {
    let collection = key.and_then(|key| collection_of_row_key(key.as_str()));
    super::super::store::open_music_collection(&mut core.app, &mut core.gui, dest, collection);
    None
}

/// A press picks the row (gui-music-artist-page design D6): an artist row picks
/// the artist page inside its own collection (change
/// `tree-accordion-library-roots` design D5), an album row picks its album, and
/// a track leaf picks that track inside its album. A collection row picks
/// nothing: it opens its artist tree and leaves the Hero alone.
fn press(
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    match list_row(projection, key)? {
        MusicListRow::Artist(artist) => Some(GuiLibraryCommand::ShowArtist {
            dest,
            pick: GuiMusicArtistPagePick {
                collection: row_in_collection(key.as_str()).0.to_owned(),
                artist_key: artist.artist_key.clone(),
            },
        }),
        MusicListRow::Album(album) => Some(show_album(dest, &album.album_id)),
        MusicListRow::Track { album, track } => Some(GuiLibraryCommand::ShowTrack {
            dest,
            album_id: album.album_id.clone(),
            track_id: track.track_id.clone(),
        }),
    }
}

/// The album pick the press sends: the destination names the Service whose
/// store holds the album, so a Subsonic album's pick never goes through the
/// Emby item lookup.
fn show_album(dest: MusicDestination, album_id: &str) -> GuiLibraryCommand {
    GuiLibraryCommand::ShowAlbum {
        dest,
        album_id: album_id.to_owned(),
    }
}

/// A double-click runs the row's activate path (design D3, D7): a track plays,
/// and a parent row flips its open node, which the window owns — the `Toggle`
/// act carries the state it wants.
fn activate(
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    match list_row(projection, key)? {
        MusicListRow::Artist(_) | MusicListRow::Album(_) => None,
        MusicListRow::Track { track, album } => {
            Some(play_track(dest, projection.hero.as_ref(), album, track))
        }
    }
}

/// The list's track activate (gui-music-artist-page design D6): the picked
/// subject decides it. While the Hero shows the artist page, the command is
/// `PlayArtistTrack` over the page's albums in their shown order; otherwise it
/// is the track's own play, which the row's own destination names
/// (add-subsonic-service design D3).
fn play_track(
    dest: MusicDestination,
    hero: Option<&GuiMusicHero>,
    album: &GuiMusicAlbum,
    track: &GuiMusicTrack,
) -> GuiLibraryCommand {
    let page = hero.and_then(|hero| match &hero.subject {
        GuiMusicHeroSubject::Artist(page) => Some(page),
        GuiMusicHeroSubject::Album(_) => None,
    });
    page.map_or_else(
        || play_music_row(dest, album, track),
        |page| GuiLibraryCommand::PlayArtistTrack {
            dest,
            album_ids: page
                .albums
                .iter()
                .map(|album| album.album_id.clone())
                .collect(),
            track_id: track.track_id.clone(),
        },
    )
}

/// A Music row's own play (design D3, D12): the album the row is, or the track
/// of its album, inside the destination that painted the row.
fn play_music_row(
    dest: MusicDestination,
    album: &GuiMusicAlbum,
    track: &GuiMusicTrack,
) -> GuiLibraryCommand {
    GuiLibraryCommand::PlayMusic {
        dest,
        target: MusicRowTarget::Track {
            album_id: album.album_id.clone(),
            track_id: track.track_id.clone(),
        },
    }
}

/// The open control's press: opening an album whose tracklist the projection
/// does not hold asks the core to load it. The window flips the open node
/// itself, so closing a node, opening a loaded album, and opening a multi-album
/// artist row send no command. A one-album artist's row stands for that album
/// (design D9), so opening it loads the album's tracks the way the album row the
/// tree no longer paints did.
fn toggle(
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    key: &GuiRowKey,
    open: bool,
) -> Option<GuiLibraryCommand> {
    let album = match list_row(projection, key)? {
        MusicListRow::Album(album) => album,
        MusicListRow::Artist(artist) => match artist.albums.as_slice() {
            [album] => album,
            _ => return None,
        },
        MusicListRow::Track { .. } => return None,
    };
    (open && album.tracks.is_none()).then(|| GuiLibraryCommand::OpenAlbum {
        dest,
        album_id: album.album_id.clone(),
    })
}

/// The context menu's press: the core builds the row's entries, and the window
/// keeps the position it paints the menu at. A letter heading, and an artist row
/// whose collection holds no album, names no Music target and opens no menu.
/// A Filesystem Grouped-view collection row opens the folder's own menu (change
/// `filesystem-item-rename-delete`, task 4.2, design D4 item 3).
fn menu(
    core: &GuiCore,
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    if dest.service == mbv_music_model::MusicService::Filesystem
        && let Some(collection_key) = collection_row_of(key.as_str())
    {
        return filesystem_collection_menu(core, dest, collection_key);
    }
    music_row_target(&list_row(projection, key)?)
        .map(|target| GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Music { dest, target }))
}

/// The menu command a Filesystem Grouped-view collection row opens (change
/// `filesystem-item-rename-delete`, task 4.2, design D4 item 3): the member
/// folder whose library root contains `collection_key` — an absolute path —
/// names the row, so the eligibility gate decides whether Rename and Delete
/// appear. An aggregated collection key equals its member's library root, so
/// the gate refuses it and the menu offers playback alone; a non-aggregated
/// group sub-folder lies strictly inside the root, so Rename and Delete
/// appear.
fn filesystem_collection_menu(
    core: &GuiCore,
    dest: MusicDestination,
    collection_key: &str,
) -> Option<GuiLibraryCommand> {
    let app = core.app();
    let member = super::super::aggregate::music_members(app, dest)
        .into_iter()
        .find(|member| {
            member.library_ref(app).is_some_and(|library| {
                std::path::Path::new(collection_key)
                    .starts_with(std::path::Path::new(&library.library_id))
            })
        })?;
    Some(GuiLibraryCommand::row_menu(
        GuiLibraryMenuRow::FilesystemFolder {
            dest,
            member_idx: member.lib_idx,
            dir: collection_key.to_owned(),
            track_id: None,
        },
    ))
}

/// The Music target a row names (add-subsonic-service design D3): an album, a
/// track of one, or the albums an artist row groups. A letter heading, and an
/// artist row whose collection holds no album, names no target, so the row
/// offers no
/// menu, play, enqueue, or shuffle.
fn music_row_target(row: &MusicListRow<'_>) -> Option<MusicRowTarget> {
    match row {
        MusicListRow::Album(album) => Some(MusicRowTarget::Album(album.album_id.clone())),
        MusicListRow::Track { track, album } => Some(MusicRowTarget::Track {
            album_id: album.album_id.clone(),
            track_id: track.track_id.clone(),
        }),
        MusicListRow::Artist(artist) => {
            let album_ids: Vec<String> = artist
                .albums
                .iter()
                .map(|album| album.album_id.clone())
                .collect();
            (!album_ids.is_empty()).then_some(MusicRowTarget::Artist(album_ids))
        }
    }
}

/// The collection `key` names when `key` is the collection row itself, not a
/// row inside it: [`row_in_collection`] reads no inner row off the key — it
/// answers the key as its own row id in the empty collection — so the
/// collection is the key without its `collection:` prefix. A key that reads
/// back an inner row names no collection row.
fn collection_row_of(key: &str) -> Option<&str> {
    let (collection, row_id) = row_in_collection(key);
    if !collection.is_empty() || row_id != key {
        return None;
    }
    collection_of_row_key(key)
}

/// The Play or Enqueue intent over `target`, `None` for another control.
fn play_or_enqueue(
    dest: MusicDestination,
    target: MusicRowTarget,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    match action {
        GuiRowActionId::Play => Some(GuiLibraryCommand::PlayMusic { dest, target }),
        GuiRowActionId::Enqueue => Some(GuiLibraryCommand::EnqueueMusic {
            dest,
            target,
            at: QueueInsertAt::Tail,
        }),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// A collection row's hover control. An Emby collection is a folder, so it
/// plays whether or not its albums have landed; a Subsonic collection plays
/// the albums it lists.
fn collection_action(
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    collection_key: &str,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    match dest.service {
        mbv_music_model::MusicService::Emby => {
            return group_command(
                GuiGroup::Folders {
                    lib_idx: dest.lib_idx,
                    ids: vec![collection_key.to_owned()],
                },
                action,
            );
        }
        mbv_music_model::MusicService::Subsonic | mbv_music_model::MusicService::Filesystem => {}
    }
    let album_ids: Vec<String> = collection_of(projection, collection_key)?
        .artists
        .iter()
        .flat_map(|artist| &artist.albums)
        .map(|album| album.album_id.clone())
        .collect();
    if album_ids.is_empty() {
        return None;
    }
    let target = MusicRowTarget::Artist(album_ids.clone());
    match action {
        GuiRowActionId::Play | GuiRowActionId::Enqueue => play_or_enqueue(dest, target, action),
        GuiRowActionId::Shuffle => Some(GuiLibraryCommand::ShuffleArtist { dest, album_ids }),
        GuiRowActionId::Delete => None,
    }
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the Music seam's own intents over the row's target, and Shuffle
/// runs the row's own menu entry. A track is no collection, so its row offers
/// no Shuffle, and a row that names no Music target offers none of the three.
fn row_action(
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = list_row(projection, key)?;
    let target = music_row_target(&row)?;
    match action {
        GuiRowActionId::Play | GuiRowActionId::Enqueue => play_or_enqueue(dest, target, action),
        GuiRowActionId::Shuffle => match target {
            MusicRowTarget::Album(_) | MusicRowTarget::Artist(_) => {
                Some(GuiLibraryCommand::Shuffle {
                    row: GuiLibraryMenuRow::Music { dest, target },
                })
            }
            MusicRowTarget::Track { .. } => None,
        },
        // Music offers no delete control on a row.
        GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Refresh reloads the destination in place
/// and the open album rows it names reload their tracks. Music carries no sort
/// control, so it runs no core command.
fn header(act: GuiListHeaderAct, open_albums_in_view: Vec<String>) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: open_albums_in_view,
        }),
        GuiListHeaderAct::Sort(_) => None,
    }
}

/// The row a key names in the tree (design D6; change
/// `tree-accordion-library-roots` design D5): the collection the key's prefix
/// carries, and inside it the key encodings the projection mints, matched
/// through the same functions. A key the projection does not hold — a letter
/// heading, a collection row, or a row a repaint no longer carries — names no
/// row.
fn list_row<'a>(projection: &'a GuiMusicProjection, key: &GuiRowKey) -> Option<MusicListRow<'a>> {
    let (collection_key, row_id) = row_in_collection(key.as_str());
    for artist in &collection_of(projection, collection_key)?.artists {
        if artist_row_id(&artist.artist_key) == row_id {
            return Some(MusicListRow::Artist(artist));
        }
        for album in &artist.albums {
            if album_row_id(&album.album_id) == row_id {
                return Some(MusicListRow::Album(album));
            }
            if let Some(track_id) = row_id.strip_prefix("track:")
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

/// The collection `collection_key` names (change `tree-accordion-library-roots`
/// design D5): the destination's collection with that key, or `None` when it
/// holds none — a key minted before the collection left the catalog, and a
/// collection row's own key, which is no collection's row key. A destination
/// with no collection rows keys its one list by the empty key, so its plain row
/// keys read here too.
fn collection_of<'a>(
    projection: &'a GuiMusicProjection,
    collection_key: &str,
) -> Option<&'a GuiMusicCollection> {
    projection
        .collection_artists
        .iter()
        .find(|collection| collection.key == collection_key)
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
    if core.gui.filesystem_folders_shown(dest) {
        return super::super::filesystem_folders::resolve_hero(core, dest, act);
    }
    let projection = core.gui_music_projection(dest);
    let hero = projection.hero.as_ref()?;
    match act {
        GuiHeroAct::Action(id) => hero_action(dest, hero, id),
        GuiHeroAct::MenuEntry(index) => hero_menu_entry(dest, hero, *index),
        // The Music Hero is already at the artist's or album's place, so its
        // title is no link; it paints no favourite heart either, so no press
        // sends one.
        GuiHeroAct::Title | GuiHeroAct::SetFavourite(_) => None,
        GuiHeroAct::Body(act, ..) => body_act(dest, hero, act),
    }
}

/// The More-actions menu's press (design D8): the core rebuilds the action for
/// the picked album at that index — the index the menu reports is the entry's
/// own shared-builder index, never a position in the filtered list the Hero
/// paints. An artist page paints no More actions control, so no press names
/// one.
fn hero_menu_entry(
    dest: MusicDestination,
    hero: &GuiMusicHero,
    index: usize,
) -> Option<GuiLibraryCommand> {
    let album = match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album,
        GuiMusicHeroSubject::Artist(_) => return None,
    };
    Some(GuiLibraryCommand::HeroMenuEntry {
        row: GuiLibraryMenuRow::Music {
            dest,
            target: MusicRowTarget::Album(album.album_id.clone()),
        },
        index,
    })
}

/// The Hero's action row (design D8, gui-music-artist-page design D6): the
/// album branch acts on the picked album, and the artist branch on every album
/// of the page in the page's order.
fn hero_action(
    dest: MusicDestination,
    hero: &GuiMusicHero,
    id: &GuiHeroActionId,
) -> Option<GuiLibraryCommand> {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album_action(dest, &album.album_id, id.as_str()),
        GuiMusicHeroSubject::Artist(page) => artist_action(dest, page, id.as_str()),
    }
}

/// The album branch's actions: Play, Shuffle, and Enqueue over the album's own
/// stable id, inside the destination that paints the Hero.
fn album_action(dest: MusicDestination, album_id: &str, id: &str) -> Option<GuiLibraryCommand> {
    let target = || MusicRowTarget::Album(album_id.to_owned());
    match id {
        HERO_PLAY => Some(GuiLibraryCommand::PlayMusic {
            dest,
            target: target(),
        }),
        HERO_SHUFFLE => Some(GuiLibraryCommand::Shuffle {
            row: GuiLibraryMenuRow::Music {
                dest,
                target: target(),
            },
        }),
        HERO_ENQUEUE => Some(GuiLibraryCommand::EnqueueMusic {
            dest,
            target: target(),
            at: QueueInsertAt::Tail,
        }),
        _ => None,
    }
}

/// The artist branch's actions: Play, Shuffle, and Enqueue over every album of
/// the page, in the page's order.
fn artist_action(
    dest: MusicDestination,
    page: &GuiMusicArtistPage,
    id: &str,
) -> Option<GuiLibraryCommand> {
    let album_ids = || {
        page.albums
            .iter()
            .map(|album| album.album_id.clone())
            .collect::<Vec<_>>()
    };
    match id {
        HERO_PLAY => Some(GuiLibraryCommand::PlayArtist {
            dest,
            album_ids: album_ids(),
        }),
        HERO_SHUFFLE => Some(GuiLibraryCommand::ShuffleArtist {
            dest,
            album_ids: album_ids(),
        }),
        HERO_ENQUEUE => Some(GuiLibraryCommand::AddArtistToQueue {
            dest,
            album_ids: album_ids(),
            at: QueueInsertAt::Tail,
        }),
        _ => None,
    }
}

/// The Hero's body acts (design D5): the body is the tracklist's tracks, which
/// resolve the commands the list's own track rows resolve — the double-click
/// and the hover Play play the track under the picked subject, the hover Add
/// appends it, and the right press opens its menu. A press selects nothing in a
/// tracklist, and an album label is no track.
fn body_act(
    dest: MusicDestination,
    hero: &GuiMusicHero,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Activate(key) => body_play(dest, hero, key),
        GuiListAct::RowAction(key, action) => body_row_action(dest, hero, key, *action),
        GuiListAct::Menu(key) => {
            let (album, track) = body_track(hero, key)?;
            Some(GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Music {
                dest,
                target: MusicRowTarget::Track {
                    album_id: album.album_id.clone(),
                    track_id: track.track_id.clone(),
                },
            }))
        }
        // A tracklist keeps no cursor, so a press changes nothing, and the body
        // carries no open control, no rename draft, no header control, no
        // dropdown, no List layout, and no rows-in-view report of its own.
        GuiListAct::Press(..)
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        | GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Header(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Choose(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::OpenCollection(_)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The body's play: the track's own command under the picked subject, which
/// the list's track activate sends too.
fn body_play(
    dest: MusicDestination,
    hero: &GuiMusicHero,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    body_track(hero, key).map(|(album, track)| play_track(dest, Some(hero), album, track))
}

/// The body's hover controls: Play plays the track, Enqueue appends it, and a
/// track is no collection, so it offers no Shuffle and no Delete.
fn body_row_action(
    dest: MusicDestination,
    hero: &GuiMusicHero,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let (album, track) = body_track(hero, key)?;
    match action {
        GuiRowActionId::Play => Some(play_track(dest, Some(hero), album, track)),
        GuiRowActionId::Enqueue => Some(GuiLibraryCommand::EnqueueMusic {
            dest,
            target: MusicRowTarget::Track {
                album_id: album.album_id.clone(),
                track_id: track.track_id.clone(),
            },
            at: QueueInsertAt::Tail,
        }),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The track the Hero's body carries under `key`, with its album (design D5):
/// the album branch's tracklist, or the artist page's per-album tracks. An
/// album label and a key the projected tracklists no longer hold name no
/// track.
fn body_track<'a>(
    hero: &'a GuiMusicHero,
    key: &GuiRowKey,
) -> Option<(&'a GuiMusicAlbum, &'a GuiMusicTrack)> {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album
            .tracks
            .iter()
            .flatten()
            .find(|track| track.track_id == key.as_str())
            .map(|track| (album, track)),
        GuiMusicHeroSubject::Artist(page) => page.albums.iter().find_map(|album| {
            album
                .tracks
                .iter()
                .flatten()
                .find(|track| track.track_id == key.as_str())
                .map(|track| (album, track))
        }),
    }
}

#[cfg(test)]
mod tests;
