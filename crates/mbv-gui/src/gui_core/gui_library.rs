//! The GUI Library panel's Client-core half (add-gui-library-panel design D2,
//! D5): the semantic commands the window content sends, the public `App` entry
//! that applies each one, the Music collection store beside it, and the Music
//! projection the window content paints. The window content sends intent, and
//! every entry calls the existing `App` action for it. The TUI Client never
//! calls any of them.

mod aggregate;
pub(crate) mod artist_lookup;
mod artwork;
mod audiobooks;
mod audiobooks_projection;
pub(crate) mod client_events;
mod collection;
mod collection_command;
mod destination;
pub(crate) mod emby;
mod emby_aggregate;
pub(crate) mod emby_projection;
pub(crate) mod ensure;
mod entry_list;
mod favourites;
mod feeds;
mod feeds_projection;
mod hero_facts;
mod home;
mod item_actions;
mod item_menu;
mod launch;
mod library_view;
mod list_notice;
mod list_sort;
pub(crate) mod marks;
mod music;
mod neutral_common;
pub(crate) mod podcasts;
mod podcasts_projection;
mod projection;
pub(crate) mod refresh;
mod request;
mod rows_in_view;
mod search;
pub(crate) mod section;
mod shows;
mod shows_aggregate;
pub(crate) mod shows_open_loads;
pub(crate) mod shows_projection;
pub(crate) mod store;
#[cfg(test)]
pub(crate) use self::aggregate::{GuiEmbyDestination, destination_of, emby_destinations, members};
#[cfg(test)]
pub(crate) use self::aggregate::{music_destination_of, music_members, subsonic_destinations};
mod tabs;
mod tv;

pub use self::artwork::{
    GuiLibraryArtwork, GuiRowArt, GuiRowMediaKind, GuiRowSource, artist_rows_in_view_id,
};
pub use self::audiobooks::GuiAudiobooksSelection;
pub use self::audiobooks_projection::{
    GuiAudiobooksChapterRow, GuiAudiobooksHero, GuiAudiobooksProjection, GuiAudiobooksRow,
    GuiAudiobooksWorkspace,
};
pub use self::collection::{
    ALL_KEY, GuiCollectionEntry, GuiCollectionNoun, GuiCollectionSelection, GuiCollectionSet,
    GuiCollectionTarget, GuiCollections, GuiDateOrder, compare_gui_date_order,
};
use self::collection_command::CollectionOp;
use self::emby::GuiEmbyFeedCollectionSite;
pub use self::emby::GuiEmbyLibrarySelection;
pub(crate) use self::emby::GuiEmbyRootItems;
pub(crate) use self::emby::emby_feed_wants_target_in_set;
use self::emby_aggregate::GuiEmbyAggregateCollectionSite;
pub use self::emby_projection::{
    GuiEmbyHero, GuiEmbyProjection, GuiEmbyRow, GuiEmbyRowKind, GuiHeroHeart,
};
pub use self::entry_list::{GuiEntryListProjection, GuiEntryRow};
pub use self::favourites::GuiFavouritesProjection;
pub(crate) use self::favourites::apply_favourite_change;
#[cfg(test)]
pub(crate) use self::favourites::{FavouritesFetch, favourites_fetch};
use self::feeds::GuiFeedsCollectionSite;
pub use self::feeds::GuiFeedsSelection;
#[cfg(test)]
pub(crate) use self::feeds::feeds_picked_entry;
#[cfg(test)]
pub(crate) use self::feeds::{feeds_effective_set, feeds_entries};
#[cfg(test)]
pub(crate) use self::feeds_projection::feeds_projection;
pub use self::feeds_projection::{GuiFeedEntryId, GuiFeedsHero, GuiFeedsProjection, GuiFeedsRow};
pub use self::hero_facts::{
    GuiHeroCastMember, GuiHeroFactLabel, GuiHeroFactRow, GuiHeroFacts, GuiHeroPill,
    hero_facts_abs_book, hero_facts_abs_episode, hero_facts_emby, hero_facts_feed,
    hero_facts_queue, hero_facts_series,
};
pub use self::home::{
    GuiArtShape, GuiHomeHero, GuiHomeItemRow, GuiHomeLibraryTarget, GuiHomeProjection, GuiHomeRow,
    GuiHomeRowId, GuiHomeRowKind,
};
#[cfg(test)]
pub(crate) use self::item_actions::{library_item, music_row_destination};
pub use self::item_menu::{GuiLibraryMenuItem, GuiLibraryMenuRow, GuiLibraryRowMenu};
pub use self::launch::GuiLaunchOpen;
#[cfg(test)]
pub(crate) use self::launch::presented_destinations;
pub use self::list_sort::{GuiListSort, GuiListSortFrame, GuiSortTarget};
#[cfg(test)]
pub(crate) use self::list_sort::{list_sort, set_list_sort};
pub use self::marks::GuiPlayheadMarks;
pub use self::music::MusicRowTarget;

