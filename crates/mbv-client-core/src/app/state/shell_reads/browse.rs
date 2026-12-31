//! The tab and catalog facts a Client reads: which tab is active, and the
//! Emby, Audiobookshelf, and Feeds state behind each tab.

use crate::app::App;
use crate::app::music::music_key;
use mbv_audiobookshelf::AudiobookshelfChapter;
use mbv_core::service_runtime::ServiceState;
use mbv_music_model::{MusicLibraryRef, MusicService};
use mbv_queue::ServiceKind;
use mbv_ui_model::audiobookshelf_browse::{
    AudiobookshelfBookBrowseState, AudiobookshelfBrowseState,
};
use mbv_ui_model::feed_tab::FeedTabState;
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;

/// The browse identity of one Emby library's open level: the facts a
/// destination owner is re-seeded from. `level` is `None` before the library
/// opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowseLevelFacts {
    /// How many levels deep the library's nav stack is.
    pub depth: usize,
    /// The open level's browse facts, while one is open.
    pub level: Option<BrowseLevelIdentity>,
    /// Whether the library holds a feed/home-video group state.
    pub has_feed_home_video: bool,
}

/// The browse facts of one open level, as a destination owner is re-seeded
/// from them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowseLevelIdentity {
    pub parent_id: String,
    pub letter_filter: Option<usize>,
    pub sort_by: String,
    pub sort_order: String,
    pub unplayed_only: bool,
    /// Whether the level paints as loading.
    pub loading: bool,
    /// The level's own TV content mode, if it chose one.
    pub tv_content_mode: Option<mbv_queue::TvContentMode>,
}

impl App {
    /// The active left-panel tab.
    #[must_use]
    pub fn active_tab(&self) -> TabSelection {
        self.tab
    }

    /// The Emby library index the active tab shows, if the active tab is an
    /// Emby library.
    #[must_use]
    pub fn active_emby_library_index(&self) -> Option<usize> {
        self.tab.library_index(ServiceKind::Emby)
    }

    /// The Audiobookshelf library index the active tab shows, if the active
    /// tab is an Audiobookshelf library.
    #[must_use]
    pub fn active_audiobookshelf_library_index(&self) -> Option<usize> {
        self.tab.library_index(ServiceKind::Audiobookshelf)
    }

    /// The left panel's library sections in strip order: each Service with how
    /// many libraries it lists. Home takes position 0 and the trailing tabs —
    /// the Books catalog, then Feeds — follow the last section, so every tab
    /// position resolves from this one list. The Filesystem section sits after
    /// Subsonic and before the trailing tabs (change `add-filesystem-service`,
    /// design D4), and counts the added folders that can be read: a folder that
    /// cannot be read presents no tab.
    #[must_use]
    pub fn tab_sections(&self) -> [(ServiceKind, usize); 4] {
        [
            (ServiceKind::Emby, self.libs.len()),
            (
                ServiceKind::Audiobookshelf,
                self.audiobookshelf_libraries.len(),
            ),
            (ServiceKind::Subsonic, self.subsonic_runtime.folders.len()),
            (
                ServiceKind::Filesystem,
                self.filesystem_music_folder_count(),
            ),
        ]
    }

    /// How many added Filesystem folders can be read, in the order they were
    /// added: the count the tab strip places after the Subsonic Music folders
    /// (change `add-filesystem-service`, design D4).
    #[must_use]
    pub fn filesystem_music_folder_count(&self) -> usize {
        self.readable_filesystem_folders().count()
    }

    /// The optional display name override `[filesystem] name`, trimmed, or
    /// `None` when unset.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    #[must_use]
    pub fn filesystem_name(&self) -> Option<String> {
        self.config.lock().unwrap().filesystem.name.clone()
    }

    /// The readable Filesystem folder at `index`, as the configuration saved
    /// it: the library id its destination, its cache keys, and its queue items
    /// carry.
    #[must_use]
    pub fn filesystem_music_folder_path(&self, index: usize) -> Option<&str> {
        self.readable_filesystem_folders()
            .nth(index)
            .and_then(|folder| folder.path.to_str())
    }

