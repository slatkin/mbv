//! Find in Library settlement for Music destinations (both Emby and Subsonic).
//!
//! Resolves an Artist, Album, or Track directly against the live
//! `GuiMusicProjection` so single-album artist flattening, album-only shapes,
//! and aggregate member collections all produce the exact painted row key.

use crate::bridge::frame::list::GuiRowKey;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_library::music::{
    GuiMusicArtistPagePick, album_row_id, artist_row_id, in_collection, track_row_id,
};
use crate::gui_core::gui_library::projection::{
    GuiMusicAlbum, GuiMusicArtist, GuiMusicCollection, GuiMusicProjection,
};
use crate::gui_core::gui_library::tabs::MusicDestination;
use mbv_client_core::state::events::LibraryFindTarget;
use mbv_queue::ServiceKind;
use mbv_ui_model::music_grouping::ArtistKey;

use super::{FindStep, PendingFind};

/// Settle a Music target (Emby or Subsonic) against `dest`.
pub(super) fn settle(
    core: &mut GuiCore,
    dest: MusicDestination,
    pending: &mut PendingFind,
) -> FindStep {
    let LibraryFindTarget::Music {
        service,
        lib_idx,
        group_id,
        artist_id,
        artist_name,
        album_id,
        track_id,
    } = pending.target.clone()
    else {
        return FindStep::Failed("Item does not belong to Music".into());
    };
    let member = MusicDestination { service, lib_idx };
    if dest.service == ServiceKind::Filesystem
        && core.gui.filesystem_view_mode(dest)
            == crate::gui_core::gui_library::filesystem_folders::FilesystemViewMode::Folders
    {
        return crate::gui_core::gui_library::filesystem_folders::settle_find(
            core,
            dest,
            member,
            track_id.as_deref(),
        );
    }
    let projection = core.gui_music_projection(dest);

    if let Some(aid) = album_id {
        return settle_album_or_track(
            core,
            &projection,
            &AlbumFindQuery {
                dest,
                member,
                preferred_group: group_id.as_deref(),
                album_id: &aid,
                track_id: track_id.as_deref(),
            },
            pending,
        );
    }
    settle_artist(
        core,
        dest,
        &projection,
        artist_id.as_deref(),
        artist_name.as_deref(),
    )
}

/// The failure a settled miss reports while a collection that could have held
/// the target never landed its albums: the ensure pass starts one collection's
/// fetch per pass and never re-issues a failed one, so a find that waited on
/// such a collection would wait for the life of the session.
const FAILED_COLLECTION: &str = "Could not load this music collection";

/// The failure a miss reports while the destination's own catalog failed to
/// load: no frame retries a failed group listing or a failed library root, so
/// the find settles with it instead of waiting for the life of the session.
const FAILED_LIBRARY: &str = "Could not load this music library";

/// The failure a miss reports for a target no catalog lists.
const MISSING_ALBUM: &str = "Album is no longer in this library";

/// The step a destination whose own catalog has not landed takes (change
/// `expand-global-search-services` row 4.1): a Subsonic folder's `getIndexes`
/// listing and an Emby library's root level are the catalogs a Music
/// projection is built from, and a projection built before one landed holds no
/// collection for the target to sit in — its album rows would make the miss
/// read as terminal while the tree is still empty. A Subsonic listing that
/// failed settles as the library's own failure, because no frame retries it.
fn unlanded_catalog(core: &GuiCore, dest: MusicDestination) -> Option<FindStep> {
    match dest.service {
        ServiceKind::Emby => {
            let absent = core
                .app
                .emby_library_level_facts(dest.lib_idx)
                .is_none_or(|facts| facts.depth == 0);
            (absent || core.app.emby_library_root_loading(dest.lib_idx))
                .then_some(FindStep::Waiting)
        }
        // The Audiobookshelf Service holds books and podcasts, never a Music
        // library, so it has no catalog to wait for. A Filesystem destination's
        // catalog is its folder's group read, exactly as a Subsonic folder's is
        // its `getIndexes` listing (change `add-filesystem-service`, task 8.7).
        ServiceKind::Audiobookshelf => None,
        ServiceKind::Subsonic | ServiceKind::Filesystem => {
            let library = dest.library_ref(&core.app)?;
            if core.app.music_groups_landed(&library) {
                return None;
            }
            Some(if core.app.music_groups_failed(&library) {
                FindStep::Failed(FAILED_LIBRARY.into())
            } else {
                FindStep::Waiting
            })
        }
    }
}

/// The step a projection whose collections have not all landed takes. A
/// collection whose albums are still coming keeps the find waiting:
/// `GuiMusicProjection::loading` is true while any collection's fetch is in
/// flight or has yet to start. A collection that failed never lands, and no
/// pass will fetch another, so it names the failure instead. `None` means every
/// collection landed.
fn unsettled(projection: &GuiMusicProjection) -> Option<FindStep> {
    if projection.loading {
        return Some(FindStep::Waiting);
    }
    projection
        .collection_artists
        .iter()
        .any(|collection| !collection.loaded)
        .then_some(FindStep::Failed(FAILED_COLLECTION.into()))
}

