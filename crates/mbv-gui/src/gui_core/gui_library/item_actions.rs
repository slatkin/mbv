//! The GUI Library panel's item actions: the detail, album, shuffle, play,
//! and enqueue entries the commands call, and the item lookups they share.
//!
//! Each step reads and writes the GUI Client's own state, so it takes the
//! `App` and that state explicitly and the GUI core's `impl GuiCore` block
//! hands it both (design D4): the item lookups the projections also read stay
//! free functions, so no caller needs a GUI core for a plain read. The Music
//! destination's own artist and album actions are the `music` child module's,
//! re-exported here so every caller keeps naming this module's one surface.

mod music;

use mbv_client_core::PlayOrigin;
use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicAlbum, MusicService};
use mbv_queue::FeedEntry;
use mbv_ui_model::context_menu::AudiobookshelfMenuTarget;
use mbv_ui_model::ui_util::is_playable;
use mbv_ui_msg::QueueInsertAt;

pub(crate) use self::music::music_row_destination;
use self::music::{enqueue_artist, play_artist};
pub(in crate::gui_core::gui_library) use self::music::{
    enqueue_music_row, load_music_album_tracks, member_holding_album, play_artist_track,
    play_music_row,
};
use super::GuiGroupAlbums;
use super::dispatch::GuiQueueAnchor;
use super::music::{GuiMusicArtistPagePick, MusicRowTarget};
use super::podcasts_projection::GuiPodcastEpisodeId;
use super::request::GuiSectionRequest;
use super::tabs::MusicDestination;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// One GUI Library row's resolved menu target (add-gui-library-panel design
/// D2): the destination's own identity, so the shared builders pick the
/// standard action set for the row and a chosen entry runs against the row the
/// frame painted, never against a cursor.
pub(in crate::gui_core::gui_library) enum GuiLibraryMenuTarget {
    /// An Emby Library destination row (Music, Shows, or a plain Emby
    /// library), with the library its item resolves in.
    Library { lib_idx: usize, item: EmbyItem },
    /// A Music row of the destination `dest` (add-subsonic-service design D2,
    /// D3): the album or the track `target` names, which the destination's own
    /// album store holds. A Music row is a neutral row, so it resolves here
    /// and never through `library_item`.
    Music {
        dest: MusicDestination,
        target: MusicRowTarget,
    },
    /// A Home Emby row: its item, and whether it is a Continue Watching row,
    /// whose menu adds the Continue Watching removal.
    Home {
        item: EmbyItem,
        continue_watching: bool,
    },
    /// An Emby item no destination and no Home section names: a Global Search
    /// hit's row. Its press names no library and no Home section, so it runs
    /// the library-less Emby row's menu and actions.
    EmbyItem { item: EmbyItem },
    /// An Audiobookshelf row: a Podcasts episode or an Audiobooks book.
    Audiobookshelf(AudiobookshelfMenuTarget),
    /// A Feeds row.
    Feed(FeedEntry),
    /// A Filesystem Folders-view row (change `filesystem-item-rename-delete`,
    /// task 4.1, design D4 item 2): the folder `dir` inside the added library
    /// root `library_root`, or the track `track_id` inside it when the row is
    /// a track row. `dest` is the destination whose view painted the row.
    FilesystemFolder {
        dest: MusicDestination,
        library_root: String,
        dir: String,
        track_id: Option<String>,
    },
    /// A Home Filesystem row (change `filesystem-item-rename-delete`, task
    /// 4.3, design D4 item 5): the queued Filesystem track the row names,
    /// whose menu offers Play, Enqueue, and — when the eligibility gate
    /// answers a target — Rename and Delete.
    FilesystemHome(mbv_queue::FilesystemQueueItem),
}

impl GuiCore {
    /// Show `item_id` in the Hero (design D2, D13; gui-collection-dropdown
    /// design D11): the album the window content picked becomes the
    /// selection's pick — one checked group's kept pick, which the launch
    /// file saves, or the session's union pick while All or several groups
    /// are checked. An id the current Service data does not hold leaves the
    /// Hero's item as it was, because the frame that carried the id is stale.
    pub(super) fn show_gui_library_detail(&mut self, item_id: &str) {
        show_library_detail(&mut self.app, &mut self.gui, item_id);
    }