    /// The name the readable Filesystem folder at `index` shows: its last path
    /// component, which is the folder's own name.
    #[must_use]
    pub fn filesystem_music_folder_name(&self, index: usize) -> Option<&str> {
        self.readable_filesystem_folders()
            .nth(index)?
            .path
            .file_name()
            .and_then(|name| name.to_str())
    }

    /// The paths of the readable Filesystem folders, in the order they were
    /// added: the list a stored folder path resolves against
    /// (`TabSelection::from_filesystem_folder_path`).
    #[must_use]
    pub fn filesystem_music_folder_paths(&self) -> Vec<String> {
        self.readable_filesystem_folders()
            .filter_map(|folder| folder.path.to_str().map(ToOwned::to_owned))
            .collect()
    }

    /// The index of the readable Filesystem folder `path` sits at, in the order
    /// the folders were added: the library index a destination addresses that
    /// folder by, or `None` while the folder is gone or cannot be read.
    #[must_use]
    pub fn filesystem_music_folder_index_of(&self, path: &str) -> Option<usize> {
        self.readable_filesystem_folders()
            .position(|folder| folder.path.to_str() == Some(path))
    }

    /// The neutral identity of the Filesystem Music folder at `index`, or `None`
    /// when no readable folder sits there. The folder's absolute path is the
    /// library id its cache keys and its queue items carry.
    #[must_use]
    pub fn filesystem_music_library_ref(&self, index: usize) -> Option<MusicLibraryRef> {
        Some(MusicLibraryRef {
            service: MusicService::Filesystem,
            library_id: self.filesystem_music_folder_path(index)?.to_owned(),
        })
    }

    /// The added Filesystem folders that can be read, in the order the
    /// configuration added them. A disabled Filesystem Service reads none of
    /// them, so its tabs, tab count, and destinations go away while the folder
    /// list stays (PR 1174 review; spec `service-enablement`).
    fn readable_filesystem_folders(
        &self,
    ) -> impl Iterator<Item = &crate::app::state::service_runtime::FolderStatus> {
        let enabled = self.filesystem_runtime.gate.state != ServiceState::Disabled;
        self.filesystem_runtime
            .folders
            .iter()
            .filter(move |folder| enabled && folder.readable)
    }

    /// The Emby library tabs, in tab order.
    #[must_use]
    pub fn emby_libraries(&self) -> &[LibraryTab] {
        &self.libs
    }

    /// The one Emby library tab at `index`.
    #[must_use]
    pub fn emby_library(&self, index: usize) -> Option<&LibraryTab> {
        self.libs.get(index)
    }

    /// The name the Emby library at `index` shows.
    #[must_use]
    pub fn emby_library_name(&self, index: usize) -> Option<&str> {
        self.libs.get(index).map(|tab| tab.library.name.as_str())
    }

    /// The tab index of the Emby library whose Service id is `library_id`.
    #[must_use]
    pub fn emby_library_index_of(&self, library_id: &str) -> Option<usize> {
        self.libs
            .iter()
            .position(|tab| tab.library.id == library_id)
    }

    /// The position of the Subsonic Music folder whose id is `folder_id` in the
    /// server's folder list: the Subsonic library index a tab, a destination,
    /// and a fetch event all address the folder by (change
    /// `add-subsonic-service`, design D3).
    #[must_use]
    pub fn subsonic_folder_index_of(&self, folder_id: &str) -> Option<usize> {
        self.subsonic_runtime
            .folders
            .iter()
            .position(|folder| folder.id == folder_id)
    }

    /// How many Subsonic Music folders the server listed: the count the tab
    /// strip places after the Audiobookshelf libraries (change
    /// `add-subsonic-service`, design D13).
    #[must_use]
    pub fn subsonic_music_folder_count(&self) -> usize {
        self.subsonic_runtime.folders.len()
    }