/// The step a target the projection does not hold takes, once every collection
/// landed or failed: the miss is terminal — named as the failed collection when
/// one is what stands between the find and its target, and as the missing item
/// when none is.
fn settled_miss(projection: &GuiMusicProjection, missing: &str) -> FindStep {
    unsettled(projection).unwrap_or_else(|| FindStep::Failed(missing.into()))
}

/// The step an album the projection does not hold takes (change
/// `expand-global-search-services` row 4.1): the destination's own catalog
/// decides first, then the settled collections, then a Subsonic multi-disc
/// track's walk up to the album folder its disc subfolder sits in, and only
/// then the settled miss.
fn album_miss(
    core: &mut GuiCore,
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    query: &AlbumFindQuery<'_>,
    pending: &mut PendingFind,
) -> FindStep {
    if let Some(step) = unlanded_catalog(core, dest) {
        return step;
    }
    // Only a settled catalog can answer the walk: a group whose album list is
    // still loading lists no album for the find to land on, and its folder as
    // the read's `parent` would re-target the find at the group itself.
    if let Some(step) = unsettled(projection) {
        return step;
    }
    if let Some(step) = disc_album_step(core, projection, query, pending) {
        return step;
    }
    // Every collection settled above and none holds the album, so the miss is
    // terminal.
    FindStep::Failed(MISSING_ALBUM.into())
}

/// Re-target a Subsonic multi-disc track's find at the album folder above the
/// disc subfolder its hit names (change `expand-global-search-services` row
/// 4.1): a track's folder is the album that holds it, except on a multi-disc
/// album where one more folder sits in between, so the tree lists the parent
/// and the settle re-runs against it. One walk per request — the read starts
/// once, its answer re-targets the find, and a server that names a folder as
/// its own parent, or as a folder the destination lists a collection under,
/// fails the find instead of spinning it.
fn disc_album_step(
    core: &mut GuiCore,
    projection: &GuiMusicProjection,
    query: &AlbumFindQuery<'_>,
    pending: &mut PendingFind,
) -> Option<FindStep> {
    if query.dest.service != ServiceKind::Subsonic
        || query.track_id.is_none()
        || pending.disc_parent_walked
    {
        return None;
    }
    let album_id = query.album_id;
    let Some(parent) = core.gui.subsonic_folder_parents.get(album_id).cloned() else {
        // The read has not answered yet: start it once and wait for the tick
        // its result lands on, so the walk never holds the core thread.
        if !pending
            .started_loads
            .insert(super::disc_parent_load_key(album_id))
        {
            return Some(FindStep::Waiting);
        }
        return Some(if core.app.spawn_subsonic_directory_parent(album_id) {
            FindStep::Waiting
        } else {
            FindStep::Failed(MISSING_ALBUM.into())
        });
    };
    pending.disc_parent_walked = true;
    let Some(parent) = parent.filter(|parent| parent != album_id) else {
        return Some(FindStep::Failed(MISSING_ALBUM.into()));
    };
    // A single-disc album's folder names its group folder as its parent, which
    // is a collection row and never an album: re-targeting there would settle
    // the find on an id no album holds.
    if projection
        .collection_artists
        .iter()
        .any(|collection| collection.key == parent)
    {
        return Some(FindStep::Failed(MISSING_ALBUM.into()));
    }
    let LibraryFindTarget::Music { album_id, .. } = &mut pending.target else {
        return Some(FindStep::Failed("Item does not belong to Music".into()));
    };
    *album_id = Some(parent);
    Some(settle(core, query.dest, pending))
}

struct AlbumFindQuery<'a> {
    dest: MusicDestination,
    member: MusicDestination,
    preferred_group: Option<&'a str>,
    album_id: &'a str,
    track_id: Option<&'a str>,
}

