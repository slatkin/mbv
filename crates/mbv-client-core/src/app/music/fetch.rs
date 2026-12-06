//! The group album fetch (add-subsonic-service D2): the shared Music flow's one
//! album-list read, dispatched on the Service that owns the library. The paged
//! `get_items_sorted` loop that lived in the GUI Library's store
//! (`spawn_group_albums_fetch`, `fetch_all_pages`) runs off the Client core
//! thread here, and its result crosses the Client-only fetch channel as neutral
//! rows under the library that read them.

use crate::app::App;
use crate::app::PAGE_SIZE;
use crate::app::state::library_fetch_events::LibraryFetchEvent;
use mbv_emby::EmbyError;
use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicAlbum, MusicLibraryRef};
use mbv_queue::ServiceKind;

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
    KeepHeld(EmbyError),
    /// The first fetch failed, so the store holds no list.
    Failed(EmbyError),
}

/// The landing rule of one group album result (design D2): what the store does
/// with the rows that arrived, or with the list it already holds when the fetch
/// failed.
#[must_use]
pub fn music_group_albums_landing(
    held: Option<&[MusicAlbum]>,
    result: Result<Vec<MusicAlbum>, EmbyError>,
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
    LibraryFetchEvent::GroupAlbums {
        lib_idx,
        library,
        group_id,
        result: result.map(|items| items.iter().map(mbv_emby::music_album).collect()),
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
            // library, so it has no group album list to fetch; Subsonic
            // fetches its folder listing in task 9.2 of add-subsonic-service.
            ServiceKind::Audiobookshelf | ServiceKind::Subsonic => {}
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
}