use self::podcasts::GuiPodcastsCollectionSite;

pub use self::library_view::GuiLibraryView;
#[cfg(test)]
pub(crate) use self::library_view::library_view;
pub use self::podcasts::GuiPodcastsSelection;
pub use self::podcasts_projection::{
    GuiPodcastEpisodeId, GuiPodcastsHero, GuiPodcastsProjection, GuiPodcastsRow,
};
#[cfg(test)]
pub(crate) use self::projection::music_artist_row_art;
pub use self::projection::{
    GuiMusicAlbum, GuiMusicArtist, GuiMusicArtistPage, GuiMusicHero, GuiMusicHeroSubject,
    GuiMusicProjection, GuiMusicTrack, GuiMusicTrackTotal,
};
pub(crate) use self::request::GuiSectionRequest;
pub(crate) use self::rows_in_view::queue_in_view_row_fetches;
pub(crate) use self::search::GuiSearchStore;
pub use self::search::{GuiSearchProjection, GuiSearchRow};
#[cfg(test)]
pub(crate) use self::shows::refetch_shows_new;
pub(crate) use self::shows_open_loads::GuiShowsOpenInView;

/// The collection selector for `target` (test seam): the dropdown's entries
/// and checked state, as the frame builds them. The build itself stays the
/// module's own, so a test reads the same selector the projections read.
#[cfg(test)]
pub(crate) fn collections_for_test(
    app: &App,
    gui: &crate::gui_core::gui_client_state::GuiClientState,
    target: GuiCollectionTarget,
) -> GuiCollections {
    self::collection_command::collections(app, gui, target)
}
pub use self::shows_projection::{
    GuiShowsEpisodeRow, GuiShowsHero, GuiShowsProjection, GuiShowsRow, GuiShowsSeasonNode,
    GuiShowsSeasonPill, GuiShowsSeries, GuiShowsWorkspace,
};
pub(crate) use self::store::GuiGroupAlbums;
use self::store::GuiMusicCollectionSite;
#[cfg(test)]
pub(crate) use self::store::install_library_collection;
pub use self::tabs::{GuiDestinationKind, GuiLibraryTab, GuiLibraryTabs, MusicDestination};
#[cfg(test)]
pub(crate) use self::tabs::{
    active_destination as gui_active_destination, library_tabs as gui_library_tabs,
};
pub use self::tv::GuiTvShowsSelection;

use mbv_ui_model::settings::PanelFocus;

use crate::gui_core::GuiCore;
use mbv_client_core::App;

/// The Library list whose rows a `RowsInView` set names (gui-delineated-rows
/// design D7): the destination list the ids belong to, so the core resolves
/// each id against its own data. It lives beside the command because the
/// window's `PointerList` is not visible to the core, and its Tracklist and
/// Workspace arms carry no thumbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GuiRowArtScope {
    /// The Home flat list's item rows.
    Home,
    /// A plain Emby library's list rows.
    Emby,
    /// The Music list's artist rows.
    Music,
    /// The Shows All list's series rows.
    ShowsSeries,
    /// The Shows New list's flat episode rows.
    ShowsNew,
    /// The Shows Upcoming list's flat premiere rows.
    ShowsUpcoming,
    /// The Favourites list's rows (emby-favourites design D6), whichever Emby
    /// destination paints that view.
    Favourites,
    /// The Podcasts list's episode rows.
    Podcasts,
    /// The Audiobooks list's book rows.
    Audiobooks,
    /// The Feeds list's entry rows.
    Feeds,
}

/// What a press on a Library row asks for (design D2, D12): the three verbs a
/// row's keys, its hover controls, and the Hero's actions share, so one
/// command shape serves every destination's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GuiRowVerb {
    /// Show the row in the Hero.
    Select,
    /// Play the row, replacing the queue under the Owner's admission rule.
    Play,
    /// Add the row to the queue.
    Queue,
}