    /// The id of the Subsonic Music folder at `index`: the library id its
    /// destination, its cache keys, and its queue items carry.
    #[must_use]
    pub fn subsonic_music_folder_id(&self, index: usize) -> Option<&str> {
        self.subsonic_runtime
            .folders
            .get(index)
            .map(|folder| folder.id.as_str())
    }

    /// The name the Subsonic Music folder at `index` shows, or `None` for a
    /// folder the server listed without one.
    #[must_use]
    pub fn subsonic_music_folder_name(&self, index: usize) -> Option<&str> {
        self.subsonic_runtime
            .folders
            .get(index)
            .and_then(|folder| folder.name.as_deref())
    }

    /// The ids of the Subsonic Music folders the server listed, in its own
    /// order: the list a stored folder id resolves against
    /// (`TabSelection::from_subsonic_folder_id`).
    #[must_use]
    pub fn subsonic_music_folder_ids(&self) -> Vec<String> {
        self.subsonic_runtime
            .folders
            .iter()
            .map(|folder| folder.id.clone())
            .collect()
    }

    /// The index of the Subsonic Music folder `folder_id` sits at, in the
    /// server's own order: the library index a destination or a find addresses
    /// that folder by, or `None` while the server no longer lists it.
    #[must_use]
    pub fn subsonic_folder_index(&self, folder_id: &str) -> Option<usize> {
        self.subsonic_runtime
            .folders
            .iter()
            .position(|folder| folder.id == folder_id)
    }

    /// Whether the committed Subsonic setup holds a client, so its Music
    /// reads and fetches can run: the Service's own version of the Emby
    /// client snapshot's presence gate.
    #[must_use]
    pub fn subsonic_music_client_ready(&self) -> bool {
        self.subsonic_runtime.gate.committed.is_some()
    }

    /// The albums the folder `folder_id`'s Music cache votes for `artist`, in
    /// the folder listing's order: the id-based target a row addresses an
    /// artist grouping by, since an artist is a tag-voted display name rather
    /// than a folder the server lists.
    ///
    /// A folder whose albums are not listed answers none, as the Music tree's
    /// artist row names no target while its collection holds no album.
    #[must_use]
    pub fn subsonic_artist_album_ids(&self, folder_id: &str, artist: &str) -> Vec<String> {
        let artist = artist.to_lowercase();
        self.subsonic_folder_album_artists(folder_id)
            .filter(|(_, voted)| voted.to_lowercase() == artist)
            .map(|(album_id, _)| album_id)
            .collect()
    }

