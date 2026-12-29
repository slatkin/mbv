//! The GUI Library's Music collection store (add-gui-library-panel design D5;
//! change `tree-accordion-library-roots` design D9): per Music destination, the
//! album list each collection loaded, the album the Hero keeps, and the
//! collection the tree last opened. The fetch itself is the core's group album
//! intent (add-subsonic-service design D2), which lands its neutral rows in the
//! store rather than in `nav_stack`, so the TUI's navigation state and fetches
//! do not change. No collection set narrows anything: every collection paints
//! and loads, and the launch file's Music entry carries the open collection and
//! the kept album alone.

use mbv_config::GuiGroupPick;
use mbv_music_model::MusicAlbum;
use mbv_queue::ServiceKind;

use super::tabs::MusicDestination;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// One group's album list in the store (design D5): the destination's open
/// pass starts each collection's fetch, a loaded list lives for the session,
/// and a failed list stays failed until the user asks for it again — a
/// collection the tree opens ([`open_music_collection`]) or the header's
/// Refresh ([`refetch_group_albums`]) drops the failed mark, so the ensure step
/// starts the fetch again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum GuiGroupAlbums {
    /// The group's album fetch is in flight.
    Loading,
    /// The whole album list, paged to completion, as the Service's neutral
    /// rows (add-subsonic-service design D2, D3).
    Loaded(Vec<MusicAlbum>),
    /// The group's fetch failed.
    Failed,
}

/// Start `group_id`'s album fetch when the store holds no list for it over the
/// `App` the GUI core owns (design D5): the Client core thread never fetches,
/// and the completion lands in the store outside `nav_stack`. The fetch itself
/// is the core's group album intent, which names the library it reads
/// (add-subsonic-service design D2).
pub(crate) fn fetch_group_albums(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    group_id: &str,
) {
    if matches!(
        gui.music_albums
            .get(&dest)
            .and_then(|groups| groups.get(group_id)),
        Some(GuiGroupAlbums::Loading | GuiGroupAlbums::Loaded(_))
    ) {
        return;
    }
    let Some(library) = dest.library_ref(app) else {
        // The destination names no library the Service still holds
        // (add-subsonic-service design D3), so there is no library to read and
        // the store takes no mark.
        return;
    };
    if !music_client_ready(app, dest) {
        // The no-client condition is not a fetch failure (design D5): the
        // group stays un-fetched, with no store mark, and a later frame's
        // ensure starts the fetch once the client exists. A mark here would
        // leave the fetch terminal with no retry but a user press, and a
        // synchronous store change inside the Library section's build would
        // change the built content between collects with no mark.
        return;
    }
    gui.music_albums
        .entry(dest)
        .or_default()
        .insert(group_id.to_string(), GuiGroupAlbums::Loading);
    app.music_fetch_group_albums(&library, group_id);
}

/// Whether the Service that owns `dest` holds the client its Music reads need
/// (design D5; change `add-subsonic-service` design D13): the Emby client
/// snapshot, or the committed Subsonic setup's client. A Service without one
/// is not a fetch failure: the fetch waits for the client to exist, and a
/// later frame's ensure starts it.
#[must_use]
fn music_client_ready(app: &App, dest: MusicDestination) -> bool {
    match dest.service {
        ServiceKind::Emby => app.emby_snapshot().is_some(),
        ServiceKind::Subsonic => app.subsonic_music_client_ready(),
        // The Audiobookshelf Service holds no Music library, so it holds no
        // Music client either. A Filesystem library is read from the disk, so
        // its own gate is the folder: a folder the list no longer holds, or one
        // that can no longer be read, answers no read and is not a failure
        // (change `add-filesystem-service`, design D4).
        ServiceKind::Audiobookshelf => false,
        ServiceKind::Filesystem => app.filesystem_music_folder_path(dest.lib_idx).is_some(),
    }
}

/// Refetch `group_id`'s album list over the `App` the GUI core owns (design
/// D8): with no loaded list the refetch clears the group's failed mark and
/// takes the first-load path, and with a loaded list it keeps that list in
/// place and starts the fetch, recording the group in the in-flight set so a
/// second refetch while that fetch runs starts nothing. No Emby client starts
/// nothing at all.
pub(crate) fn refetch_group_albums(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    group_id: &str,
) {
    if !music_client_ready(app, dest) {
        // The no-client condition is not a fetch failure (design D5, D8): the
        // refetch stores no mark and starts nothing.
        return;
    }
    let loaded = matches!(
        gui.music_albums
            .get(&dest)
            .and_then(|groups| groups.get(group_id)),
        Some(GuiGroupAlbums::Loaded(_))
    );
    if !loaded {
        clear_failed_group_albums(gui, dest, group_id);
        fetch_group_albums(app, gui, dest, group_id);
        return;
    }
    let Some(library) = dest.library_ref(app) else {
        // The destination names no library the Service still holds
        // (add-subsonic-service design D3), so nothing refreshes and the
        // in-flight set takes no entry.
        return;
    };
    if !gui
        .music_albums_refreshing
        .insert((dest, group_id.to_string()))
    {
        return;
    }
    app.music_fetch_group_albums(&library, group_id);
}