/// The destination list a row belongs to (design D2, D12): the list that
/// painted the row and the library it addresses, so a row act resolves against
/// the row's own provider and never against whichever destination is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GuiRowDestination {
    /// The Shows All or New list of the TV library at `lib_idx`.
    Shows { lib_idx: usize },
    /// A plain Emby library's list.
    Emby { lib_idx: usize },
    /// The Audiobooks list of the Audiobookshelf library at `lib_idx`.
    Abs { lib_idx: usize },
    /// The Podcasts list of the Audiobookshelf library at `lib_idx`.
    Podcasts { lib_idx: usize },
    /// The one feed tab the Client holds.
    Feeds,
}

/// One request from the GUI Library panel's window content (design D2): the
/// `library` command carries it into the Client core, and
/// [`GuiCore::apply_gui_library_command`] applies it. Item identities are stable
/// Service ids, never row positions, so a command built from a stale frame
/// addresses the item that frame painted or nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiLibraryCommand {
    /// Open a destination: `position` is the tab position the frame's
    /// destination tabs carry, where 0 is Home. A position that names no
    /// presented destination opens nothing (design D2): the command the
    /// frame's tabs carry can name only a painted tab, and a stale frame must
    /// not activate a destination the top bar does not carry.
    OpenDestination { position: usize },
    /// Check or uncheck one collection of `target` (design D5): a press on an
    /// unchecked collection checks it and clears All, a press on a checked one
    /// unchecks it, and the selection falls back to All when none stays
    /// checked. The Music destination installs the change through its one
    /// selection entry, so the Hero's album carries across it (design D11).
    CollectionToggle {
        target: GuiCollectionTarget,
        /// The collection's stable Service id.
        key: String,
    },
    /// Select All for `target` (design D5): the All row's press and the
    /// dropdown's Clear.
    CollectionAll { target: GuiCollectionTarget },
    /// Select a flat list's sort (design D5): `target` names the list, and
    /// `sort` is one of its choices. A target that names no presented flat
    /// list, a `ShowsNew` on a library that is not a TV library, and a sort
    /// outside the target's choices change nothing.
    ListSort {
        target: GuiSortTarget,
        sort: GuiListSort,
    },
    /// Select the destination's single view (design D8; emby-favourites
    /// design D5): one of the destination's own choices. This is a view
    /// choice, not a collection command.
    LibrarySetView {
        lib_idx: usize,
        view: GuiLibraryView,
    },
    /// Set or clear the item's favourite state (emby-favourites design D10):
    /// the Hero heart's press, which runs the same write the menu entry runs.
    SetFavourite { item_id: String, favourite: bool },
    /// Show the item's detail in the Hero (design D2).
    ShowDetail { item_id: String },
    /// Show the Music album `album_id` of `dest` in the Hero (design D2;
    /// add-subsonic-service design D3): the destination names the Service whose
    /// album store holds the row, so a Subsonic album is never looked up among
    /// the Emby libraries. An album pick ends the destination's artist page.
    ShowAlbum {
        dest: MusicDestination,
        album_id: String,
    },
    /// Open an album node of `dest`: load its tracks when the cache does not
    /// hold them (design D5), through the Service that owns the album.
    OpenAlbum {
        dest: MusicDestination,
        album_id: String,
    },
    /// Play the item (design D8).
    Play { item_id: String },
    /// Add the item to the queue (design D8).
    AddToQueue { item_id: String },
    /// Play the Music row `target` of `dest` (add-subsonic-service design D12).
    PlayMusic {
        dest: MusicDestination,
        target: MusicRowTarget,
    },
    /// Add the Music row `target` of `dest` to the queue (design D12).
    EnqueueMusic {
        dest: MusicDestination,
        target: MusicRowTarget,
    },
    /// Shuffle the artist whose albums are `album_ids` in `dest` (design D8,
    /// D3).
    ShuffleArtist {
        dest: MusicDestination,
        album_ids: Vec<String>,
    },
    /// Show the artist's page in the Hero (gui-music-artist-page design D1):
    /// `lib_idx` is the Music library whose row was pressed, and `artist_key`
    /// is the artist row's stable identity. The page pick replaces any earlier
    /// one and starts the page's album track loads.
    ShowArtist {
        dest: MusicDestination,
        artist_key: mbv_ui_model::music_grouping::ArtistKey,
    },
    /// Play the artist whose albums are `album_ids` (gui-music-artist-page
    /// design D2): the artist page's Play control, through the blocking album
    /// walk Shuffle artist runs with shuffle on, inside `dest` (design D3).
    PlayArtist {
        dest: MusicDestination,
        album_ids: Vec<String>,
    },
    /// Add the artist whose albums are `album_ids` to the queue (D2, D12).
    AddArtistToQueue {
        dest: MusicDestination,
        album_ids: Vec<String>,
    },
    /// Play the artist page's track `track_id` (gui-music-artist-page D2, D4)
    /// inside `dest`: the page's albums in their shown order name the sequence
    /// the core builds from the cache. A track it does not hold plays nothing.
    PlayArtistTrack {
        dest: MusicDestination,
        album_ids: Vec<String>,
        track_id: String,
    },
    /// Run the row menu's entry at `index` (design D8): the entry the frame
    /// painted for the row, run through the row's destination menu.
    MenuEntry {
        row: GuiLibraryMenuRow,
        index: usize,
    },
    /// Carry the row's full menu in the frame (the right-click item menu):
    /// the next frame's `rowMenu` section names the row and carries the
    /// TUI menu builder's entries for it, and a chosen entry runs through the
    /// same `MenuEntry` command as the Hero's menu carries.
    RowMenu { row: GuiLibraryMenuRow },
    /// Close the row menu: the window's Esc close clears the row the frame
    /// carried, so the next right-press opens clean.
    RowMenuClose,
    /// Shuffle the row (gui-row-hover-actions design D4): the row's hover
    /// Shuffle control runs the row menu's own shuffle entry, so the two
    /// cannot disagree. A row whose menu carries no shuffle entry changes
    /// nothing.
    Shuffle { row: GuiLibraryMenuRow },
    /// Act on a Home row (design D2, D12, the USER-APPROVED GUI Home design):
    /// Select shows the row in the Hero — the core owns the selection, as the
    /// Music collection groups own their pick (`showDetail`), so the hero
    /// re-arms to its first item row when the frame's row has left the list —
    /// Play runs the Home flat list's play path, whose resume behaviour the
    /// row's Continue Watching membership decides, and Queue runs its enqueue
    /// path.
    HomeRow {
        verb: GuiRowVerb,
        row: home::GuiHomeRowId,
    },
    /// Select the season whose episodes the Hero's Workspace shows (design
    /// D12): the season-episodes load starts when the cache does not hold
    /// them.
    ShowsSelectSeason { lib_idx: usize, season_id: String },
    /// Report the open Shows rows the All view paints, in paint order (design
    /// D5): the source id of each open series row and the `(series_id,
    /// source_id)` pair of each open season row. Each report replaces the last,
    /// and the core starts the bounded in-view loads the report misses. A
    /// report for a library that is not a Shows library is an ignored command.
    ShowsOpenInView {
        lib_idx: usize,
        series: Vec<String>,
        seasons: Vec<(String, String)>,
    },
    /// Report the open Music album rows the tree paints in view
    /// (`gui-component-architecture`): the album ids the header's Refresh
    /// reloads the tracks of. Each report replaces the last, so an album that
    /// left the view leaves the set with it. A report while the active
    /// destination is not Music is an ignored command.
    MusicOpenInView { album_ids: Vec<String> },
    /// Refresh the active destination (gui-list-header-buttons design D7): the
    /// destination's own content reloads in place, and a tree list also
    /// reloads the children of its open rows in view. `album_ids` are the open
    /// Music album rows the window paints in view, whose tracks reload with
    /// it; every other destination passes an empty list. The F5 key stays
    /// TUI-only, so the GUI has no key for this command.
    Refresh { album_ids: Vec<String> },
    /// Act on a destination row (design D12, rows 8.1, 9.1, 10.1, 11.1):
    /// `dest` is the list that painted the row and `id` the row's stable
    /// Service identity, so the verb resolves against the row's own provider
    /// and never against the active destination. Select shows the row in the
    /// Hero (for Shows, the series whose select runs the series-detail load),
    /// Play runs the destination's play path — a Shows episode's shared
    /// library play, a folder's or boxset's TUI folder-play rule, a book's or
    /// an episode's Audiobookshelf admission, a feed entry's feed play — and
    /// Queue runs the destination's enqueue path. A row the destination's
    /// data no longer holds changes nothing.
    Row {
        dest: GuiRowDestination,
        verb: GuiRowVerb,
        id: String,
    },
    /// Play or seek from an Audiobooks chapter (design D12, row 9.1): Enter
    /// on a Workspace chapter row, or the double-click a window sends
    /// with this same command. The TUI's chapter-activation rule runs: a seek
    /// on the active book, a replace-and-start at the chapter's offset on
    /// another one.
    AbsPlayChapter {
        lib_idx: usize,
        book_id: String,
        chapter: usize,
    },
    /// Send the Search field's query (design D12, row 12.1): the TUI's own
    /// search worker answers it, and the Client's tick host drains the result
    /// into the store the frame carries. An empty query clears the results.
    SearchQuery { query: String },
    /// Activate a Search result (design D12, row 12.1): Enter or a press on
    /// the row. The id and type pair is the row's stable Service identity, so
    /// a stale frame's row navigates nowhere.
    SearchActivate { id: String, item_type: String },
    /// Close the Search results (design D12, row 12.1): Esc in the field.
    SearchClose,
    /// Open an item at its place in its library (user request 2026-11-29): the
    /// Home Hero's title link runs the item-navigation path the queue menu's
    /// "Go to Library" entry runs. The landing follows the
    /// `item-library-navigation` rules; an item that does not resolve flashes
    /// the library error and leaves the active destination unchanged.
    GoToLibrary { item_id: String, item_type: String },
    /// Report the stable ids of the rows `scope`'s list paints, plus its
    /// overscan (gui-delineated-rows design D7): the core stores the latest set
    /// per list and queues the row art fetches once navigation is idle. The
    /// ids are the frames' own row ids, never coordinates.
    RowsInView {
        scope: GuiRowArtScope,
        ids: Vec<String>,
    },
    /// Open the URL in the user's browser (the Hero's `IMDb` link, TUI
    /// parity): the scheme gate runs in the core, because the url comes
    /// from the window — only an http or https URL reaches the opener, and
    /// any other scheme changes nothing.
    OpenUrl { url: String },
}

