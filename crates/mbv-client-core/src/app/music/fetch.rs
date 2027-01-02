//! The Music listing fetches (add-subsonic-service D2, D6): the group album
//! list of one library, the collection selector's own rows, and one album's
//! tracks, each dispatched on the Service that owns the library. The paged
//! `get_items_sorted` loop that lived in the GUI Library's store
//! (`spawn_group_albums_fetch`, `fetch_all_pages`) runs off the Client core
//! thread here, and its result crosses the Client-only fetch channel as neutral
//! rows under the library that read them. The group level and the album
//! listings are App-owned caches, so they land on the shared library channel.

use crate::app::App;
use crate::app::state::library_fetch_events::LibraryFetchEvent;
use crate::app::{LibEvent, MusicEvent};
use mbv_emby::EmbyError;
use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicAlbum, MusicLibraryRef, MusicService};
use mbv_subsonic::{DirectoryChild, SubsonicClient, SubsonicError, SubsonicTrack};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::MusicFetchError;
use super::filesystem;

/// How many folder listings one Subsonic flow keeps in flight, the bound design
/// D7 names: a level fill's album listings, one album's disc listings, and the
/// warm-up's folder listings. The level warm-up queue keeps the same number of
/// fills in flight.
pub(in crate::app) const MAX_LEVEL_ALBUM_LISTINGS: usize = 6;

/// Runs `fetch` over each item of `items`, at most `cap` at a time, and answers
/// the results in `items` order. A level fill lists its album folders, and an
/// album its disc folders, through this, so neither run ever keeps more than
/// `cap` listings in flight (design D7). Each worker takes the next index from
/// one counter, so a slow item never holds the rest of its wave open.
pub(in crate::app) fn fetch_bounded<T, R, F>(items: &[T], cap: usize, fetch: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    let workers = cap.max(1).min(items.len());
    let next = AtomicUsize::new(0);
    let taken: Vec<Vec<(usize, R)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    let mut index = next.fetch_add(1, Ordering::Relaxed);
                    while let Some(item) = items.get(index) {
                        mine.push((index, fetch(item)));
                        index = next.fetch_add(1, Ordering::Relaxed);
                    }
                    mine
                })
            })
            .collect();
        // A worker that panicked resumes the panic here: no answer silently
        // shifts onto another item.
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    // Every answer lands back on its own item's index, whatever order the
    // workers finished in.
    let mut answers: Vec<Option<R>> = Vec::new();
    answers.resize_with(items.len(), || None);
    for (index, answer) in taken.into_iter().flatten() {
        answers[index] = Some(answer);
    }
    answers.into_iter().flatten().collect()
}

