//! The GUI Library's Client-only fetch results (design D5 of
//! `decouple-client-core`, design D1 of `event-driven-core-mailbox`): the
//! workers that fetch a group's albums, a plain Emby library's root list, a
//! Shows library's New episodes, and an Emby library's favourites send their
//! result to the `App` inbox as `AppEvent::ClientLibraryFetch`. The GUI Client
//! takes each one through `App::take_one_library_fetch_event`. The TUI Client
//! never starts one of these fetches, so it never receives one.

use crate::app::inbox::FamilySender;
use mbv_emby_model::EmbyItem;

/// One Client-only fetch's completion, drained from the channel the GUI
/// Client's core owns. `pub` because a dependent Client's test scripts one
/// onto that channel, and because the core's channel carries it.
#[derive(Debug)]
pub enum LibraryFetchEvent {
    /// One group's album list landed, as neutral rows under the library that
    /// read them (add-subsonic-service D2). The slot is the GUI Library index
    /// the landing stores the list under.
    GroupAlbums {
        lib_idx: usize,
        library: mbv_music_model::MusicLibraryRef,
        group_id: String,
        result: Result<Vec<mbv_music_model::MusicAlbum>, crate::app::music::MusicFetchError>,
    },
    /// One plain Emby library's root list landed.
    EmbyRootItems {
        lib_idx: usize,
        result: Result<Vec<EmbyItem>, mbv_emby::EmbyError>,
    },
    /// One TV library's latest episodes landed, under the library's id.
    ShowsNew {
        library_id: String,
        result: Result<Vec<EmbyItem>, mbv_emby::EmbyError>,
    },
    /// One Emby library's favourites landed, under the library's id
    /// (emby-favourites design D6).
    Favourites {
        library_id: String,
        result: Result<Vec<EmbyItem>, mbv_emby::EmbyError>,
    },
    /// One Subsonic folder's parent landed (change
    /// `expand-global-search-services` row 4.1): a multi-disc album's track
    /// names the disc subfolder that holds it, so Find in Library walks that
    /// folder up to the album folder the tree lists. `Ok(None)` is a folder the
    /// server named no parent of.
    SubsonicFolderParent {
        folder_id: String,
        result: Result<Option<String>, crate::app::music::MusicFetchError>,
    },
}

/// The sender a Client-only fetch worker clones. It sends into the `App`
/// inbox and holds no waker: the core loop drains the inbox on its own cadence.
#[derive(Clone)]
pub struct LibraryFetchEventSender(FamilySender<LibraryFetchEvent>);

impl std::fmt::Debug for LibraryFetchEventSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryFetchEventSender")
            .finish_non_exhaustive()
    }
}

impl LibraryFetchEventSender {
    pub(in crate::app) fn new(sender: FamilySender<LibraryFetchEvent>) -> Self {
        Self(sender)
    }

    /// Send one result. `false` only when the `App` is gone.
    pub fn send(&self, event: LibraryFetchEvent) -> bool {
        self.0.send(event)
    }
}