    /// Open an album node (design D5, D7): the shared album-track fetch fills
    /// the cache the tracklist reads, and it is a no-op once the cache holds
    /// the album.
    pub(super) fn open_gui_library_album(&mut self, dest: MusicDestination, album_id: String) {
        match dest.service {
            MusicService::Emby => self.app.fetch_album_tracks(album_id),
            // A Subsonic and a Filesystem album's tracklist comes from the
            // destination's own album loader, which reads the Service's folder.
            MusicService::Subsonic | MusicService::Filesystem => {
                load_music_album_tracks(&mut self.app, &self.gui, dest, vec![album_id]);
            }
        }
    }

    /// Show the Music album `album_id` of `dest` in the Hero (design D2;
    /// add-subsonic-service design D3): an Emby destination takes the Emby
    /// item path, and any other Service's album must sit in that destination's
    /// own album store. An id the store does not hold leaves the Hero as it was.
    pub(super) fn show_gui_music_album(&mut self, dest: MusicDestination, album_id: &str) {
        match dest.service {
            MusicService::Emby => {
                show_library_detail(&mut self.app, &mut self.gui, album_id);
                return;
            }
            MusicService::Subsonic | MusicService::Filesystem => {}
        }
        if !music_row_known(
            &self.app,
            &self.gui,
            dest,
            &MusicRowTarget::Album(album_id.to_owned()),
        ) {
            super::log_stale_library_item("showAlbum", album_id);
            return;
        }
        pick_music_album(&mut self.app, &mut self.gui, dest, album_id.to_owned());
    }

    /// Select a Music track leaf in the tree of `dest`: opens its album in the
    /// Hero and highlights that exact track row in both the tree and the Hero
    /// tracklist.
    pub(super) fn show_gui_music_track(
        &mut self,
        dest: MusicDestination,
        album_id: &str,
        track_id: &str,
    ) {
        let resolved_dest = match dest.service {
            MusicService::Emby => {
                let resolved_lib = library_item(&self.app, &self.gui, album_id)
                    .map(|(lib_idx, _)| lib_idx)
                    .or_else(|| album_member_library(&self.app, &self.gui, album_id));
                let Some(lib_idx) = resolved_lib else {
                    super::log_stale_library_item("showTrack", track_id);
                    return;
                };
                let lead = super::aggregate::destination_of(&self.app, lib_idx).unwrap_or(lib_idx);
                MusicDestination::emby(lead)
            }
            MusicService::Subsonic | MusicService::Filesystem => {
                if !music_row_known(
                    &self.app,
                    &self.gui,
                    dest,
                    &MusicRowTarget::Album(album_id.to_owned()),
                ) {
                    super::log_stale_library_item("showTrack", track_id);
                    return;
                }
                dest
            }
        };
        pick_music_track(
            &mut self.app,
            &mut self.gui,
            resolved_dest,
            album_id.to_owned(),
            track_id.to_owned(),
        );
    }

    /// Play the artist whose albums are `album_ids` (design D8;
    /// gui-music-artist-page design D2): the albums the window content's union
    /// holds, in their given order, through the Music seam's album fan-out —
    /// with shuffle on for Shuffle artist, whose queue replacement the explicit
    /// Library shuffle skips the replace-confirm for (the saved-playlist prompt
    /// still gates the replacement). Ids the store no longer holds are skipped.
    pub(super) fn play_gui_artist(
        &mut self,
        dest: MusicDestination,
        album_ids: &[String],
        shuffle: bool,
    ) {
        play_artist(&mut self.app, &self.gui, dest, album_ids, shuffle);
    }

    /// Show the artist's page in the Hero (gui-music-artist-page design D1,
    /// D2): the page pick replaces any earlier entry of the destination, the
    /// artist page's album track loads start through the Service's own load,
    /// and navigation is stamped as an album pick stamps it, so the pick move
    /// warms no neighbour art. The pick names the collection whose artist list
    /// paints the row (change `tree-accordion-library-roots` design D5), so the
    /// page loads only that collection's albums. An artist the collection does
    /// not hold still stores: the projection test is the one rule that drops the
    /// page, and its album list then loads nothing.
    pub(super) fn show_gui_artist_page(
        &mut self,
        dest: MusicDestination,
        pick: GuiMusicArtistPagePick,
    ) {
        self.gui
            .music_artist_pages
            .entry(dest)
            .or_default()
            .set(pick);
        let album_ids = super::projection::artist_page_album_ids(&self.app, &self.gui, dest);
        load_music_album_tracks(&mut self.app, &self.gui, dest, album_ids);
        self.app.stamp_navigation();
    }

