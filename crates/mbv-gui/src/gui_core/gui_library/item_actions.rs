//! The GUI Library panel's item actions: the detail, album, shuffle, play,
//! and enqueue entries the commands call, and the item lookups they share.
//!
//! Each step reads and writes the GUI Client's own state, so it takes the
//! `App` and that state explicitly and the GUI core's `impl GuiCore` block
//! hands it both (design D4): the item lookups the projections also read stay
//! free functions, so no caller needs a GUI core for a plain read.

use mbv_client_core::MusicTarget;
use mbv_client_core::PlayOrigin;
use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicAlbum, MusicKey, MusicLibraryRef};
use mbv_queue::{FeedEntry, ServiceKind};
use mbv_ui_model::context_menu::AudiobookshelfMenuTarget;
use mbv_ui_model::music_grouping::ArtistKey;
use mbv_ui_model::ui_util::{is_playable, sort_audio_tracks};

use super::GuiGroupAlbums;
use super::collection::GuiCollectionSet;
use super::music::MusicRowTarget;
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
    /// An Audiobookshelf row: a Podcasts episode or an Audiobooks book.
    Audiobookshelf(AudiobookshelfMenuTarget),
    /// A Feeds row.
    Feed(FeedEntry),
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
            ServiceKind::Emby => self.app.fetch_album_tracks(album_id),
            ServiceKind::Subsonic | ServiceKind::Audiobookshelf => {
                load_music_album_tracks(&mut self.app, dest, vec![album_id]);
            }
        }
    }

    /// Show the Music album `album_id` of `dest` in the Hero (design D2;
    /// add-subsonic-service design D3): an Emby destination takes the Emby
    /// item path, and any other Service's album must sit in that destination's
    /// own album store. An id the store does not hold leaves the Hero as it was.
    pub(super) fn show_gui_music_album(&mut self, dest: MusicDestination, album_id: &str) {
        if dest.service == ServiceKind::Emby {
            show_library_detail(&mut self.app, &mut self.gui, album_id);
            return;
        }
        if !music_row_known(&self.gui, dest, &MusicRowTarget::Album(album_id.to_owned())) {
            super::log_stale_library_item("showAlbum", album_id);
            return;
        }
        pick_music_album(&mut self.app, &mut self.gui, dest, album_id.to_owned());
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
    /// warms no neighbour art. A key the union does not hold still stores: the
    /// union test in the projection is the one rule that drops the page, and
    /// its album list then loads nothing.
    pub(super) fn show_gui_artist_page(&mut self, dest: MusicDestination, artist_key: ArtistKey) {
        self.gui.music_artist_pages.insert(dest, artist_key);
        let album_ids = super::projection::artist_page_album_ids(&self.app, &self.gui, dest);
        load_music_album_tracks(&mut self.app, dest, album_ids);
        self.app.stamp_navigation();
    }

    /// Add the artist whose albums are `album_ids` to the queue
    /// (gui-music-artist-page design D2): the Music seam's album append, which
    /// concatenates each album's playable tracks in the caller's order.
    pub(super) fn enqueue_gui_artist(&mut self, dest: MusicDestination, album_ids: &[String]) {
        enqueue_artist(&mut self.app, &self.gui, dest, album_ids);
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
    /// design D2, D12), through `App::enqueue_music`.
    pub(super) fn add_gui_music_row_to_queue(
        &mut self,
        dest: MusicDestination,
        target: &MusicRowTarget,
    ) {
        enqueue_music_row(&mut self.app, &self.gui, dest, target);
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
    /// appends; only the GUI Library's add applies the rule.
    pub(super) fn add_gui_library_item_to_queue(&mut self, item_id: &str) {
        add_library_item(&mut self.app, &self.gui, item_id);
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
    // A Favourites row's pick is the list's own (emby-favourites design D6):
    // it never writes the Music pick, so pressing All finds the album the
    // Music list showed.
    if super::library_view::paints_favourites(gui, lib_idx) {
        if !super::favourites::select_favourites_row(app, gui, lib_idx, &item_id) {
            super::log_stale_library_item("showDetail", &item_id);
        }
        return;
    }
    // The pick lives on the destination's lead, which the Music projection
    // reads; an aggregate's album belongs to a member that may not be the lead.
    let lib_idx = super::aggregate::destination_of(app, lib_idx).unwrap_or(lib_idx);
    // The resolved row is an Emby one, so the destination it names is Emby's
    // (add-subsonic-service design D3).
    let dest = MusicDestination::emby(lib_idx);
    pick_music_album(app, gui, dest, item_id);
}

/// Make `item_id` the destination's picked album (gui-collection-dropdown
/// design D11): one checked group's kept pick, or the session's union pick
/// while All or several groups are checked. The pick ends the destination's
/// artist page first, also when the pick itself is unchanged.
fn pick_music_album(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    item_id: String,
) {
    gui.music_artist_pages.remove(&dest);
    let single_group = match super::projection::effective_music_set(app, gui, dest).as_ref() {
        GuiCollectionSet::Checked(keys) if keys.len() == 1 => Some(keys[0].clone()),
        _ => None,
    };
    if let Some(group_id) = single_group {
        let key = (dest, group_id);
        if gui.library_picks.get(&key) == Some(&item_id) {
            return;
        }
        gui.library_picks.insert(key, item_id);
    } else {
        if gui.music_union_picks.get(&dest) == Some(&item_id) {
            return;
        }
        gui.music_union_picks.insert(dest, item_id);
    }
    // A pick move is library navigation: it closes the image warm gate, so
    // fast arrow traffic warms no neighbour art (the TUI's own rule).
    app.stamp_navigation();
}

/// Play the artist whose albums are `album_ids` (design D8;
/// gui-music-artist-page design D2): the albums in the caller's order, through
/// the Music seam's album fan-out, shuffled when `shuffle` is set.
fn play_artist(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
    shuffle: bool,
) {
    let command = if shuffle {
        "shuffleArtist"
    } else {
        "playArtist"
    };
    let dest = artist_destination(app, gui, dest, album_ids);
    let Some(library) = music_library(app, dest, command) else {
        return;
    };
    if album_ids.is_empty() {
        super::log_ignored_library_command(
            command,
            format_args!("the album ids name no album the Service data holds"),
        );
        return;
    }
    app.play_music(&library, MusicTarget::Albums(album_ids.to_vec()), shuffle);
}

/// Add the artist whose albums are `album_ids` to the queue
/// (gui-music-artist-page design D2): the albums in the caller's order, through
/// the Music seam's album append.
fn enqueue_artist(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
) {
    let dest = artist_destination(app, gui, dest, album_ids);
    let Some(library) = music_library(app, dest, "addArtistToQueue") else {
        return;
    };
    if album_ids.is_empty() {
        super::log_ignored_library_command(
            "addArtistToQueue",
            format_args!("the album ids name no album the Service data holds"),
        );
        return;
    }
    app.enqueue_music(&library, MusicTarget::Albums(album_ids.to_vec()), false);
}

/// Play the Music row `target` of `dest` (add-subsonic-service design D12):
/// the album fan-out, or the row's track, through `App::play_music` inside the
/// album's own member library. `shuffle` reorders an album fan-out only, as
/// the intent's own contract states.
pub(in crate::gui_core::gui_library) fn play_music_row(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    target: &MusicRowTarget,
    shuffle: bool,
) {
    let dest = music_row_destination(app, gui, dest, target);
    let Some(library) = music_library(app, dest, "play") else {
        return;
    };
    let Some(target) = intent_target(app, dest, target, "play") else {
        return;
    };
    app.play_music(&library, target, shuffle);
}

/// Add the Music row `target` of `dest` to the queue (add-subsonic-service
/// design D12), through `App::enqueue_music` inside the album's own member
/// library.
pub(in crate::gui_core::gui_library) fn enqueue_music_row(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    target: &MusicRowTarget,
) {
    let dest = music_row_destination(app, gui, dest, target);
    let Some(library) = music_library(app, dest, "addToQueue") else {
        return;
    };
    let Some(target) = intent_target(app, dest, target, "addToQueue") else {
        return;
    };
    app.enqueue_music(&library, target, false);
}

/// The destination a Music row plays inside (add-subsonic-service design D3;
/// `aggregate-libraries` design D7): the member library whose album store
/// holds the row's album, so an aggregate destination's lead never decides the
/// route. A row whose album no store holds keeps `dest`, and the row lookup
/// then reports the staleness.
pub(crate) fn music_row_destination(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    target: &MusicRowTarget,
) -> MusicDestination {
    stored_album_destination(app, gui, dest, target.album_id()).unwrap_or(dest)
}

/// The destination an artist's album list plays inside (design D7): the first
/// album's own member library, which is where the fan-out's sequence starts,
/// so an aggregate destination's lead never decides the route. A list no store
/// holds keeps `dest`.
fn artist_destination(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
) -> MusicDestination {
    album_ids
        .iter()
        .find_map(|album_id| stored_album_destination(app, gui, dest, album_id))
        .unwrap_or(dest)
}

/// Start the track loads of `album_ids` for the destination `dest`
/// (gui-music-artist-page design D3; change `add-subsonic-service` design D13):
/// the core's bounded, deduplicated Emby fan-out, or the Service's own album
/// loads, one per album. A destination that names no library starts nothing.
pub(in crate::gui_core::gui_library) fn load_music_album_tracks(
    app: &mut App,
    dest: MusicDestination,
    album_ids: Vec<String>,
) {
    match dest.service {
        ServiceKind::Emby => app.request_albums_tracks(album_ids),
        ServiceKind::Subsonic => {
            let Some(library) = dest.library_ref(app) else {
                return;
            };
            for album_id in album_ids {
                app.music_fetch_album_tracks(&library, &album_id);
            }
        }
        // The Audiobookshelf Service holds no Music album to load.
        ServiceKind::Audiobookshelf => {}
    }
}

/// The member library whose album store holds `album_id`, as the destination
/// the row's play or add routes through (`aggregate-libraries` design D7): the
/// store keys every album under its own member, so the album's entry names the
/// library. `None` when no member of `dest` holds the album.
fn stored_album_destination(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_id: &str,
) -> Option<MusicDestination> {
    super::aggregate::members(app, dest.lib_idx)
        .iter()
        .map(|&lib_idx| dest.with_library_index(lib_idx))
        .find(|member| stored_albums(gui, *member).any(|album| album.id == album_id))
}

/// The library the Music destination names, or `None` when its Service's
/// catalog holds no such library: a stale destination logs and changes
/// nothing (add-subsonic-service design D3).
fn music_library(
    app: &App,
    dest: MusicDestination,
    command: &'static str,
) -> Option<MusicLibraryRef> {
    let library = dest.library_ref(app);
    if library.is_none() {
        super::log_ignored_library_command(
            command,
            format_args!(
                "the destination {:?}:{} names no library the Service holds",
                dest.service, dest.lib_idx
            ),
        );
    }
    library
}

/// The seam target a Music row names (add-subsonic-service design D12): an
/// album by its id, the artist row's albums in their order, or the track
/// sequence the row plays. A track of an Emby destination resolves through the
/// album's cached playable tracklist — the whole album from the track on when
/// the library playback policy's autoload rule is on, and the one track
/// otherwise — and a track of a Subsonic destination names its album and start
/// track, because its queue items are built from the album's folder listing
/// rather than from a cached `EmbyItem` list. A track whose album the cache
/// does not hold logs and answers nothing.
fn intent_target(
    app: &App,
    dest: MusicDestination,
    target: &MusicRowTarget,
    command: &'static str,
) -> Option<MusicTarget> {
    match target {
        MusicRowTarget::Album(album_id) => Some(MusicTarget::Albums(vec![album_id.clone()])),
        // An artist row fans out over its albums, as the artist page's own
        // Play, Shuffle, and Enqueue do (gui-music-artist-page design D2).
        MusicRowTarget::Artist(album_ids) => Some(MusicTarget::Albums(album_ids.clone())),
        // A Subsonic track row plays its album from the named track (design
        // D12), so no cached tracklist is needed.
        MusicRowTarget::Track { album_id, track_id } if dest.service == ServiceKind::Subsonic => {
            Some(MusicTarget::AlbumTrack {
                album_id: album_id.clone(),
                track_id: track_id.clone(),
            })
        }
        MusicRowTarget::Track { album_id, track_id } => {
            let Some((tracks, start_idx)) = app.resolve_playable_album_tracks(album_id, track_id)
            else {
                super::log_ignored_library_command(
                    command,
                    format_args!("the album {album_id} holds no cached playable tracklist"),
                );
                return None;
            };
            if app.autoload_enabled() {
                return Some(MusicTarget::Tracks { tracks, start_idx });
            }
            let track = tracks.into_iter().nth(start_idx)?;
            Some(MusicTarget::Tracks {
                tracks: vec![track],
                start_idx: 0,
            })
        }
    }
}

/// Play the artist page's track `track_id` (gui-music-artist-page design
/// D4): the sequence is each album's cached playable tracks in `album_ids`
/// order, every album sorted in disc and track order, concatenated, and
/// playback starts at the track through the shared artist-tracks play path,
/// inside the first album's own member library. An album the cache does not
/// hold yet adds nothing to the sequence — its miss logs and the
/// concatenation continues; only a `track_id` the sequence does not hold logs
/// and plays nothing.
pub(in crate::gui_core::gui_library) fn play_artist_track(
    app: &mut App,
    gui: &GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
    track_id: &str,
) {
    let dest = artist_destination(app, gui, dest, album_ids);
    let Some(library) = music_library(app, dest, "playArtistTrack") else {
        return;
    };
    // A Subsonic track row plays its album from that track (change
    // `add-subsonic-service` design D12): the listing that holds the track
    // names the album, and the Service builds the sequence from the album's
    // own folder listing.
    if library.service == ServiceKind::Subsonic {
        play_subsonic_artist_track(app, &library, album_ids, track_id);
        return;
    }
    let mut tracks: Vec<EmbyItem> = Vec::new();
    for album_id in album_ids {
        let Some(cached) = app.album_tracks(album_id) else {
            super::log_ignored_library_command(
                "playArtistTrack",
                format_args!("the album {album_id} holds no cached tracklist"),
            );
            continue;
        };
        let mut album_tracks: Vec<EmbyItem> = cached
            .iter()
            .filter(|track| is_playable(track))
            .cloned()
            .collect();
        sort_audio_tracks(&mut album_tracks);
        tracks.extend(album_tracks);
    }
    let Some(start_idx) = tracks.iter().position(|track| track.id == track_id) else {
        super::log_ignored_library_command(
            "playArtistTrack",
            format_args!("the track {track_id} is not in the page's cached tracks"),
        );
        return;
    };
    app.play_music(&library, MusicTarget::Tracks { tracks, start_idx }, false);
}

/// Play a Subsonic artist page's track (change `add-subsonic-service` design
/// D12): the album whose cached listing holds `track_id` is the one the play
/// starts in, so the sequence is that album's tracks in disc and track order
/// from the named track. A track no listing holds logs and plays nothing.
fn play_subsonic_artist_track(
    app: &mut App,
    library: &MusicLibraryRef,
    album_ids: &[String],
    track_id: &str,
) {
    let album_id = album_ids.iter().find(|album_id| {
        app.music_album_tracks(&MusicKey {
            service: ServiceKind::Subsonic,
            id: (*album_id).clone(),
        })
        .iter()
        .any(|track| track.id == track_id)
    });
    let Some(album_id) = album_id else {
        super::log_ignored_library_command(
            "playArtistTrack",
            format_args!("the track {track_id} is not in the page's album listings"),
        );
        return;
    };
    app.play_music(
        library,
        MusicTarget::AlbumTrack {
            album_id: album_id.clone(),
            track_id: track_id.to_string(),
        },
        false,
    );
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

/// Add the item to the queue with the Library's autoload rule (design D8).
pub(in crate::gui_core::gui_library) fn add_library_item(
    app: &mut App,
    gui: &GuiClientState,
    item_id: &str,
) {
    let Some((lib_idx, item)) = library_item(app, gui, item_id) else {
        super::log_stale_library_item("addToQueue", item_id);
        return;
    };
    // A music artist row appends its tracks, never its folder (emby-favourites
    // design D8).
    if is_music_artist(&item) {
        super::favourites::enqueue_favourite_artist(app, lib_idx, &item.id);
        return;
    }
    let autoload = app.autoload_enabled();
    if item.is_folder || !is_playable(&item) || !autoload {
        app.enqueue_lib_item(lib_idx, item);
        return;
    }
    let Some(album_id) = track_album_id(app, &item.id) else {
        app.enqueue_lib_item(lib_idx, item);
        return;
    };
    let Some((tracks, start_idx)) = app.resolve_playable_album_tracks(&album_id, &item.id) else {
        app.enqueue_lib_item(lib_idx, item);
        return;
    };
    // The autoload block enters as one append in disc/track order, with
    // the admission checks and tail append the shared plural path runs.
    let tracks = tracks.into_iter().skip(start_idx).collect();
    app.enqueue_lib_items(lib_idx, tracks);
}

/// Whether `item` is a music artist row (emby-favourites design D8): the
/// `/Artists` listing's `MusicArtist` item a favourite artist row carries.
/// Only the Favourites list holds such an item as a row — the Music tree's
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

/// The item a command names, with the library it belongs to: the library's
/// Favourites list while its view is Favourites, then the plain Emby
/// libraries' root lists, then the navigation levels the TUI also loads, then
/// the Shows New fetch's landed rows, then the picked album's cached tracks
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
        // The favourites store resolves an id only while that library's
        // active view is Favourites (emby-favourites design D6): a Music tree
        // artist row whose id equals a favourite artist's id therefore still
        // resolves no item in All.
        if super::library_view::paints_favourites(gui, lib_idx)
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
        // A Shows New row names one of the library's latest episodes, and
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
        let feed_video = || {
            app.emby_library_feed_home_video(lib_idx)
                .into_iter()
                .flat_map(|state| state.items.values().flatten())
                .find(|item| item.id == item_id)
        };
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
    gui: &GuiClientState,
    dest: MusicDestination,
    target: &MusicRowTarget,
) -> bool {
    let album_ids = target.album_ids();
    stored_albums(gui, dest).any(|album| album_ids.iter().any(|id| *id == album.id))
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