/// Clear one group's failed mark (design D8): a refetch of a store with no
/// loaded list is the user's retry, so the first-load path starts the group
/// again.
fn clear_failed_group_albums(gui: &mut GuiClientState, dest: MusicDestination, group_id: &str) {
    let Some(groups) = gui.music_albums.get_mut(&dest) else {
        return;
    };
    if matches!(groups.get(group_id), Some(GuiGroupAlbums::Failed)) {
        groups.remove(group_id);
    }
}

/// Report the collection a Music tree's write left open (change
/// `tree-accordion-library-roots` design D10): the core keeps the collection the
/// destination opened, so the launch entry can save it (task 7.3), and a
/// collection whose album load failed asks for its albums again (design D6) —
/// the failed-mark clear runs through [`refetch_group_albums`], so an open by
/// Enter asks again the way a press does, and a repaint alone requests nothing.
/// Only a report that changes the kept collection asks: the clear leaves the
/// collection fetching, so a second report of the same row asks nothing more.
///
/// The collection's albums are stored under the store its source names, so the
/// lookup and the retry both run against that store: an aggregate destination's
/// member keeps its list under the member's own destination, where the
/// aggregate's holds none (change `aggregate-libraries` design D3).
pub(crate) fn open_music_collection(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    collection: Option<&str>,
) {
    let previous = match collection {
        Some(key) => gui.music_open_collections.insert(dest, key.to_owned()),
        None => gui.music_open_collections.remove(&dest),
    };
    let Some(collection) = collection else {
        return;
    };
    if previous.as_deref() == Some(collection) {
        return;
    }
    let Some((store, key)) = super::projection::music_source_keys(app, dest)
        .into_iter()
        .find(|(_, key)| key == collection)
    else {
        return;
    };
    if matches!(
        gui.music_albums
            .get(&store)
            .and_then(|groups| groups.get(&key)),
        Some(GuiGroupAlbums::Failed)
    ) {
        refetch_group_albums(app, gui, store, &key);
    }
}

/// The album the destination's Hero shows, under the collection that holds it,
/// as the launch file's one Music pick (change `tree-accordion-library-roots`
/// design D9). The album is the one the Hero keeps, and the one the entry's
/// picks left while the session picked none. `None` while the destination keeps
/// no album. The stored pick is read through [`Pick::saved`](super::Pick::saved),
/// because this is the store's own read: the launch file saves the pick
/// whatever the loaded lists hold. The collection is the one whose loaded list
/// holds the album, so the entry names a collection the destination still
/// lists; an album no loaded list names falls under the first collection, and a
/// destination with no collection at all saves none.
pub(super) fn saved_music_pick(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
) -> Option<GuiGroupPick> {
    let album_id = gui
        .music_kept_albums
        .get(&dest)
        .and_then(|pick| pick.saved())
        .or_else(|| gui.music_launch_albums.get(&dest)?.first())?;
    let sources = super::projection::music_source_keys(app, dest);
    let group_id = sources
        .iter()
        .find(|(store, key)| holds_album(gui, *store, key, album_id))
        .or_else(|| sources.first())
        .map_or_else(String::new, |(_, key)| key.clone());
    Some(GuiGroupPick {
        group_id,
        album_id: album_id.clone(),
    })
}

/// Whether a collection's landed list holds `album_id`: the collection the
/// launch file's pick names for a kept album.
fn holds_album(gui: &GuiClientState, store: MusicDestination, key: &str, album_id: &str) -> bool {
    matches!(
        gui.music_albums.get(&store).and_then(|groups| groups.get(key)),
        Some(GuiGroupAlbums::Loaded(albums)) if albums.iter().any(|album| album.id == album_id)
    )
}

/// Install one saved Music entry's open collection (change
/// `tree-accordion-library-roots` design D9, D10): the entry's one key while the
/// destination still lists it, and nothing for zero or several keys — an older
/// file's checked set opened no collection, so it opens none now. A destination
/// whose collection list has not landed names no key stale, so the key stays and
/// the frame's seed opens its row once the collection paints.
pub(super) fn restore_music_open_collection(
    app: &App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    group_ids: &[String],
) {
    let [collection] = group_ids else {
        return;
    };
    if music_collection_gone(app, dest, collection) {
        return;
    }
    gui.music_open_collections.insert(dest, collection.clone());
}

/// Whether the destination has dropped `collection` (change
/// `tree-accordion-library-roots` design D9): the collections its catalog lists,
/// or `false` while the catalog lists none, so a key a resting destination has
/// not named yet is not called gone.
fn music_collection_gone(app: &App, dest: MusicDestination, collection: &str) -> bool {
    let sources = super::projection::music_source_keys(app, dest);
    !sources.is_empty() && !sources.iter().any(|(_, key)| key == collection)
}

/// Install one saved Music entry's picks as the Hero's candidates (change
/// `tree-accordion-library-roots` design D9): the entry's albums in file order.
/// No album list has landed when the restore runs, so the picks are kept whole
/// and the projection takes the first album a collection still lists, then the
/// first album of the first collection. The picks' collections do not gate them:
/// an older entry's second pick still names the album the Hero showed.
pub(super) fn restore_music_picks(
    gui: &mut GuiClientState,
    dest: MusicDestination,
    picks: &[GuiGroupPick],
) {
    if picks.is_empty() {
        return;
    }
    let albums = picks.iter().map(|pick| pick.album_id.clone()).collect();
    gui.music_launch_albums.insert(dest, albums);
}