    /// Add the artist whose albums are `album_ids` to the queue
    /// (gui-music-artist-page design D2): the Music seam's album append, which
    /// concatenates each album's playable tracks in the caller's order, ahead
    /// of the slot `at` names (`gui-native-drag-and-drop` design D12).
    pub(super) fn enqueue_gui_artist(
        &mut self,
        dest: MusicDestination,
        album_ids: &[String],
        at: QueueInsertAt,
    ) {
        let GuiQueueAnchor::Resolved(before) = self.gui_queue_insert_before(at) else {
            return;
        };
        enqueue_artist(&mut self.app, &self.gui, dest, album_ids, before);
    }

    /// Play the artist page's track `track_id` (gui-music-artist-page design
    /// D4), inside the first album's own member library.
    pub(super) fn play_gui_artist_track(
        &mut self,
        dest: MusicDestination,
        album_ids: &[String],
        track_id: &str,
    ) {
        play_artist_track(&mut self.app, &self.gui, dest, album_ids, track_id);
    }

    /// Play the Music row `target` of `dest` (add-subsonic-service design D2,
    /// D12): the album fan-out or the row's track through `App::play_music`,
    /// inside the album's own member library.
    pub(super) fn play_gui_music_row(&mut self, dest: MusicDestination, target: &MusicRowTarget) {
        play_music_row(&mut self.app, &self.gui, dest, target, false);
    }

    /// Add the Music row `target` of `dest` to the queue (add-subsonic-service
    /// design D2, D12), through `App::enqueue_music`, ahead of the slot `at`
    /// names (`gui-native-drag-and-drop` design D12).
    pub(super) fn add_gui_music_row_to_queue(
        &mut self,
        dest: MusicDestination,
        target: &MusicRowTarget,
        at: QueueInsertAt,
    ) {
        let GuiQueueAnchor::Resolved(before) = self.gui_queue_insert_before(at) else {
            return;
        };
        enqueue_music_row(&mut self.app, &self.gui, dest, target, before);
    }

    /// Play the item (design D8), as the GUI Library's explicit play: the
    /// populated-queue replace-confirm is skipped — it is a TUI overlay the
    /// GUI Client never paints, so a play gated behind it was swallowed and
    /// the Hero's Play button did nothing over a populated queue. An album
    /// (folder) replaces the queue with its whole playable content through
    /// the shared folder path; a track replaces the queue with the album's
    /// cached playable tracks in disc/track order starting at the selected
    /// track when autoload is on (the library playback policy's autoload
    /// rule, through the same cache the add path reads), and otherwise takes
    /// the shared select-item path.
    pub(super) fn play_gui_library_item(&mut self, lib_idx: usize, item: EmbyItem) {
        play_library_item(&mut self.app, &self.gui, lib_idx, item);
    }

    /// Add the item to the queue (design D8), with the library playback
    /// policy's autoload rule applied to this one route: a track whose album
    /// the track cache holds queues that album's cached playable tracks in
    /// disc/track order starting at the selected track when autoload is on,
    /// and only the selected track when it is off. Every other item — an
    /// album, a folder, an item the cache does not hold — takes the shared
    /// add path unchanged. The TUI's own add paths keep their per-item
    /// appends; only the GUI Library's add applies the rule. The add enters
    /// ahead of the slot `at` names (`gui-native-drag-and-drop` design D12).
    pub(super) fn add_gui_library_item_to_queue(&mut self, item_id: &str, at: QueueInsertAt) {
        let GuiQueueAnchor::Resolved(before) = self.gui_queue_insert_before(at) else {
            return;
        };
        add_library_item(&mut self.app, &self.gui, item_id, before);
    }
}

/// Show `item_id` in the Hero (design D2, D13; gui-collection-dropdown design
/// D11): one checked group's kept pick, or the session's union pick while All
/// or several groups are checked. An album pick ends the library's artist
/// page (gui-music-artist-page design D1): the page entry leaves first, also
/// when the pick itself is unchanged, so a press on the album the page hides
/// still ends the page. A Music album is one of the Service's neutral rows, so
/// the album store names its library when `library_item` resolves none
/// (add-subsonic-service design D2, D3).
fn show_library_detail(app: &mut App, gui: &mut GuiClientState, item_id: &str) {
    let resolved = library_item(app, gui, item_id)
        .map(|(lib_idx, item)| (lib_idx, item.id))
        .or_else(|| {
            album_member_library(app, gui, item_id).map(|lib_idx| (lib_idx, item_id.to_string()))
        });
    let Some((lib_idx, item_id)) = resolved else {
        super::log_stale_library_item("showDetail", item_id);
        return;
    };
    // The pick lives on the destination's lead, which the Music projection
    // reads; an aggregate's album belongs to a member that may not be the lead.
    let lib_idx = super::aggregate::destination_of(app, lib_idx).unwrap_or(lib_idx);
    // The resolved row is an Emby one, so the destination it names is Emby's
    // (add-subsonic-service design D3).
    let dest = MusicDestination::emby(lib_idx);
    pick_music_album(app, gui, dest, item_id);
}

