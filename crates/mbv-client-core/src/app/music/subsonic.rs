//! The Subsonic Music lookups: the folder list the server answered, the
//! folder's readiness, and the join from an album to the artist the Music
//! cache voted for it (design D6).

use crate::app::App;
use crate::app::music::music_key;
use mbv_music_model::{MusicLibraryRef, MusicService};

impl App {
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

    /// The neutral identity of the Subsonic Music folder at `folder_idx`, or
    /// `None` when the server lists no folder there. The folder id is the
    /// library id the folder's cache keys and its queue items carry.
    #[must_use]
    pub fn subsonic_music_library_ref(&self, folder_idx: usize) -> Option<MusicLibraryRef> {
        Some(MusicLibraryRef {
            service: MusicService::Subsonic,
            library_id: self.subsonic_runtime.folders.get(folder_idx)?.id.clone(),
        })
    }

    /// The name `getMusicFolders` listed for the folder at `folder_idx`: the
    /// name the library route table is read with (design D12).
    pub(in crate::app::music) fn subsonic_folder_name(&self, folder_idx: usize) -> String {
        self.subsonic_runtime
            .folders
            .get(folder_idx)
            .and_then(|folder| folder.name.clone())
            .unwrap_or_default()
    }
}
