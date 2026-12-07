//! The Subsonic queue row's "Go to Library" entry and its resolution (change
//! `add-subsonic-service`, design D13).
//!
//! A queued Subsonic track carries the folder, group, album, and track ids it
//! was listed under, so the landing resolves from the item alone: no catalog
//! fetch, no ancestor round trip. The core settles the tab on the item's own
//! folder and holds the landing for the Client, which presents the album and
//! selects the track in it. A folder the server no longer lists names no
//! destination, so it raises the library error and leaves the active tab and
//! the selection unchanged (spec `item-library-navigation`, *The folder is
//! gone*).

use crate::app::state::events::MusicLanding;
use crate::app::{App, ContextAction, ContextMenuEntry, LibEvent, TabSelection};
use mbv_queue::SubsonicQueueItem;

impl App {
    /// Push the one entry a Subsonic queue row's menu offers besides the
    /// queue's own Shuffle and removal entries (design D13). The entry carries
    /// the row's own facts, so the landing names the row the menu was opened
    /// on whatever the cursor does afterwards.
    pub(in crate::app) fn push_subsonic_queue_context_actions(
        entries: &mut Vec<ContextMenuEntry>,
        track: &SubsonicQueueItem,
    ) {
        Self::push_context_action(
            entries,
            "Go to Library",
            ContextAction::SubsonicGoToLibrary {
                library_id: track.library_id.clone(),
                group_id: track.group_id.clone(),
                album_id: track.album_id.clone(),
                track_id: track.track_id.clone(),
            },
        );
    }

    /// Resolve "Go to Library" for a queued Subsonic track (design D13): the
    /// item's `library_id` names its folder, so the tab settles on that
    /// folder's Music destination and the landing is held for the Client,
    /// which presents the album and selects its track. A folder the server no
    /// longer lists raises the library error and leaves the active tab, the
    /// selection, and any held landing unchanged.
    pub(in crate::app) fn navigate_to_subsonic_music(
        &mut self,
        library_id: &str,
        group_id: &str,
        album_id: &str,
        track_id: &str,
    ) {
        let Some(folder_index) = self
            .subsonic_music_folder_ids()
            .iter()
            .position(|listed| listed == library_id)
        else {
            let _ = self.channels.lib_tx.send(LibEvent::Error(
                "The folder that holds this track is no longer listed".into(),
            ));
            return;
        };
        let position = TabSelection::SubsonicLibrary(folder_index).to_position_with_counts(
            self.libs.len(),
            self.audiobookshelf_libraries.len(),
            self.feeds_tab_pos(),
        );
        self.set_library_tab(position);
        self.music_landing = Some(MusicLanding {
            folder_index,
            library_id: library_id.to_string(),
            group_id: group_id.to_string(),
            album_id: album_id.to_string(),
            track_id: track_id.to_string(),
        });
    }
}