/// Make `item_id` the destination's kept album (change
/// `tree-accordion-library-roots` design D9): one album for each Music
/// destination, whatever collection holds it. The pick ends the destination's
/// artist page first, also when the pick itself is unchanged, and it drops the
/// launch entry's picks, so a kept album the library loses falls back to the
/// first album of the first collection rather than to an older entry's.
fn pick_music_album(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    item_id: String,
) {
    gui.music_artist_pages.remove(&dest);
    gui.music_launch_albums.remove(&dest);
    gui.music_track_picks.remove(&(dest, item_id.clone()));
    let unchanged = gui
        .music_kept_albums
        .get(&dest)
        .is_some_and(|pick| pick.resolve(|kept| kept == &item_id).is_some());
    if unchanged {
        return;
    }
    gui.music_kept_albums.entry(dest).or_default().set(item_id);
    // A pick move is library navigation: it closes the image warm gate, so
    // fast arrow traffic warms no neighbour art (the TUI's own rule).
    app.stamp_navigation();
}

/// Make `album_id` the destination's kept album and highlight `track_id` in
/// both the tree and the Hero tracklist.
fn pick_music_track(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    album_id: String,
    track_id: String,
) {
    gui.music_artist_pages.remove(&dest);
    gui.music_launch_albums.remove(&dest);
    let album_unchanged = gui
        .music_kept_albums
        .get(&dest)
        .is_some_and(|pick| pick.resolve(|kept| kept == &album_id).is_some());
    let track_unchanged = gui
        .music_track_picks
        .get(&(dest, album_id.clone()))
        .is_some_and(|picked| picked == &track_id);
    gui.music_track_picks
        .insert((dest, album_id.clone()), track_id);
    if !album_unchanged {
        gui.music_kept_albums.entry(dest).or_default().set(album_id);
    }
    if !album_unchanged || !track_unchanged {
        app.stamp_navigation();
    }
}

/// Play `item` as the GUI Library's explicit play (design D8): the row menu's
/// bare Play entry reaches it through the row's own destination path.
pub(in crate::gui_core::gui_library) fn play_library_item(
    app: &mut App,
    _gui: &GuiClientState,
    lib_idx: usize,
    item: EmbyItem,
) {
    // A music artist row plays its tracks, never its folder (emby-favourites
    // design D8): the `ArtistIds` fetch replaces the queue, so no path sends
    // `ParentId=<artist id>`.
    if is_music_artist(&item) {
        super::favourites::play_favourite_artist(app, &item.id, false);
        return;
    }
    if item.is_folder {
        let Some(ct) = app
            .emby_library_collection_type(lib_idx)
            .map(str::to_string)
        else {
            return;
        };
        app.play_folder_gated(&item.id, ct, PlayOrigin::Library(lib_idx));
        return;
    }
    if !is_playable(&item) {
        return;
    }
    let autoload = app.autoload_enabled();
    if autoload
        && let Some(album_id) = track_album_id(app, &item.id)
        && let Some((tracks, start_idx)) = app.resolve_playable_album_tracks(&album_id, &item.id)
    {
        app.play_items_routed(
            tracks,
            start_idx,
            mbv_queue::QueueSource::Album,
            PlayOrigin::Library(lib_idx),
        );
        return;
    }
    app.select_item(lib_idx, item);
}

