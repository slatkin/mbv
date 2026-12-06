//! The Music listing fetches (add-subsonic-service D2, D6): the group album
//! list of one library, the collection selector's own rows, and one album's
//! tracks, each dispatched on the Service that owns the library. The paged
//! `get_items_sorted` loop that lived in the GUI Library's store
//! (`spawn_group_albums_fetch`, `fetch_all_pages`) runs off the Client core
//! thread here, and its result crosses the Client-only fetch channel as neutral
//! rows under the library that read them. The group level and the album
//! listings are App-owned caches, so they land on the shared library channel.

use crate::app::App;
use crate::app::PAGE_SIZE;
use crate::app::state::library_fetch_events::LibraryFetchEvent;
use crate::app::{LibEvent, MusicEvent};
use mbv_emby::EmbyError;
use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicAlbum, MusicLibraryRef};
use mbv_queue::ServiceKind;
use mbv_subsonic::{SubsonicClient, SubsonicError, SubsonicTrack};

use super::MusicFetchError;

/// Fetch every page of `parent_id`'s listing: the `get_items_sorted` call with
/// the given parent and item-type filter and the name sort, paged until the
/// server's total is reached. The Emby group album fetch and the GUI Library's
/// plain Emby root-list fetch share it.
///
/// # Errors
///
/// The error of the `get_items_sorted` call that fails. A page already landed
/// is dropped with it, so a caller reads either the whole listing or the
/// failure.
pub fn fetch_all_pages(
    client: &mbv_emby::EmbyClient,
    parent_id: &str,
    item_types: Option<&str>,
) -> Result<Vec<EmbyItem>, EmbyError> {
    let mut items: Vec<EmbyItem> = Vec::new();
    loop {
        let (page, total) = client.get_items_sorted(
            parent_id,
            item_types,
            false,
            items.len(),
            PAGE_SIZE,
            "SortName",
            "Ascending",
        )?;
        if page.is_empty() {
            return Ok(items);
        }
        items.extend(page);
        if items.len() >= total {
            return Ok(items);
        }
    }
}

/// What one group album result leaves in the store that holds the group's list
/// (design D2): a landed list replaces the held one, and a failed fetch of a
/// list the store already holds keeps that list, so an unreachable server never
/// empties a painted album list. The caller reports the failure.
#[derive(Debug)]
pub enum GroupAlbumsLanding {
    /// The store takes these rows.
    Rows(Vec<MusicAlbum>),
    /// The fetch of a held list failed, so the store keeps the list it holds.
    KeepHeld(MusicFetchError),
    /// The first fetch failed, so the store holds no list.
    Failed(MusicFetchError),
}

/// The landing rule of one group album result (design D2): what the store does
/// with the rows that arrived, or with the list it already holds when the fetch
/// failed. The rule names no Service, so a failed Subsonic listing keeps a held
/// list exactly as a failed Emby one does.
#[must_use]
pub fn music_group_albums_landing(
    held: Option<&[MusicAlbum]>,
    result: Result<Vec<MusicAlbum>, MusicFetchError>,
) -> GroupAlbumsLanding {
    match result {
        Ok(rows) => GroupAlbumsLanding::Rows(rows),
        Err(error) if held.is_some() => GroupAlbumsLanding::KeepHeld(error),
        Err(error) => GroupAlbumsLanding::Failed(error),
    }
}

/// The event one Emby group album fetch sends: the neutral rows of the group's
/// listing, the library that read them, the GUI Library slot that library sits
/// in, and the group id.
pub(super) fn group_albums_event(
    lib_idx: usize,
    library: MusicLibraryRef,
    group_id: String,
    result: Result<Vec<EmbyItem>, EmbyError>,
) -> LibraryFetchEvent {
    group_albums_rows_event(
        lib_idx,
        library,
        group_id,
        result
            .map(|items| items.iter().map(mbv_emby::music_album).collect())
            .map_err(MusicFetchError::Emby),
    )
}

/// The event a fetch that already mapped its rows sends: the same event the
/// Emby arm builds, with the rows and the failure of the Service that read
/// them.
pub(super) fn group_albums_rows_event(
    lib_idx: usize,
    library: MusicLibraryRef,
    group_id: String,
    result: Result<Vec<MusicAlbum>, MusicFetchError>,
) -> LibraryFetchEvent {
    LibraryFetchEvent::GroupAlbums {
        lib_idx,
        library,
        group_id,
        result,
    }
}