/// The command's row identity for a stale-frame log: a play or enqueue
/// command names a Home row, so the ignored log carries the same identity
/// the frame painted.
fn home_row_command_id(command: &str, row: &GuiHomeRowId) -> String {
    format!("{command} {row:?}")
}

impl GuiCore {
    /// Apply one GUI Library command (design D2): each arm calls the existing
    /// `App` action for the intent, so the TUI's own paths do not change.
    /// Every command logs its receipt (`gui_library.command`), and one that
    /// the App's data cannot act on logs why it was ignored, so a live
    /// session's Library path is visible in the GUI log.
    pub fn apply_gui_library_command(&mut self, command: GuiLibraryCommand) {
        Self::log_library_command(&command);
        self.dispatch_gui_library_command(command);
    }

    /// The heart's write (emby-favourites design D10): the menu entry's own
    /// shared context action, so the landing flips every held copy through
    /// the same path.
    fn set_gui_favourite(&mut self, item_id: String, favourite: bool) {
        let action = if favourite {
            Some(mbv_ui_model::context_menu::ContextAction::Favourite(
                item_id,
            ))
        } else {
            Some(mbv_ui_model::context_menu::ContextAction::Unfavourite(
                item_id,
            ))
        };
        self.app
            .execute_context_action_with_stores(action, None, Some(&mut self.gui));
    }