/// Add the item to the queue with the Library's autoload rule (design D8),
/// ahead of the resolved `before` anchor (`gui-native-drag-and-drop` design
/// D12), which every tail below takes.
pub(in crate::gui_core::gui_library) fn add_library_item(
    app: &mut App,
    gui: &GuiClientState,
    item_id: &str,
    before: Option<u64>,
) {
    let Some((lib_idx, item)) = library_item(app, gui, item_id) else {
        super::log_stale_library_item("addToQueue", item_id);
        return;
    };
    // A music artist row appends its tracks, never its folder (emby-favourites
    // design D8).
    if is_music_artist(&item) {
        super::favourites::enqueue_favourite_artist(app, lib_idx, &item.id, before);
        return;
    }
    let autoload = app.autoload_enabled();
    if item.is_folder || !is_playable(&item) || !autoload {
        app.enqueue_lib_item(lib_idx, item, before);
        return;
    }
    let Some(album_id) = track_album_id(app, &item.id) else {
        app.enqueue_lib_item(lib_idx, item, before);
        return;
    };
    let Some((tracks, start_idx)) = app.resolve_playable_album_tracks(&album_id, &item.id) else {
        app.enqueue_lib_item(lib_idx, item, before);
        return;
    };
    // The autoload block enters as one append in disc/track order, with
    // the admission checks and tail append the shared plural path runs.
    let tracks = tracks.into_iter().skip(start_idx).collect();
    app.enqueue_lib_items(lib_idx, tracks, before);
}

/// Whether `item` is a music artist row (emby-favourites design D8): the
/// `/Artists` listing's `MusicArtist` item a favourite artist row carries.
/// Only the favourites store holds such an item as a row — the Music tree's
/// artist rows are groupings over albums — so the artist path keys on the
/// item's own type, never on the row's destination.
pub(in crate::gui_core::gui_library) fn is_music_artist(item: &EmbyItem) -> bool {
    item.item_type == "MusicArtist"
}

/// The album whose cached tracklist holds `track_id` (design D5): the
/// tracklist a track row and the Hero's tracklist paint, keyed by the
/// album the open-album command fetched it for. `None` when no cached
/// tracklist holds the id — the add falls back to the single item.
pub(in crate::gui_core::gui_library) fn track_album_id(
    app: &App,
    track_id: &str,
) -> Option<String> {
    app.album_of_cached_track(track_id)
}

/// The item a command names, with the library it belongs to: the favourites
/// store of a library whose destination paints favourites (a Shows tree, a
/// feed-view tree, or the plain library's summary panel), then the plain Emby
/// libraries' root lists, then the navigation levels the TUI also loads, then
/// the Shows Recent fetch's landed rows, then the picked album's cached tracks
/// (design D5, row 8.1, D9; emby-favourites design D6). The Music album store
/// holds the Service's neutral rows (add-subsonic-service design D2, D3), so a
/// Music target resolves through its own `MusicLibraryRef`, never here
/// (add-subsonic-service task 3.9).
pub(crate) fn library_item(
    app: &App,
    gui: &GuiClientState,
    item_id: &str,
) -> Option<(usize, EmbyItem)> {
    for (lib_idx, lib) in app.emby_libraries().iter().enumerate() {
        // The favourites store resolves an id while that library's destination
        // paints its favourites (emby-favourites design D6): a Shows tree (which
        // always shows its Favourites section), a feed-view tree's Favourites
        // band (change `homevideos-grouped-tree-view` design D2), or the plain
        // library's summary panel `Favourites` tab (change
        // `library-summary-panel` design D4). A Music tree artist row whose id
        // equals a favourite artist's id therefore still resolves no item in
        // All.
        if paints_library_favourites(app, lib_idx)
            && let Some(item) = super::favourites::favourites_item(gui, &lib.library.id, item_id)
        {
            return Some((lib_idx, item));
        }
        let emby_root =
            || super::emby::stored_emby_root_items(gui, lib_idx).find(|item| item.id == item_id);
        let browsed = || {
            lib.nav_stack
                .iter()
                .rev()
                .find_map(|level| level.items.iter().find(|item| item.id == item_id))
        };
        // A Shows Recent row names one of the library's latest episodes, and
        // only its own fetch's landed rows hold that list (design D9).
        let shows_new = || {
            gui.shows_new
                .get(&lib.library.id)
                .into_iter()
                .flat_map(GuiSectionRequest::items)
                .find(|item| item.id == item_id)
        };
        // A feed-view (homevideos) row paints from the feed state's cached
        // selections, which no other store holds.
        let feed_video = || super::emby::feed_cached_video(app, lib_idx, item_id);
        if let Some(item) = emby_root()
            .or_else(browsed)
            .or_else(shows_new)
            .or_else(feed_video)
        {
            return Some((lib_idx, item.clone()));
        }
        // A series tree row names a season or an episode, which only the
        // cached series details hold (design D14).
        if let Some(item) = shows_tree_item(app, item_id) {
            return Some((lib_idx, item));
        }
    }
    // A tracklist row names a track of the picked album, and only an Emby
    // library tab holds one. The album's own member library decides the route
    // an aggregate destination's play or add takes (`aggregate-libraries`
    // design D7), so the store's album lists resolve it; the navigation tab
    // stays the fallback for an album the store does not hold.
    let track = app.cached_album_track(item_id)?;
    let lib_idx =
        album_member_library(app, gui, &track.album_id).or_else(|| app.context_menu_lib_idx())?;
    Some((lib_idx, track.clone()))
}

