use crate::app::PlayOrigin;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::{App, PendingQueueAction, ReplacementExecutor, RoutedReplacementPrep};
use mbv_emby_model::EmbyItem;
use mbv_ui_model::ui_util::natural_sort_key;
use rand::seq::SliceRandom;

fn sort_playable_items(items: &mut Vec<EmbyItem>) {
    items.retain(|item| !item.is_folder);
    items.sort_by_key(|item| natural_sort_key(item.sort_key()));
}

/// The bare album ids of the rows a Client resolved: the album fan-out
/// addresses each album by its id alone.
fn album_ids(albums: Vec<EmbyItem>) -> Vec<String> {
    albums.into_iter().map(|album| album.id).collect()
}

/// The playable items of `album_ids`, each album in its own non-folder,
/// natural track order and concatenated in the caller's album order: the
/// fan-out the album play and the album enqueue both run. An album the fetch
/// fails on answers its error, and the caller reports it.
///
/// # Panics
///
/// Panics when the Emby client lock is poisoned.
pub(in crate::app) fn album_track_items(
    client: &mbv_emby::EmbyClient,
    album_ids: &[String],
) -> Result<Vec<EmbyItem>, mbv_emby::EmbyError> {
    let mut items = Vec::new();
    for album_id in album_ids {
        let mut album_items = client.get_all_playable_recursive(album_id)?;
        sort_playable_items(&mut album_items);
        items.extend(album_items);
    }
    Ok(items)
}

/// The playable items under `folder_id`. `videos_only` keeps stray Audio items
/// (theme songs) out of a TV library's fetch.
pub(in crate::app) fn fetch_folder_items(
    client: &mbv_emby::EmbyClient,
    folder_id: &str,
    videos_only: bool,
) -> Result<Vec<EmbyItem>, mbv_emby::EmbyError> {
    let mut items = if videos_only {
        client.get_all_videos_recursive(folder_id)
    } else {
        client.get_all_playable_recursive(folder_id)
    }?;
    items.retain(|item| !item.is_folder);
    Ok(items)
}

impl App {
    /// Shuffle from the generic Emby browser's component-resolved selected
    /// item (task 5.3d, Emby browser shuffle decoupling). `EmbyLibraryContent`
    /// resolved the item at its component-local cursor; when that item is a
    /// folder the folder itself is shuffled, otherwise the current browse
    /// level's parent is shuffled (falling back to the library id exactly as
    /// the legacy shuffle path did). The folder target comes from the supplied item,
    /// never from re-reading `BrowseLevel.cursor`.
    pub fn shuffle_play_selected(&mut self, lib_idx: usize, item: &EmbyItem) {
        let explicit_folder = item.is_folder.then_some(item.id.clone());
        self.shuffle_play_target(lib_idx, explicit_folder);
    }

    /// Shared explicit-target tail for both shuffle entry points. `explicit_folder`
    /// is the folder id to shuffle when the caller already knows the selected
    /// item is a folder (the typed browser path supplies it from the
    /// component-resolved item); when `None`, the current browse level's
    /// parent is shuffled, falling back to the library id.
    pub(in crate::app) fn shuffle_play_target(
        &mut self,
        lib_idx: usize,
        explicit_folder: Option<String>,
    ) {
        // Defensive bounds check; the shell also
        // derives a fresh `lib_idx`, so a synchronous tab change can race in).
        if lib_idx >= self.libs.len() {
            return;
        }
        let parent_id = if let Some(id) = explicit_folder {
            id
        } else {
            let lib = &self.libs[lib_idx];
            lib.nav_stack
                .last()
                .map_or_else(|| lib.library.id.clone(), |l| l.parent_id.clone())
        };
        // Delegate to the same fetch the context menu's Shuffle action uses
        // (`ContextAction::ShuffleFolder` -> `shuffle_folder`), rather than
        // duplicating this logic against `get_all_videos_recursive`, which
        // only requests Episode/Movie/Video types and so silently excludes
        // Audio -- Ctrl+S on a music album (all-Audio contents) always
        // fetched zero items and reported "Nothing to shuffle" even though
        // the album had playable tracks, while the context menu (already on
        // `get_all_playable_recursive`, which includes Audio) worked fine.
        self.shuffle_folder(Some(lib_idx), &parent_id);
    }