impl App {
    /// Fetch the album list of `group` in `library` (design D2): each Service
    /// answers from its own API, and the result lands on the Client-only fetch
    /// channel as neutral rows under the library that read them. A stale
    /// `MusicLibraryRef` logs the stale target and fetches nothing (design D3).
    pub fn music_fetch_group_albums(&self, library: &MusicLibraryRef, group: &str) {
        match library.service {
            ServiceKind::Emby => self.emby_fetch_group_albums(library, group),
            // Audiobookshelf holds books and podcasts and never a Music
            // library, so it has no group album list to fetch.
            ServiceKind::Audiobookshelf => {}
            ServiceKind::Subsonic => self.subsonic_fetch_group_albums(library, group),
        }
    }

    /// Fetch the collection selector's rows of `library` (design D2): the
    /// library's own group-level listing. Emby's groups arrive with its
    /// library load, so its arm fetches nothing; Subsonic reads its folder's
    /// `getIndexes` listing, which the `["group", "album"]` shape shows as the
    /// groups. A Client that starts this load for an Emby library asks for
    /// nothing and changes nothing.
    pub fn music_fetch_groups(&self, library: &MusicLibraryRef) {
        match library.service {
            ServiceKind::Emby | ServiceKind::Audiobookshelf => {}
            ServiceKind::Subsonic => self.subsonic_fetch_groups(library),
        }
    }

    /// Fetch the tracks of `album` in `library` (design D2): the album's own
    /// listing, as its Service caches it. An album already cached or already
    /// in flight starts nothing, so a per-frame load issues one request. Emby
    /// keeps its own bounded per-album fan-out; a Subsonic album folder also
    /// holds its disc sub-folders, so its listing is assembled one level deep.
    pub fn music_fetch_album_tracks(&mut self, library: &MusicLibraryRef, album: &str) {
        match library.service {
            ServiceKind::Emby => self.fetch_album_tracks(album.to_owned()),
            ServiceKind::Audiobookshelf => {}
            ServiceKind::Subsonic => self.subsonic_fetch_album_tracks(album),
        }
    }

    /// The Emby arm: the paged `get_items_sorted` listing of `group`, mapped to
    /// neutral rows off the Client core thread. The event names the GUI Library
    /// slot the library sits in, so the landing keeps the store's own key.
    fn emby_fetch_group_albums(&self, library: &MusicLibraryRef, group: &str) {
        let Some(lib_idx) = self.emby_library_index_of(&library.library_id) else {
            tracing::info!(
                name: "music.group_albums.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the library is not a tab, so its group album list is not fetched"
            );
            return;
        };
        let Some(client) = self.emby_snapshot() else {
            // The no-client condition is not a fetch failure: no event lands,
            // and a later frame's ensure starts the fetch once the client
            // exists.
            return;
        };
        let tx = self.library_fetch_event_sender();
        let library = library.clone();
        let group_id = group.to_owned();
        std::thread::spawn(move || {
            let result = fetch_all_pages(&client, &group_id, None);
            tx.send(group_albums_event(lib_idx, library, group_id, result));
        });
    }

    /// The Subsonic arm (design D6): the album list of `group`. In the
    /// `["album"]` shape the library itself is the one implicit group, and its
    /// albums are the folder's `getIndexes` entries; in the `["group",
    /// "album"]` shape a group's albums are the folder children of its
    /// `getMusicDirectory` listing. A folder child that is a track is not an
    /// album. The event names the folder's own position in the server's folder
    /// list, which is the `SubsonicLibrary` index the Client addresses.
    fn subsonic_fetch_group_albums(&self, library: &MusicLibraryRef, group: &str) {
        let Some(lib_idx) = self.subsonic_folder_index_of(&library.library_id) else {
            tracing::info!(
                name: "music.group_albums.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the folder is not listed, so its group album list is not fetched"
            );
            return;
        };
        let Some(client) = self.subsonic_runtime.client.clone() else {
            // The no-client condition is not a fetch failure: no event lands,
            // and a later frame's ensure starts the fetch once the client
            // exists.
            return;
        };
        let tx = self.library_fetch_event_sender();
        let library = library.clone();
        let group_id = group.to_owned();
        let album_only = self.subsonic_album_only();
        let generation = self.subsonic_runtime.generation();
        let lib_tx = self.channels.lib_tx.clone();
        std::thread::spawn(move || {
            let result = subsonic_group_albums(&client, &library, &group_id, album_only);
            if let Ok(albums) = &result {
                // A play or an enqueue names an album from the row the same
                // listing gave it (design D12), so the rows land in the core's
                // cache as well as on the Client's own fetch channel.
                let _ = lib_tx.send(LibEvent::Music(MusicEvent::SubsonicAlbumRowsFetched {
                    generation,
                    group: (!album_only).then(|| group_id.clone()),
                    albums: albums.clone(),
                }));
            }
            let result = result.map_err(MusicFetchError::Subsonic);
            tx.send(group_albums_rows_event(lib_idx, library, group_id, result));
        });
    }