/// Whether `lib_idx`'s destination paints the library's favourites beside its
/// main list or tree (emby-favourites design D6; change
/// `library-summary-panel` design D4): a Shows tree, a feed-view tree's
/// Favourites band, or the plain library's summary panel.
fn paints_library_favourites(app: &App, lib_idx: usize) -> bool {
    app.emby_library_collection_type(lib_idx) == Some("tvshows")
        || app.is_feed_home_video_library(lib_idx)
        || super::emby_projection::summary::panel_offers_favourites(app, lib_idx)
}

/// The member library whose loaded album list holds `album_id`, when the GUI
/// store knows it: the destination an aggregate destination's album belongs
/// to (`aggregate-libraries` design D7).
fn album_member_library(app: &App, gui: &GuiClientState, album_id: &str) -> Option<usize> {
    if album_id.is_empty() {
        return None;
    }
    (0..app.emby_libraries().len()).find(|&lib_idx| {
        stored_albums(gui, MusicDestination::emby(lib_idx)).any(|album| album.id == album_id)
    })
}

/// Whether the destination's own album store holds an album `target` names
/// (add-subsonic-service design D3): a row a repaint dropped names nothing, so
/// its menu, play, and enqueue change nothing. An artist row names every album
/// it groups, so the store settling it on one of them is enough.
pub(in crate::gui_core::gui_library) fn music_row_known(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    target: &MusicRowTarget,
) -> bool {
    let album_ids = target.album_ids();
    super::aggregate::music_members(app, dest)
        .into_iter()
        .any(|member| {
            stored_albums(gui, member).any(|album| album_ids.contains(&album.id.as_str()))
        })
}

/// The Audiobookshelf menu target a Library row's id names, or `None`
/// when no Audiobookshelf store holds it: a book the published catalog
/// carries, or a podcast episode whose `(show id, episode id)` identity
/// decodes and resolves across the podcast browse states.
pub(in crate::gui_core::gui_library) fn audiobookshelf_target(
    app: &App,
    item_id: &str,
) -> Option<AudiobookshelfMenuTarget> {
    let book = app.audiobookshelf_book_states().iter().any(|state| {
        state
            .books
            .iter()
            .any(|book| book.library_item_id == item_id)
    });
    if book {
        return Some(AudiobookshelfMenuTarget::Book {
            library_item_id: item_id.to_string(),
        });
    }
    let episode = GuiPodcastEpisodeId::decode(item_id)?;
    let known = app.audiobookshelf_browse_states().iter().any(|state| {
        state
            .episode_by_identity(episode.library_item_id(), episode.episode_id())
            .is_some()
    });
    known.then(|| AudiobookshelfMenuTarget::Episode {
        library_item_id: episode.library_item_id().to_string(),
        episode_id: episode.episode_id().to_string(),
    })
}

/// The season or episode a Shows tree row names (design D14): the cached
/// series details hold both.
pub(in crate::gui_core::gui_library) fn shows_tree_item(
    app: &App,
    item_id: &str,
) -> Option<EmbyItem> {
    app.series_detail_item(item_id)
}

/// The albums the GUI store loaded for the Music destination's selected
/// groups, as the Service's neutral rows (add-subsonic-service design D2, D3).
pub(in crate::gui_core::gui_library) fn stored_albums(
    gui: &GuiClientState,
    dest: MusicDestination,
) -> impl Iterator<Item = &MusicAlbum> {
    gui.music_albums
        .get(&dest)
        .into_iter()
        .flat_map(|groups| groups.values())
        .filter_map(|state| match state {
            GuiGroupAlbums::Loaded(albums) => Some(albums.iter()),
            GuiGroupAlbums::Loading | GuiGroupAlbums::Failed => None,
        })
        .flatten()
}