    /// The Library command's arms (design D2): the one dispatch the core's own
    /// call runs, so every variant has its own handling site here.
    fn dispatch_gui_library_command(&mut self, command: GuiLibraryCommand) {
        match command {
            GuiLibraryCommand::OpenDestination { position } => {
                self.open_gui_library_position(position);
            }
            GuiLibraryCommand::CollectionToggle { target, key } => {
                self.apply_collection(&target, CollectionOp::Toggle { key });
            }
            GuiLibraryCommand::CollectionAll { target } => {
                self.apply_collection(&target, CollectionOp::All);
            }
            GuiLibraryCommand::ListSort { target, sort } => {
                self.apply_gui_list_sort(target, sort);
            }
            GuiLibraryCommand::LibrarySetView { lib_idx, view } => {
                self.set_gui_library_view(lib_idx, view);
            }
            GuiLibraryCommand::SetFavourite { item_id, favourite } => {
                self.set_gui_favourite(item_id, favourite);
            }
            GuiLibraryCommand::ShowDetail { item_id } => {
                self.show_gui_library_detail(&item_id);
            }
            GuiLibraryCommand::ShowAlbum { dest, album_id } => {
                self.show_gui_music_album(dest, &album_id);
            }
            GuiLibraryCommand::OpenAlbum { dest, album_id } => {
                self.open_gui_library_album(dest, album_id);
            }
            GuiLibraryCommand::Play { item_id } => {
                match item_actions::library_item(&self.app, &self.gui, &item_id) {
                    Some((lib_idx, item)) => self.play_gui_library_item(lib_idx, item),
                    None => log_stale_library_item("play", &item_id),
                }
            }
            GuiLibraryCommand::AddToQueue { item_id } => {
                self.add_gui_library_item_to_queue(&item_id);
            }
            GuiLibraryCommand::PlayMusic { dest, target } => {
                self.play_gui_music_row(dest, &target);
            }
            GuiLibraryCommand::EnqueueMusic { dest, target } => {
                self.add_gui_music_row_to_queue(dest, &target);
            }
            GuiLibraryCommand::ShuffleArtist { dest, album_ids } => {
                self.play_gui_artist(dest, &album_ids, true);
            }
            GuiLibraryCommand::ShowArtist { dest, artist_key } => {
                self.show_gui_artist_page(dest, artist_key);
            }
            GuiLibraryCommand::PlayArtist { dest, album_ids } => {
                self.play_gui_artist(dest, &album_ids, false);
            }
            GuiLibraryCommand::AddArtistToQueue { dest, album_ids } => {
                self.enqueue_gui_artist(dest, &album_ids);
            }
            GuiLibraryCommand::PlayArtistTrack {
                dest,
                album_ids,
                track_id,
            } => {
                self.play_gui_artist_track(dest, &album_ids, &track_id);
            }
            // Row 3.6 runs the menu entry the frame carried through the shared
            // context-action executor.
            GuiLibraryCommand::MenuEntry { row, index } => {
                self.run_gui_library_menu_entry(&row, index);
            }
            GuiLibraryCommand::RowMenu { row } => {
                self.gui.library_row_menu_target = Some(row);
            }
            GuiLibraryCommand::RowMenuClose => {
                self.gui.library_row_menu_target = None;
            }
            GuiLibraryCommand::Shuffle { row } => {
                self.shuffle_gui_library_row(&row);
            }
            // The row acts and every command after them are the second pass's
            // arms: the dispatch names them here, one per variant, so a new
            // variant is a compile error rather than a silent handover.
            GuiLibraryCommand::HomeRow { .. }
            | GuiLibraryCommand::Row { .. }
            | GuiLibraryCommand::ShowsSelectSeason { .. }
            | GuiLibraryCommand::ShowsOpenInView { .. }
            | GuiLibraryCommand::MusicOpenInView { .. }
            | GuiLibraryCommand::Refresh { .. }
            | GuiLibraryCommand::AbsPlayChapter { .. }
            | GuiLibraryCommand::SearchQuery { .. }
            | GuiLibraryCommand::SearchActivate { .. }
            | GuiLibraryCommand::SearchClose
            | GuiLibraryCommand::GoToLibrary { .. }
            | GuiLibraryCommand::RowsInView { .. }
            | GuiLibraryCommand::OpenUrl { .. } => {
                self.dispatch_gui_library_destination_command(command);
            }
        }
    }