    /// Expands the focused artist's ordered album leaves into one playable
    /// sequence. Each album is normalized with the same non-folder filtering
    /// and natural track ordering as the existing folder effects; concatenating
    /// those results preserves album/tree order without replacing the queue per
    /// album.
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub fn play_music_albums(&mut self, albums: Vec<EmbyItem>, shuffle: bool) {
        self.play_music_albums_routed(&album_ids(albums), shuffle, PlayOrigin::NavContext);
    }

    /// [`App::play_music_albums`] for an aggregate destination
    /// (`aggregate-libraries` design D7): `lib_idx` is the member library the
    /// sequence's first album belongs to, so the album fan-out takes that
    /// member's route, never the destination lead's.
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub fn play_music_albums_in_library(
        &mut self,
        lib_idx: usize,
        albums: Vec<EmbyItem>,
        shuffle: bool,
    ) {
        self.play_music_albums_routed(&album_ids(albums), shuffle, PlayOrigin::Library(lib_idx));
    }

    /// The album fan-out both album play entry points and the Music seam's
    /// album target run: every album's playable tracks in one replacement.
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub(in crate::app) fn play_music_albums_routed(
        &mut self,
        album_ids: &[String],
        shuffle: bool,
        origin_lib: PlayOrigin,
    ) {
        let Some(client) = self.emby_client() else {
            self.flash(
                "Emby is unavailable".into(),
                crate::app::dispatch::notify::ToastSeverity::Warning,
            );
            return;
        };
        let fetched = {
            let client = client.lock().unwrap();
            album_track_items(&client, album_ids)
        };
        let mut items = match fetched {
            Ok(items) => items,
            Err(e) => {
                self.flash(format!("Couldn't load folder: {e}"), ToastSeverity::Error);
                return;
            }
        };
        if items.is_empty() {
            self.flash(
                if shuffle {
                    "Nothing to shuffle"
                } else {
                    "Nothing to play"
                }
                .into(),
                ToastSeverity::Error,
            );
            return;
        }
        let source = if shuffle {
            items.shuffle(&mut rand::rng());
            mbv_queue::QueueSource::Shuffle
        } else {
            mbv_queue::QueueSource::Unknown
        };
        // Keep the Library focused: `play_items_routed` only moves focus when
        // the caller is not already in the Library panel. The replacement
        // runs at once (user request 2026-11-27: no confirmation stands
        // before a queue replacement).
        let action = PendingQueueAction::PlayItems {
            items,
            start_idx: 0,
            source,
        };
        self.request_queue_replacement(
            action,
            ReplacementExecutor::Routed(RoutedReplacementPrep::MusicAlbums, origin_lib),
        );
    }

    /// Play one artist's fetched tracks from the top (emby-favourites design
    /// D8): the tracks arrive in album, disc, and track order from the
    /// Client's own synchronous `ArtistIds` fetch, and the queue is replaced
    /// with them — shuffled first when `shuffle` is set, so the randomness
    /// stays the core's and a Client needs no random source of its own. The
    /// GUI Library's favourite artist Play All and Shuffle run this; the TUI's
    /// artist page keeps its own album walk.
    pub fn play_artist_tracks_from_start(&mut self, mut tracks: Vec<EmbyItem>, shuffle: bool) {
        let source = if shuffle {
            tracks.shuffle(&mut rand::rng());
            mbv_queue::QueueSource::Shuffle
        } else {
            mbv_queue::QueueSource::Album
        };
        self.play_items_routed(tracks, 0, source, PlayOrigin::NavContext);
    }

    /// `collection_type` is the source library's Emby collection type; it
    /// labels the replacement with `QueueSource::Collection`. The source is
    /// set inside the action the executor carries, never here.
    pub(in crate::app) fn play_folder(
        &mut self,
        folder_id: &str,
        collection_type: String,
        origin_lib: PlayOrigin,
    ) {
        self.play_folder_gated(folder_id, collection_type, origin_lib);
    }