fn settle_album_or_track(
    core: &mut GuiCore,
    projection: &GuiMusicProjection,
    query: &AlbumFindQuery<'_>,
    pending: &mut PendingFind,
) -> FindStep {
    let dest = query.dest;
    let member = query.member;
    let album_id = query.album_id;
    let track_id = query.track_id;
    let Some((collection, artist, album)) =
        find_album_in_projection(projection, query.preferred_group, album_id)
    else {
        return album_miss(core, dest, projection, query, pending);
    };

    let collection_key = collection.key.clone();
    let flattened = artist.albums.len() == 1;
    let artist_key = artist.artist_key.clone();
    let tracks_landed = album.tracks_landed;
    let has_track = track_id.is_some_and(|tid| {
        album
            .tracks
            .as_ref()
            .is_some_and(|tracks| tracks.iter().any(|track| track.track_id == tid))
    });

    // Install Hero state and sync the open collection immediately so the Hero
    // shows the album without waiting for tracks to arrive.
    core.gui.music_artist_pages.remove(&dest);
    core.gui.music_launch_albums.remove(&dest);
    core.gui
        .music_kept_albums
        .entry(dest)
        .or_default()
        .set(album_id.to_owned());
    if !collection_key.is_empty() {
        core.gui
            .music_open_collections
            .insert(dest, collection_key.clone());
    }
    if let Some(tid) = track_id {
        core.gui
            .music_track_picks
            .insert((dest, album_id.to_owned()), tid.to_owned());
    } else {
        core.gui
            .music_track_picks
            .remove(&(dest, album_id.to_owned()));
    }

    // Ensure album tracks are fetched (for track focus AND Hero tracklist).
    if !tracks_landed && pending.started_loads.insert(format!("album:{album_id}")) {
        crate::gui_core::gui_library::item_actions::load_music_album_tracks(
            &mut core.app,
            member,
            vec![album_id.to_owned()],
        );
    }

    // When finding a specific track, wait while the track fetch is still in flight.
    let album_key = mbv_music_model::MusicKey {
        service: dest.service,
        id: album_id.to_owned(),
    };
    if track_id.is_some() && !tracks_landed && core.app.music_album_tracks_loading(&album_key) {
        return FindStep::Waiting;
    }

    if let Some(tid) = track_id
        && has_track
    {
        let row_key = in_collection(&collection_key, &track_row_id(tid));
        return FindStep::Ready {
            key: GuiRowKey::new(row_key),
            expand: false,
        };
    }

    // Album target (or track absent from loaded album): reveal album (or
    // flattened artist row) and expand it so its tracks show.
    let inner = if flattened {
        artist_row_id(&artist_key)
    } else {
        album_row_id(album_id)
    };
    let row_key = in_collection(&collection_key, &inner);
    FindStep::Ready {
        key: GuiRowKey::new(row_key),
        expand: true,
    }
}

fn settle_artist(
    core: &mut GuiCore,
    dest: MusicDestination,
    projection: &GuiMusicProjection,
    artist_id: Option<&str>,
    artist_name: Option<&str>,
) -> FindStep {
    let found = find_artist_in_projection(projection, artist_id, artist_name);
    let Some((collection_key, artist_key)) = found else {
        return unlanded_catalog(core, dest)
            .unwrap_or_else(|| settled_miss(projection, "Artist is no longer in this library"));
    };

    core.gui
        .music_artist_pages
        .entry(dest)
        .or_default()
        .set(GuiMusicArtistPagePick {
            collection: collection_key.clone(),
            artist_key: artist_key.clone(),
        });
    if !collection_key.is_empty() {
        core.gui
            .music_open_collections
            .insert(dest, collection_key.clone());
    }
    let row_key = in_collection(&collection_key, &artist_row_id(&artist_key));
    FindStep::Ready {
        key: GuiRowKey::new(row_key),
        expand: true,
    }
}

fn find_album_in_projection<'a>(
    projection: &'a GuiMusicProjection,
    preferred_group: Option<&str>,
    album_id: &str,
) -> Option<(
    &'a GuiMusicCollection,
    &'a GuiMusicArtist,
    &'a GuiMusicAlbum,
)> {
    let find_in = |collection: &'a GuiMusicCollection| {
        collection.artists.iter().find_map(|artist| {
            artist
                .albums
                .iter()
                .find(|album| album.album_id == album_id)
                .map(|album| (collection, artist, album))
        })
    };
    if let Some(group) = preferred_group
        && let Some(collection) = projection
            .collection_artists
            .iter()
            .find(|collection| collection.key == group)
        && let Some(found) = find_in(collection)
    {
        return Some(found);
    }
    projection.collection_artists.iter().find_map(find_in)
}

fn find_artist_in_projection(
    projection: &GuiMusicProjection,
    artist_id: Option<&str>,
    artist_name: Option<&str>,
) -> Option<(String, ArtistKey)> {
    if let Some(id) = artist_id {
        let wanted = ArtistKey::Service(id.to_owned());
        if let Some(found) = projection.collection_artists.iter().find_map(|collection| {
            collection
                .artists
                .iter()
                .find(|artist| artist.artist_key == wanted)
                .map(|artist| (collection.key.clone(), artist.artist_key.clone()))
        }) {
            return Some(found);
        }
    }
    let name = artist_name?;
    projection.collection_artists.iter().find_map(|collection| {
        collection
            .artists
            .iter()
            .find(|artist| artist.name.eq_ignore_ascii_case(name))
            .map(|artist| (collection.key.clone(), artist.artist_key.clone()))
    })
}