    /// Each album `folder_id` listed, paired with the artist name the Music
    /// cache voted for it: the one join from an album to its artist, since a
    /// Subsonic artist is a tag-voted display name rather than a folder the
    /// server lists. An album no loaded listing voted for is left out.
    pub(in crate::app) fn subsonic_folder_album_artists<'a>(
        &'a self,
        folder_id: &str,
    ) -> impl Iterator<Item = (String, &'a String)> + 'a {
        let cache = &self.album_artist_cache;
        self.subsonic_music
            .folder_album_ids(folder_id)
            .into_iter()
            .filter_map(move |album_id| {
                cache
                    .get(&music_key(MusicService::Subsonic, &album_id))
                    .map(|artist| (album_id, artist))
            })
    }

    /// The TV Latest root the restored position landed on, as the Latest strip
    /// captures it: the library id and its root rows, when the library is a TV
    /// library sitting one level deep in its Latest mode.
    #[must_use]
    pub fn tv_latest_root_after_restore(
        &self,
        index: usize,
    ) -> Option<(String, Vec<mbv_queue::QueueItem>)> {
        let tab = self.libs.get(index)?;
        let level = tab.nav_stack.last()?;
        let is_latest_root = tab.library.collection_type == "tvshows"
            && tab.nav_stack.len() == 1
            && tab.tv_content_mode == Some(mbv_queue::TvContentMode::Latest);
        is_latest_root.then(|| {
            (
                tab.library.id.clone(),
                level
                    .items
                    .iter()
                    .cloned()
                    .map(|item| mbv_queue::QueueItem::Emby(Box::new(item)))
                    .collect(),
            )
        })
    }

    /// The browse level the Emby library at `index` currently shows, or `None`
    /// before the library opens.
    #[must_use]
    pub fn emby_library_level(&self, index: usize) -> Option<&mbv_ui_model::browse::BrowseLevel> {
        self.libs.get(index)?.nav_stack.last()
    }

    /// The identifier of the item the Emby library at `index` rests its cursor
    /// on in its open level: the activated album after a wholesale nav-stack
    /// replacement, else the row the persistence holds.
    #[must_use]
    pub fn emby_library_resting_item_id(&self, index: usize) -> Option<String> {
        let level = self.emby_library_level(index)?;
        level
            .items
            .get(level.resting().cursor())
            .map(|item| item.id.clone())
    }

    /// Every Emby library tab's index, Service id, and collection type, in tab
    /// order: the identity a navigation target resolves against, without the
    /// tab's own state travelling with it.
    #[must_use]
    pub fn emby_library_identities(&self) -> Vec<(usize, String, String)> {
        self.libs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                (
                    index,
                    tab.library.id.clone(),
                    tab.library.collection_type.clone(),
                )
            })
            .collect()
    }

    /// The collection type the Emby library at `index` serves, or `None` when no
    /// tab sits there.
    #[must_use]
    pub fn emby_library_collection_type(&self, index: usize) -> Option<&str> {
        self.libs
            .get(index)
            .map(|tab| tab.library.collection_type.as_str())
    }

    /// A copy of the series detail cached for `series_id`, if its cards are
    /// fetched.
    #[must_use]
    pub fn series_detail_snapshot(
        &self,
        series_id: &str,
    ) -> Option<mbv_ui_model::browse::SeriesDetail> {
        self.series_detail_cache.get(series_id).cloned()
    }

    /// The browse identity of the Emby library at `index`: how deep its nav
    /// stack is, the open level's browse facts, and whether it holds a
    /// feed/home-video group state. `None` when no tab sits there.
    #[must_use]
    pub fn emby_library_level_facts(&self, index: usize) -> Option<BrowseLevelFacts> {
        let tab = self.libs.get(index)?;
        let level = tab.nav_stack.last().map(|level| BrowseLevelIdentity {
            parent_id: level.parent_id.clone(),
            letter_filter: level.letter_filter.as_ref().map(|filter| filter.index),
            sort_by: level.sort_by.clone(),
            sort_order: level.sort_order.clone(),
            unplayed_only: level.unplayed_only,
            loading: level.loading,
            tv_content_mode: level.tv_content_mode.clone(),
        });
        Some(BrowseLevelFacts {
            depth: tab.nav_stack.len(),
            level,
            has_feed_home_video: tab.feed_home_video.is_some(),
        })
    }

    /// Whether the root level of the Emby library at `index` paints as
    /// loading, with no root answering `false`.
    #[must_use]
    pub fn emby_library_root_loading(&self, index: usize) -> bool {
        self.libs
            .get(index)
            .and_then(|tab| tab.nav_stack.first())
            .is_some_and(|root| root.loading)
    }

    /// The feed/home-video group state of the Emby library at `index`.
    #[must_use]
    pub fn emby_library_feed_home_video(
        &self,
        index: usize,
    ) -> Option<&mbv_ui_model::feed::FeedHomeVideoState> {
        self.libs.get(index)?.feed_home_video.as_ref()
    }

    /// The selected TV content mode of the Emby library at `index`: the level's
    /// own choice first, then the library's last chosen mode.
    #[must_use]
    pub fn emby_library_tv_content_mode(&self, index: usize) -> Option<&mbv_queue::TvContentMode> {
        let tab = self.libs.get(index)?;
        tab.nav_stack
            .last()
            .and_then(|level| level.tv_content_mode.as_ref())
            .or(tab.tv_content_mode.as_ref())
    }

    /// Whether `row` addresses a row of the Emby library's current feed/home
    /// video group or browse level.
    #[must_use]
    pub fn emby_library_row_in_range(&self, index: usize, row: usize) -> bool {
        let Some(tab) = self.libs.get(index) else {
            return false;
        };
        if self.is_feed_home_video_group_view(index) {
            return tab
                .feed_home_video
                .as_ref()
                .is_some_and(|state| row < state.selected_len());
        }
        tab.nav_stack
            .last()
            .is_some_and(|level| row < level.items.len())
    }

    /// Whether the Emby library at `index` exists.
    #[must_use]
    pub fn emby_library_exists(&self, index: usize) -> bool {
        index < self.libs.len()
    }

    /// How many Emby library tabs the catalog holds.
    #[must_use]
    pub fn emby_library_count(&self) -> usize {
        self.libs.len()
    }

    /// The Audiobookshelf libraries, in tab order.
    #[must_use]
    pub fn audiobookshelf_libraries(&self) -> &[mbv_audiobookshelf::AudiobookshelfLibrary] {
        &self.audiobookshelf_libraries
    }

    /// The one Audiobookshelf library at `index`.
    #[must_use]
    pub fn audiobookshelf_library(
        &self,
        index: usize,
    ) -> Option<&mbv_audiobookshelf::AudiobookshelfLibrary> {
        self.audiobookshelf_libraries.get(index)
    }

    /// The Audiobookshelf browse state of the library at `index`.
    #[must_use]
    pub fn audiobookshelf_browse_state(&self, index: usize) -> Option<&AudiobookshelfBrowseState> {
        self.audiobookshelf_browse.get(index)
    }

    /// The Audiobookshelf book browse state of the library at `index`.
    #[must_use]
    pub fn audiobookshelf_book_browse_state(
        &self,
        index: usize,
    ) -> Option<&AudiobookshelfBookBrowseState> {
        self.audiobookshelf_book_browse.get(index)
    }

    /// The chapters cached for one Audiobookshelf book, as the last detail
    /// fetch left them: absolute seconds on the merged timeline. `None` when
    /// no detail fetch landed for that book.
    #[must_use]
    pub fn audiobookshelf_book_chapters(
        &self,
        library_item_id: &str,
    ) -> Option<&[AudiobookshelfChapter]> {
        self.audiobookshelf_book_browse
            .iter()
            .find_map(|browse| browse.detail_cache.get(library_item_id))
            .map(|(chapters, _)| chapters.as_slice())
    }

    /// The Feeds tab state: subscriptions and their entries.
    #[must_use]
    pub fn feeds_state(&self) -> &FeedTabState {
        &self.feed_tab
    }

    /// The local queue's projected view, as a UI-state reset leaves it: a
    /// Client's test asserts what the reset kept and what it rewrote through
    /// the same view the Client projects.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn local_queue_view_for_test(&self) -> &crate::app::QueueView {
        &self.local_view
    }

    /// The resting cursor of `level`'s browse level in `index`'s Emby
    /// library: the position the shell's own browse state holds, which the
    /// panel's owner selection is re-pointed from. `None` for a library or a
    /// level that is not open.
    ///
    /// A level-indexed read has no production caller, so it stays a test
    /// seam (design D4b rule 5).
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn emby_library_level_cursor_for_test(&self, index: usize, level: usize) -> Option<usize> {
        Some(
            self.libs
                .get(index)?
                .nav_stack
                .get(level)?
                .resting()
                .cursor(),
        )
    }

    /// The retained Audiobookshelf book states, one per stored library, as a
    /// landed catalog leaves them.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn audiobookshelf_book_states_for_test(&self) -> &[AudiobookshelfBookBrowseState] {
        &self.audiobookshelf_book_browse
    }

    /// The overlay request the core holds for its Client to mount, as a
    /// Client's own action left it: whether one is pending, and which.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn pending_overlay_request_for_test(
        &self,
    ) -> Option<&mbv_ui_model::overlay::OverlayRequest> {
        self.pending_overlay.as_ref()
    }

    /// The retained Audiobookshelf browse states, one per stored library, as
    /// a UI-state reset leaves them.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn audiobookshelf_browse_states_for_test(
        &self,
    ) -> &[mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseState] {
        &self.audiobookshelf_browse
    }
}