/// The rows one `fetch_all_pages` round trip asks for: a whole listing is
/// wanted, so a large page cuts the sequential round trips (720 rows take two,
/// not eight).
const FULL_LISTING_PAGE_SIZE: usize = 500;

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
            FULL_LISTING_PAGE_SIZE,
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
            MusicService::Emby => self.emby_fetch_group_albums(library, group),
            // A Filesystem group's albums are one folder read on its own
            // worker thread.
            MusicService::Filesystem => self.filesystem_fetch_group_albums(library, group),
            MusicService::Subsonic => self.subsonic_fetch_group_albums(library, group),
        }
    }

    /// Fetch the collection selector's rows of `library` (design D2): the
    /// library's own group-level listing. Emby's groups arrive with its
    /// library load, so its arm fetches nothing; Subsonic reads its folder's
    /// `getIndexes` listing, which the `["group", "album"]` shape shows as the
    /// groups. A Client that starts this load for an Emby library asks for
    /// nothing and changes nothing. A Filesystem library's group listing is its
    /// folder read (change `add-filesystem-service`, task 8.2).
    pub fn music_fetch_groups(&mut self, library: &MusicLibraryRef) {
        match library.service {
            MusicService::Emby => {}
            MusicService::Filesystem => self.filesystem_fetch_groups(library),
            MusicService::Subsonic => self.subsonic_fetch_groups(library),
        }
    }

    /// Fetch the tracks of `album` in `library` (design D2): the album's own
    /// listing, as its Service caches it. An album already cached or already
    /// in flight starts nothing, so a per-frame load issues one request. Emby
    /// keeps its own bounded per-album fan-out; a Subsonic album folder also
    /// holds its disc sub-folders, so its listing is assembled one level deep.
    /// A Filesystem album's tracks are its folder read.
    pub fn music_fetch_album_tracks(&mut self, library: &MusicLibraryRef, album: &str) {
        match library.service {
            MusicService::Emby => self.fetch_album_tracks(album.to_owned()),
            MusicService::Filesystem => self.filesystem_fetch_album_tracks(library, album),
            MusicService::Subsonic => self.subsonic_fetch_album_tracks(album),
        }
    }

    /// Start one parent read for the Subsonic folder `folder_id` (change
    /// `expand-global-search-services` row 4.1): a multi-disc album's track
    /// names the disc subfolder that holds it, so Find in Library walks that
    /// folder up to the album folder the tree lists. The read reports on the
    /// Client-only fetch channel, so it lands on a tick instead of holding the
    /// caller. `false` when no committed Subsonic Service can read it, so the
    /// caller fails the find instead of waiting for a read that never started.
    #[must_use]
    pub fn spawn_subsonic_directory_parent(&self, folder_id: &str) -> bool {
        let Some(client) = self.subsonic_runtime.gate.committed.clone() else {
            return false;
        };
        let tx = self.library_fetch_event_sender();
        let folder_id = folder_id.to_owned();
        let read = folder_id.clone();
        std::thread::spawn(move || {
            let result = client
                .directory_parent(&read)
                .map_err(MusicFetchError::Subsonic);
            tx.send(LibraryFetchEvent::SubsonicFolderParent { folder_id, result });
        });
        true
    }

    /// Reload the tracks of `album` in `library` (design D6; spec
    /// `subsonic-music-library` *Refresh reloads the shown content*): the
    /// refresh's own album load, which starts for a list the views already
    /// hold and keeps those rows until the reloaded ones land. A failed reload
    /// keeps the held rows, so a refresh never blanks a painted tracklist. An
    /// album already in flight starts nothing.
    pub fn music_refetch_album_tracks(&mut self, library: &MusicLibraryRef, album: &str) {
        match library.service {
            MusicService::Emby => self.refetch_album_tracks(album.to_owned()),
            // A Filesystem album rereads its folder, and the rows it holds stay
            // painted until the reread replaces them.
            MusicService::Filesystem => self.filesystem_refetch_album_tracks(library, album),
            MusicService::Subsonic => self.subsonic_refetch_album_tracks(album),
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
    /// list, which is the Subsonic library index its tab carries.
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
        let Some(client) = self.subsonic_runtime.gate.committed.clone() else {
            // The no-client condition is not a fetch failure: no event lands,
            // and a later frame's ensure starts the fetch once the client
            // exists.
            return;
        };
        let tx = self.library_fetch_event_sender();
        let library = library.clone();
        let group_id = group.to_owned();
        let album_only = self.subsonic_album_only_for(&library.library_id);
        let generation = self.subsonic_runtime.generation();
        let lib_tx = self.inbox.library_sender();
        // The album-only shape's one implicit group is the library folder, so
        // its rows are keyed by the folder and never by the absent group: two
        // folders of the shape keep their own rows.
        let listing = if album_only {
            library.library_id.clone()
        } else {
            group_id.clone()
        };
        std::thread::spawn(move || {
            let result = subsonic_group_albums(&client, &library, &group_id, album_only);
            if let Ok(albums) = &result {
                // A play or an enqueue names an album from the row the same
                // listing gave it (design D12), so the rows land in the core's
                // cache as well as on the Client's own fetch channel.
                let _ = lib_tx.send(LibEvent::Music(MusicEvent::SubsonicAlbumRowsFetched {
                    generation,
                    listing,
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
    /// folder id, so the read answers it from the next frame on. A listing
    /// already landed -- a listing that named no group included -- one already
    /// in flight, and one that failed all start nothing, so a per-frame ensure
    /// issues one request and a hard failure never retries on every paint; a
    /// refresh of the destination clears the failure and reloads a landed
    /// listing.
    fn subsonic_fetch_groups(&mut self, library: &MusicLibraryRef) {
        if self.subsonic_music.is_loading_roots(&library.library_id)
            || self.subsonic_music.is_roots_failed(&library.library_id)
            || self.subsonic_music.roots_landed(&library.library_id)
        {
            return;
        }
        self.start_subsonic_group_listing(library);
    }

    /// Reload the group listing of `library` (design D6; spec
    /// `subsonic-music-library` *Refresh reloads the shown content*): the
    /// refresh's own group load clears the failure a first load left, so the
    /// next frame starts the request again. A listing already in flight starts
    /// nothing.
    pub fn music_refetch_groups(&mut self, library: &MusicLibraryRef) {
        match library.service {
            // An Emby library's groups arrive with its own library load, so it
            // does not reload here. A Filesystem refresh rereads its folder, and
            // the group rows it holds stay painted until the reread replaces
            // them.
            MusicService::Emby => {}
            MusicService::Filesystem => {
                if self.filesystem_music.is_loading_groups(&library.library_id) {
                    return;
                }
                self.filesystem_music
                    .clear_groups_failed(&library.library_id);
                self.start_filesystem_group_read(library, true);
            }
            MusicService::Subsonic => {
                if self.subsonic_music.is_loading_roots(&library.library_id) {
                    return;
                }
                self.subsonic_music.clear_roots_failed(&library.library_id);
                self.start_subsonic_group_listing(library);
            }
        }
    }

    /// Start one group listing worker for `library` (design D6): the in-flight
    /// mark is taken before the spawn, so a second request while it runs starts
    /// nothing, and the landing clears it.
    fn start_subsonic_group_listing(&mut self, library: &MusicLibraryRef) {
        let Some(client) = self.subsonic_runtime.gate.committed.clone() else {
            return;
        };
        self.subsonic_music.mark_loading_roots(&library.library_id);
        let generation = self.subsonic_runtime.generation();
        let library = library.clone();
        let tx = self.inbox.library_sender();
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
        self.start_subsonic_album_listing(album);
    }

    /// The Subsonic arm of [`App::music_refetch_album_tracks`] (design D6):
    /// the same listing, started for an album the cache already holds, so the
    /// held rows stay painted until the reloaded ones land and a failed reload
    /// keeps them.
    fn subsonic_refetch_album_tracks(&mut self, album: &str) {
        if self.subsonic_music.is_loading(album) {
            return;
        }
        self.start_subsonic_album_listing(album);
    }

    /// Start one album listing worker for `album` (design D6): the mark is
    /// taken before the spawn, so a second request while it runs starts
    /// nothing, and the landing clears it.
    fn start_subsonic_album_listing(&mut self, album: &str) {
        let Some(client) = self.subsonic_runtime.gate.committed.clone() else {
            return;
        };
        self.subsonic_music.mark_loading(album);
        let generation = self.subsonic_runtime.generation();
        let tx = self.inbox.library_sender();
        let album_id = album.to_owned();
        std::thread::spawn(move || {
            let result = subsonic_album_listing(&client, &album_id).map(|listing| listing.tracks);
            let _ = tx.send(LibEvent::Music(MusicEvent::SubsonicAlbumTracksFetched {
                generation,
                album_id,
                result,
            }));
        });
    }

    /// The Filesystem arm of [`App::music_fetch_group_albums`]: one read of the
    /// group folder, whose album rows land on the Client-only fetch channel
    /// under the destination that asked. The read runs off the core thread, so a
    /// mount that is slow or absent never holds a frame. It runs under the
    /// change counter (design D3 of `filesystem-item-rename-delete`), so a read
    /// that overlapped a rename or Trash reads again instead of sending stale
    /// rows.
    fn filesystem_fetch_group_albums(&self, library: &MusicLibraryRef, group: &str) {
        let Some(lib_idx) = self.filesystem_music_folder_index_of(&library.library_id) else {
            tracing::info!(
                name: "music.group_albums.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the folder is not readable, so its group album list is not read"
            );
            return;
        };
        let tx = self.library_fetch_event_sender();
        let reads = self.filesystem_music.reads();
        let library = library.clone();
        let root = PathBuf::from(&library.library_id);
        let dir = PathBuf::from(group);
        let group_id = group.to_owned();
        std::thread::spawn(move || {
            reads.read_fresh(
                &root,
                || {
                    filesystem::music_albums(&reads, &root, &dir)
                        .map_err(MusicFetchError::Filesystem)
                },
                |result| {
                    tx.send(group_albums_rows_event(lib_idx, library, group_id, result));
                },
            );
        });
    }

    /// The Filesystem arm of [`App::music_fetch_groups`]: the library folder's
    /// group rows. A landed read, a read in flight, and a failed read all start
    /// nothing, so a per-frame ensure issues one read and a hard failure never
    /// retries on every paint; a refresh of the destination clears the failure
    /// and reads again.
    fn filesystem_fetch_groups(&mut self, library: &MusicLibraryRef) {
        if self.filesystem_music.is_loading_groups(&library.library_id)
            || self.filesystem_music.is_groups_failed(&library.library_id)
            || self.filesystem_music.groups_landed(&library.library_id)
        {
            return;
        }
        self.start_filesystem_group_read(library, false);
    }

    /// Start one group-read worker for `library`: the in-flight mark is taken
    /// before the spawn, so a second request while it runs starts nothing, and
    /// the landing clears it. The rows it reads stay behind until they land, so a
    /// refresh keeps painting the rows it holds. `refresh` records that Refresh
    /// started the read so a failure reports itself. The read runs under the
    /// change counter (design D3 of `filesystem-item-rename-delete`), so a read
    /// that overlapped a rename or Trash reads again instead of sending stale
    /// rows.
    fn start_filesystem_group_read(&mut self, library: &MusicLibraryRef, refresh: bool) {
        self.filesystem_music
            .mark_loading_groups(&library.library_id);
        let generation = self.filesystem_runtime.gate.generation();
        let reads = self.filesystem_music.reads();
        let levels = self.filesystem_music_levels();
        let library = library.clone();
        let tx = self.inbox.library_sender();
        std::thread::spawn(move || {
            let root = PathBuf::from(&library.library_id);
            reads.read_fresh(
                &root,
                || filesystem::music_groups(&reads, &root, &levels),
                |result| {
                    let _ = tx.send(LibEvent::Music(MusicEvent::FilesystemGroupsFetched {
                        generation,
                        library,
                        refresh,
                        result,
                    }));
                },
            );
        });
    }

    /// The Filesystem arm of [`App::music_fetch_album_tracks`]: one read of the
    /// album folder. A cached list, a read in flight, and a failed read all
    /// start nothing, so a per-frame load issues one read and a hard failure
    /// never retries on every paint; a refresh of the album clears the failure
    /// and reads again.
    fn filesystem_fetch_album_tracks(&mut self, library: &MusicLibraryRef, album: &str) {
        if self.filesystem_music.is_loading(album)
            || self.filesystem_music.is_failed(album)
            || self.filesystem_music.album_tracks(album).is_some()
        {
            return;
        }
        self.start_filesystem_album_read(library, album, false);
    }

    /// The Filesystem arm of [`App::music_refetch_album_tracks`]: the same read,
    /// started for an album the cache already holds, so the held rows stay
    /// painted until the reread replaces them and a failed reread keeps them. A
    /// read already in flight starts nothing, and the refresh clears the failure
    /// a first read left, so a later frame can start the read again.
    fn filesystem_refetch_album_tracks(&mut self, library: &MusicLibraryRef, album: &str) {
        if self.filesystem_music.is_loading(album) {
            return;
        }
        self.filesystem_music.clear_failed(album);
        self.start_filesystem_album_read(library, album, true);
    }

    /// Start one album-read worker: the mark is taken before the spawn, so a
    /// second request while it runs starts nothing, and the landing clears it.
    /// `refresh` records that Refresh started the read so a failure reports
    /// itself. The read runs under the change counter (design D3 of
    /// `filesystem-item-rename-delete`), so a read that overlapped a rename or
    /// Trash reads again instead of sending stale rows.
    fn start_filesystem_album_read(
        &mut self,
        library: &MusicLibraryRef,
        album: &str,
        refresh: bool,
    ) {
        self.filesystem_music.mark_loading(album);
        let generation = self.filesystem_runtime.gate.generation();
        let reads = self.filesystem_music.reads();
        let root = PathBuf::from(&library.library_id);
        let album_id = album.to_owned();
        let tx = self.inbox.library_sender();
        std::thread::spawn(move || {
            let send_album_id = album_id.clone();
            reads.read_fresh(
                &root,
                || filesystem::album_tracks(&reads, &root, &album_id),
                |result| {
                    let _ = tx.send(LibEvent::Music(MusicEvent::FilesystemAlbumTracksFetched {
                        generation,
                        album: send_album_id,
                        refresh,
                        result,
                    }));
                },
            );
        });
    }

    /// Ensure the plain-folder listing for `dir` under `library` is cached or
    /// loading (change `add-filesystem-service`, task 8.9).
    pub fn ensure_filesystem_folder_entries(&mut self, library: &MusicLibraryRef, dir: &str) {
        if self.filesystem_music.is_folder_loading(dir)
            || self.filesystem_music.is_folder_failed(dir)
            || self.filesystem_music.folder_listing(dir).is_some()
        {
            return;
        }
        self.start_filesystem_folder_entries_read(library, dir, false);
    }

    /// Reread the plain-folder listing for `dir` under `library`, keeping any
    /// held listing visible until the reread lands (change
    /// `add-filesystem-service`, task 8.9).
    pub fn refetch_filesystem_folder_entries(&mut self, library: &MusicLibraryRef, dir: &str) {
        if self.filesystem_music.is_folder_loading(dir) {
            return;
        }
        self.filesystem_music.clear_folder_failed(dir);
        self.start_filesystem_folder_entries_read(library, dir, true);
    }

    fn start_filesystem_folder_entries_read(
        &mut self,
        library: &MusicLibraryRef,
        dir: &str,
        refresh: bool,
    ) {
        self.filesystem_music.mark_folder_loading(dir);
        let generation = self.filesystem_runtime.gate.generation();
        let reads = self.filesystem_music.reads();
        let root = PathBuf::from(&library.library_id);
        let dir_path = PathBuf::from(dir);
        let dir_key = dir.to_owned();
        let tx = self.inbox.library_sender();
        std::thread::spawn(move || {
            reads.read_fresh(
                &root,
                || filesystem::folder_entries(&reads, &root, &dir_path),
                |result| {
                    let _ = tx.send(LibEvent::Music(
                        MusicEvent::FilesystemFolderEntriesFetched {
                            generation,
                            dir: dir_key,
                            refresh,
                            result,
                        },
                    ));
                },
            );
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
            .into_iter()
            .map(mbv_subsonic::music_album_from_entry)
            .collect());
    }
    let children = client.directory(group_id)?;
    Ok(children
        .into_iter()
        .filter(|child| child.is_dir)
        .filter(|child| !mbv_subsonic::is_hidden_folder_name(child.title.as_deref()))
        .map(mbv_subsonic::music_album_from_folder)
        .collect())
}

/// The assembled track listing of one Subsonic album, and the folder whose tags
/// name its artist (design D6).
pub(super) struct SubsonicAlbumListing {
    /// The album's tracks, in disc and track order.
    pub tracks: Vec<SubsonicTrack>,
    /// The folder whose tags name the album's artist: the album folder when it
    /// holds a track of its own, else its first disc folder that does, because
    /// gonic files a multi-disc album's tags on the disc folders. `None` for an
    /// album whose folders hold no track, so the caller falls back to the track
    /// vote.
    pub tag_folder_id: Option<String>,
}

/// The assembled track listing of one Subsonic album: its folder's own
/// children and each child folder's children, in disc and track order (design
/// D6). The disc folders are listed at most `MAX_LEVEL_ALBUM_LISTINGS` at a
/// time, and the answers land in the folder's own order. A child folder that
/// fails to list fails the whole album with that folder's error, so the cache
/// takes either the complete listing or none of it. The level fill resolves the
/// album artist over the same listing without caching it.
pub(super) fn subsonic_album_listing(
    client: &SubsonicClient,
    album_id: &str,
) -> Result<SubsonicAlbumListing, SubsonicError> {
    let folder = client.directory(album_id)?;
    let disc_ids: Vec<String> = folder
        .iter()
        .filter(|child| child.is_dir)
        .map(|child| child.id.clone())
        .collect();
    let discs = fetch_bounded(&disc_ids, MAX_LEVEL_ALBUM_LISTINGS, |id| {
        client.directory(id)
    })
    .into_iter()
    .collect::<Result<Vec<_>, SubsonicError>>()?;
    let tag_folder_id = tag_folder_id(album_id, &folder, &disc_ids, &discs);
    Ok(SubsonicAlbumListing {
        tracks: mbv_subsonic::album_tracks(album_id, folder, discs),
        tag_folder_id,
    })
}

/// The folder whose `getAlbum` tags name the artist of `album_id`: the album
/// folder when it holds a track of its own, else its first disc folder that
/// holds one. `None` when no folder of the album holds a track.
fn tag_folder_id(
    album_id: &str,
    folder: &[DirectoryChild],
    disc_ids: &[String],
    discs: &[Vec<DirectoryChild>],
) -> Option<String> {
    if holds_a_track(folder) {
        return Some(album_id.to_owned());
    }
    disc_ids
        .iter()
        .zip(discs)
        .find(|&(_, children)| holds_a_track(children))
        .map(|(id, _)| id.clone())
}

/// Whether a folder's children name a track, which is what puts an album's tags
/// on that folder.
fn holds_a_track(children: &[DirectoryChild]) -> bool {
    children.iter().any(|child| !child.is_dir)
}