    /// The folder play every Client runs (add-gui-library-panel): the
    /// replacement runs at once, so no caller needs to pick a confirm path
    /// any more (user request 2026-11-27).
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub fn play_folder_gated(
        &mut self,
        folder_id: &str,
        collection_type: String,
        origin_lib: PlayOrigin,
    ) {
        let Some(client) = self.emby_client() else {
            self.flash(
                "Emby is unavailable".into(),
                crate::app::dispatch::notify::ToastSeverity::Warning,
            );
            return;
        };
        let client = client.lock().unwrap();
        match client.get_all_playable_recursive(folder_id) {
            Ok(mut items) => {
                sort_playable_items(&mut items);
                if items.is_empty() {
                    drop(client);
                    self.flash("Nothing to play".into(), ToastSeverity::Error);
                    return;
                }
                drop(client);
                let action = PendingQueueAction::PlayItems {
                    items,
                    start_idx: 0,
                    source: mbv_queue::QueueSource::Collection { collection_type },
                };
                self.request_queue_replacement(
                    action,
                    ReplacementExecutor::Routed(RoutedReplacementPrep::Folder, origin_lib),
                );
            }
            Err(e) => {
                drop(client);
                self.flash(format!("Couldn't load folder: {e}"), ToastSeverity::Error);
            }
        }
    }

    pub(in crate::app) fn is_tvshows_library(&self, lib_idx: usize) -> bool {
        self.libs[lib_idx].library.collection_type == "tvshows"
    }

    /// Whether the given Emby library is a tvshows library. The index
    /// arrives explicitly from the shuffle chain (`shuffle_play_selected` /
    /// `execute_context_action` pass the library the folder was reached
    /// through), so this no longer reads the selected tab. Bounds-misses
    /// return false (defensive; never substitute library zero).
    pub(in crate::app) fn active_lib_is_tvshows(&self, lib_idx: usize) -> bool {
        lib_idx < self.libs.len() && self.is_tvshows_library(lib_idx)
    }

    /// Shuffle `folder_id`'s playable items into the queue. `lib_idx` is the
    /// library the folder was reached through when the caller knows it: a row
    /// menu passes the row's own library, so one row menu runs one action on
    /// every screen. `None` is a row whose screen names no library (Home,
    /// Feeds), which keeps the broad playable-items fetch and the navigation
    /// context's route. An unknown library never makes the shuffle a no-op: a
    /// menu entry that plays must reach the epoch the pinned window reads.
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub(in crate::app) fn shuffle_folder(&mut self, lib_idx: Option<usize>, folder_id: &str) {
        // TV libraries shuffle from a video-only fetch (Episode/Movie/Video)
        // so a season/series shuffle can't pull in stray Audio items (e.g.
        // theme songs); every other library type keeps the broader
        // playable-items fetch used for enqueue/play-all, which does
        // include Audio (needed for music libraries -- see the bug this
        // replaced).
        let is_tvshows = lib_idx.is_some_and(|lib_idx| self.active_lib_is_tvshows(lib_idx));
        let Some(client) = self.emby_client() else {
            self.flash(
                "Emby is unavailable".into(),
                crate::app::dispatch::notify::ToastSeverity::Warning,
            );
            return;
        };
        let client = client.lock().unwrap();
        match fetch_folder_items(&client, folder_id, is_tvshows) {
            Ok(mut items) => {
                if items.is_empty() {
                    drop(client);
                    self.flash("Nothing to shuffle".into(), ToastSeverity::Error);
                    return;
                }
                items.shuffle(&mut rand::rng());
                drop(client);
                self.request_queue_replacement(
                    PendingQueueAction::PlayItems {
                        items,
                        start_idx: 0,
                        source: mbv_queue::QueueSource::Shuffle,
                    },
                    ReplacementExecutor::Routed(
                        RoutedReplacementPrep::ShuffleFolder,
                        PlayOrigin::from_library(lib_idx),
                    ),
                );
            }
            Err(e) => {
                drop(client);
                self.flash(format!("Couldn't load folder: {e}"), ToastSeverity::Error);
            }
        }
    }
}