    /// Log one GUI Library command's receipt (`gui_library.command`): every
    /// command reaches this line, so a live session's Library path is visible
    /// in the GUI log before any arm acts on it.
    fn log_library_command(command: &GuiLibraryCommand) {
        tracing::info!(
            name: "gui_library.command",
            target: "gui_library",
            command = ?command,
            "the GUI Library panel sent a command"
        );
    }

    /// Open the destination a tab position names (design D2): the GUI's one
    /// open step. The window's open-destination command and the keyboard
    /// router's destination steps (the tab keys and a digit) all take it, so a
    /// position resolves to the same destination state however it arrived. A
    /// position that names no presented destination opens nothing — the top
    /// bar paints no tab for it, so it is the absent digit key.
    ///
    /// The open leaves the Settings screen, because the header that sends it
    /// paints above that screen: the two screens never show together, as the
    /// Playlists screen's toggle already keeps them apart, so a press on a tab
    /// shows the destination it names instead of changing a window the user
    /// cannot see.
    pub(crate) fn open_gui_library_position(&mut self, position: usize) {
        if launch::presents_open_position(&self.app, position) {
            self.close_gui_snapcast();
            self.close_gui_settings();
            self.app.set_library_tab(position);
            self.open_gui_active_destination();
        } else {
            log_ignored_library_command(
                "openDestination",
                format_args!("the position {position} names no presented destination"),
            );
        }
    }