    /// The Subsonic arm of [`App::music_fetch_groups`]: the library's own
    /// `getIndexes` listing, which the collection selector shows in the
    /// `["group", "album"]` shape. The landing caches the listing under the
    /// folder id, so the read answers it from the next frame on.
    fn subsonic_fetch_groups(&self, library: &MusicLibraryRef) {
        let Some(client) = self.subsonic_runtime.client.clone() else {
            return;
        };
        let generation = self.subsonic_runtime.generation();
        let library = library.clone();
        let tx = self.channels.lib_tx.clone();
        std::thread::spawn(move || {
            let result = client.root_children(&library.library_id);
            let _ = tx.send(LibEvent::Music(MusicEvent::SubsonicGroupsFetched {
                generation,
                library,
                result,
            }));
        });
    }

    /// The Subsonic arm of [`App::music_fetch_album_tracks`]: the album
    /// folder's own children plus each child folder's children, assembled into
    /// disc and track order (design D6). One request per folder, so a
    /// multi-disc album costs one request per disc besides its own.
    fn subsonic_fetch_album_tracks(&mut self, album: &str) {
        if self.subsonic_music.is_loading(album)
            || self.subsonic_music.album_tracks(album).is_some()
        {
            return;
        }
        let Some(client) = self.subsonic_runtime.client.clone() else {
            return;
        };
        self.subsonic_music.mark_loading(album);
        let generation = self.subsonic_runtime.generation();
        let tx = self.channels.lib_tx.clone();
        let album_id = album.to_owned();
        std::thread::spawn(move || {
            let result = subsonic_album_listing(&client, &album_id);
            let _ = tx.send(LibEvent::Music(MusicEvent::SubsonicAlbumTracksFetched {
                generation,
                album_id,
                result,
            }));
        });
    }
}

/// The album list of one Subsonic group: the library's `getIndexes` entries in
/// the album-only shape, else the folder children of the group's own
/// `getMusicDirectory` listing. The group album fetch and the level fill read
/// it, so both name the same albums for one level.
pub(super) fn subsonic_group_albums(
    client: &SubsonicClient,
    library: &MusicLibraryRef,
    group_id: &str,
    album_only: bool,
) -> Result<Vec<MusicAlbum>, SubsonicError> {
    if album_only {
        let entries = client.root_children(&library.library_id)?;
        return Ok(entries
            .iter()
            .map(mbv_subsonic::music_album_from_entry)
            .collect());
    }
    let children = client.directory(group_id)?;
    Ok(children
        .iter()
        .filter(|child| child.is_dir)
        .map(mbv_subsonic::music_album_from_folder)
        .collect())
}

/// The assembled track listing of one Subsonic album: its folder's own
/// children and each child folder's children, in disc and track order (design
/// D6). A child folder that fails to list fails the whole album, so the cache
/// takes either the complete listing or none of it. The level fill votes over
/// the same listing without caching it.
pub(super) fn subsonic_album_listing(
    client: &SubsonicClient,
    album_id: &str,
) -> Result<Vec<SubsonicTrack>, SubsonicError> {
    let folder = client.directory(album_id)?;
    let mut discs = Vec::new();
    for child in folder.iter().filter(|child| child.is_dir) {
        discs.push(client.directory(&child.id)?);
    }
    Ok(mbv_subsonic::album_tracks(album_id, &folder, &discs))
}