    /// The open step the active destination's kind needs (design D12;
    /// gui-one-destination-ensure design D2, D4): the destination's user-action
    /// work, then its one load pass. The Shows destination forces its one view
    /// mode, the plain Emby library clears a failed root mark, and the
    /// Audiobooks, Podcasts, and Feeds destinations log an ignored command;
    /// every destination's loads are the pass's own steps, so an open starts no
    /// load of its own. Home and Music have no user-action work. The match names
    /// every destination kind and every absent case, so a new kind does not
    /// compile until it states its open step.
    ///
    /// An Emby destination opened on its stored Favourites view fetches that
    /// list again first (emby-favourites design D7): a favourite added in
    /// another destination shows on the next opening. It rides the open step
    /// and never the load pass, which runs on every paint.
    fn open_gui_active_destination(&mut self) {
        if let Some(lib_idx) = Self::open_favourites_library(&self.app, &self.gui) {
            self.refetch_open_favourites(lib_idx);
        }
        match tabs::active_destination(&self.app) {
            // No presented destination: the open names nothing to open.
            None => {}
            // Home's rows ride the shared Home data and Music's loads are all
            // the pass's selection step (design D3), so neither has user-action
            // work and the pass alone is their open step.
            Some(GuiDestinationKind::Home | GuiDestinationKind::Music { .. }) => {
                self.ensure_gui_active_destination();
            }
            // Feeds' entries ride the shared startup fetch, so its pass is a
            // no-op and its open only reports an absent tab.
            Some(GuiDestinationKind::Feeds) => self.gui_feeds_open(),
            Some(GuiDestinationKind::Shows { lib_idx }) => self.gui_tv_open(lib_idx),
            Some(GuiDestinationKind::Library { lib_idx }) => self.gui_emby_open(lib_idx),
            Some(GuiDestinationKind::Audiobooks { lib_idx }) => self.gui_abs_open(lib_idx),
            Some(GuiDestinationKind::Podcasts { lib_idx }) => {
                self.gui_podcast_open(lib_idx);
            }
        }
    }

    /// The active destination's Emby library while that library's stored view
    /// is Favourites (emby-favourites design D7): the library an open fetches
    /// again. `None` for every other destination and every other view.
    fn open_favourites_library(
        app: &App,
        gui: &crate::gui_core::gui_client_state::GuiClientState,
    ) -> Option<usize> {
        let lib_idx = tabs::active_destination(app)?.emby_library_index()?;
        library_view::paints_favourites(gui, lib_idx).then_some(lib_idx)
    }

    /// Select a Home row (design D2, D12): the row the Hero shows. The
    /// selection is the core's, so the frame carries it back and the launch
    /// of a window-content reload keeps it.
    fn select_gui_home_row(&mut self, row: &GuiHomeRowId) {
        self.gui.home_selection = Some(row.clone());
    }

    /// Play a Home row (design D12): the Home flat list's play path, whose
    /// resume behaviour the row's Continue Watching membership decides. A
    /// stale frame's row, one whose item the App's Home data no longer
    /// holds, changes nothing, as every stale command's item arm does.
    fn play_gui_home_row(&mut self, row: &GuiHomeRowId) {
        let target = row.clone().into_home_item_target();
        let from_cw = row.is_continue();
        if let Some(item) = self.app.home_stable_target(&target) {
            self.app.home_play_target(item, from_cw);
        } else {
            log_stale_library_item("homePlay", &home_row_command_id("homePlay", row));
        }
    }

    /// Enqueue a Home row (design D12): the Home flat list's enqueue path,
    /// for both the explicit add and the play-next label — the Owner owns
    /// the queue, and the command's intent reaches it through the same
    /// resolved row, never a direct queue mutation. `name` is the command's
    /// intent, for the stale-frame log the item arms share.
    fn enqueue_gui_home_row(&mut self, row: &GuiHomeRowId, name: &str) {
        let target = row.clone().into_home_item_target();
        let logged = home_row_command_id(name, row);
        let from_cw = row.is_continue();
        if let Some(item) = self.app.home_stable_target(&target) {
            self.app.home_enqueue_target(item, from_cw);
        } else {
            log_stale_library_item(name, &logged);
        }
    }

    /// Open the URL `openUrl` carries (the Hero's `IMDb` link): the scheme
    /// gate runs first — the url comes from the window, so only an http or
    /// https URL reaches the opener, and any other scheme is logged and
    /// dropped. A failed spawn logs and changes nothing else.
    fn open_gui_library_url(url: &str) {
        if mbv_ui_model::ui_util::sanitize_url(url).is_none() {
            log_ignored_library_command(
                "openUrl",
                format_args!("the url's scheme is not http or https"),
            );
            return;
        }
        if let Err(error) = open_url(url) {
            tracing::warn!(
                name: "gui_library.command.open_url.failed",
                target: "gui_library",
                error = %error,
                "failed to open the link"
            );
        }
    }

    /// Set Panel focus for the GUI Library panel (design D4): the core
    /// thread's per-key Panel-focus adapter sets the App's stored focus
    /// through this entry, so the gates the App's key paths read agree with
    /// the core's `FocusStack`.
    pub fn set_gui_panel_focus(&mut self, focus: PanelFocus) {
        self.app.set_panel_focus(focus);
    }

    /// The Panel that holds focus (design D4, D9): the value the GUI Client's
    /// `FocusStack` and the frame's focus follow, and the one the launch
    /// location saves.
    #[must_use]
    pub fn gui_panel_focus(&self) -> PanelFocus {
        self.app.effective_panel_focus()
    }

    /// The id of the Emby item playing at the playhead (add-gui-library-panel,
    /// the Library's playing row): the Queue panel's own authority — the Owner
    /// status and the playback queue's item at the active index — read once
    /// for the frame's Library section, so the Library's playing row and the
    /// Queue's active slot cannot disagree. `None` while idle or while the
    /// active slot holds no Emby item.
    #[must_use]
    pub fn gui_playing_track_id(&self) -> Option<String> {
        playing_track_id(&self.app)
    }
}

/// The id of the Emby item playing at the playhead: the Owner status and the
/// queue's item at the active index, or `None` while idle or while the active
/// slot holds no Emby item.
fn playing_track_id(app: &App) -> Option<String> {
    let state = app.displayed_playback_state();
    if !state.active {
        return None;
    }
    match app.queue_item_at_playhead(state) {
        Some(mbv_queue::QueueItem::Emby(item)) => Some(item.id.clone()),
        Some(_) | None => None,
    }
}

/// Log one Library command's ignored receipt: the command's intent arrives,
/// the frame it rode is stale, or the position names no destination the GUI
/// presents.
fn log_ignored_library_command(command: &str, reason: impl std::fmt::Display) {
    tracing::info!(
        name: "gui_library.command.ignored",
        target: "gui_library",
        command,
        reason = %reason,
        "the Library command changed nothing"
    );
}

/// Log the item-named Library command whose item the App's Service data no
/// longer holds (design D2: a stale frame addresses the item it painted or
/// nothing).
fn log_stale_library_item(command: &str, item_id: &str) {
    log_ignored_library_command(
        command,
        format_args!("the item {item_id} is not in the Service data"),
    );
}

/// The Emby item id playing at the playhead, read from the `App` a projection
/// holds rather than a GUI core (`app::gui_library::marks` builds its playhead
/// marks from it), and from the GUI Client's Library section: the same read
/// the core's `GuiCore::gui_playing_track_id` makes.
pub fn playing_track_id_for_shell(app: &App) -> Option<String> {
    playing_track_id(app)
}

/// The URL opener the `openUrl` command runs: the shared `open_url` spawn,
/// behind the test seam that observes the open without a real browser.
fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(any(test, feature = "test"))]
    if let Some(open) = *mbv_client_core::test_seams::OPEN_URL_OVERRIDE
        .lock()
        .unwrap()
    {
        open(url);
        return Ok(());
    }
    mbv_client_core::open_url(url)
}
