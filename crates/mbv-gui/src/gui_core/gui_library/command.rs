//! The GUI Library panel's command vocabulary (add-gui-library-panel design D2,
//! D12): the row scope a `RowsInView` set names, the three verbs a row's keys,
//! its hover controls, and the Hero's actions share, the destination list a row
//! belongs to, and the one request the window content sends the core. The
//! request each command means and the arms that apply it are the sibling
//! `dispatch` module's.

use super::home;
use super::{
    GuiCollectionTarget, GuiLayoutList, GuiLibraryMenuRow, GuiListLayout, GuiListSort,
    GuiMoviesViewMode, GuiSortTarget,
};
use super::{MusicDestination, MusicRowTarget};
use crate::bridge::frame::list::GuiRowActionId;
use mbv_client_core::GroupVerb;
use mbv_ui_msg::QueueInsertAt;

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
    /// The Shows tree's rows that paint a thumb, named by their row keys.
    Shows,
    /// The summary panel's own rows (change `library-summary-panel` design D5),
    /// kept apart from the destination's main-list scope so the panel's set and
    /// the list's set never overwrite each other.
    Summary,
    /// The Podcasts list's episode rows.
    Podcasts,
    /// The Audiobooks list's book rows.
    Audiobooks,
    /// The Feeds list's entry rows.
    Feeds,
    /// The Books catalog's book rows (change `add-opds-ebook-reader`, design
    /// D4): each painted book's cover, keyed by the cover URL the feed
    /// resolved.
    Opds,
}

/// What one tree root or category header stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiGroup {
    /// The movies under a letter header, by item id.
    Movies { lib_idx: usize, ids: Vec<String> },
    /// Every playable item under these Emby folders, in this order.
    Folders { lib_idx: usize, ids: Vec<String> },
    /// The episodes of one podcast.
    Podcast { lib_idx: usize, show_id: String },
}

/// The group verb a hover control names, `None` for a control no group offers.
fn group_verb(action: GuiRowActionId) -> Option<GroupVerb> {
    match action {
        GuiRowActionId::Play => Some(GroupVerb::Play),
        GuiRowActionId::Enqueue => Some(GroupVerb::Enqueue),
        GuiRowActionId::Shuffle => Some(GroupVerb::Shuffle),
        GuiRowActionId::Delete => None,
    }
}

/// The command a group's hover control runs, `None` for a control no group
/// offers.
pub(in crate::gui_core::gui_library) fn group_command(
    group: GuiGroup,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    Some(GuiLibraryCommand::Group {
        group,
        verb: group_verb(action)?,
    })
}

/// The play, enqueue, and shuffle hover controls a collection row or header
/// offers.
pub(in crate::gui_core::gui_library) fn group_actions() -> Vec<GuiRowActionId> {
    vec![
        GuiRowActionId::Play,
        GuiRowActionId::Enqueue,
        GuiRowActionId::Shuffle,
    ]
}

/// What a press on a Library row asks for (design D2, D12): the three verbs a
/// row's keys, its hover controls, and the Hero's actions share, so one
/// command shape serves every destination's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiRowVerb {
    /// Show the row in the Hero.
    Select,
    /// Play the row, replacing the queue under the Owner's admission rule.
    Play,
    /// Add the row to the queue at `at` (`gui-native-drag-and-drop` design
    /// D12): the row's hover control and the Hero's Enqueue name the tail,
    /// and a drop on the Queue list names the slot it painted.
    Queue(QueueInsertAt),
}

/// The destination list a row belongs to (design D2, D12): the list that
/// painted the row and the library it addresses, so a row act resolves against
/// the row's own provider and never against whichever destination is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GuiRowDestination {
    /// The Shows tree of the TV library at `lib_idx`.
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
    /// list, and a sort
    /// outside the target's choices change nothing.
    ListSort {
        target: GuiSortTarget,
        sort: GuiListSort,
    },
    /// Select a flat list's List layout (gui-library-first-layout design D7):
    /// `target` is the list whose switch was pressed, and `layout` is the
    /// choice it carries. A target that offers no List layout, such as a tree
    /// list or a Hero list band, changes nothing, and applying the command
    /// writes only that destination's layout — its sort, its collections, its
    /// pick, and its rows stay as they were.
    ListLayout {
        target: GuiLayoutList,
        layout: GuiListLayout,
    },
    /// Select the OPDS catalog's browse mode at `index` (change
    /// `add-opds-ebook-reader`, design D4): one press on a mode pill. An index
    /// the root feed no longer holds changes nothing.
    OpdsMode {
        /// The mode's index in the root navigation feed.
        index: usize,
    },
    /// Pop the OPDS browse's breadcrumb trail (change `add-opds-ebook-reader`,
    /// design D4): the Back control's press, one feed up.
    OpdsBack,
    /// Drill into the navigation entry with the stable id `id` (change
    /// `add-opds-ebook-reader`, design D4): a press on a navigation row of the
    /// feed on display.
    OpdsNavigateInto {
        /// The navigation entry's Atom id.
        id: String,
    },
    /// Load the OPDS feed on display's next page (change `add-opds-ebook-reader`,
    /// design D4): the list's viewport reached the end of the loaded rows and
    /// the feed reported a `rel="next"` link.
    OpdsNextPage,
    /// Search the OPDS catalog for `query` (change `add-opds-ebook-reader`,
    /// design D4): the Books destination's search field committed its text, so
    /// the catalog's search endpoint replaces the feed on display while the
    /// browse trail behind it stays.
    OpdsSearch {
        /// The text the field submitted.
        query: String,
    },
    /// Dismiss the OPDS catalog's inline search (change `add-opds-ebook-reader`,
    /// design D4): the field was cleared, so the feed the browse sat on before
    /// the search comes back.
    OpdsClearSearch,
    /// Open the book the Book Hero's Read action names (change
    /// `add-opds-ebook-reader`, design D4): the entry's stable id and the
    /// format the selector picked, which the reader screen mounts.
    OpdsReadBook {
        /// The book's stable entry id.
        id: String,
        /// The format the Hero's selector had picked.
        format: mbv_opds::BookFormat,
    },
    /// Select a Movies library's view mode (change `movies-grouped-tree-view`
    /// design D3): the header switch's `Grouped` or `Flat` press. A library
    /// that is no Movies library changes nothing.
    MoviesSetViewMode {
        lib_idx: usize,
        mode: GuiMoviesViewMode,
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
    /// Select a Music track leaf in the tree of `dest`: shows its album in the
    /// Hero and highlights that exact track row in both the tree and the Hero
    /// tracklist.
    ShowTrack {
        dest: MusicDestination,
        album_id: String,
        track_id: String,
    },
    /// Open an album node of `dest`: load its tracks when the cache does not
    /// hold them (design D5), through the Service that owns the album.
    OpenAlbum {
        dest: MusicDestination,
        album_id: String,
    },
    /// Play the item (design D8).
    Play { item_id: String },
    /// Add the item to the queue at `at` (design D8; `gui-native-drag-and-drop`
    /// design D12): the Hero's Enqueue names the tail, and a drop on the Queue
    /// list names the slot it painted.
    AddToQueue { item_id: String, at: QueueInsertAt },
    /// Play the Music row `target` of `dest` (add-subsonic-service design D12).
    PlayMusic {
        dest: MusicDestination,
        target: MusicRowTarget,
    },
    /// Add the Music row `target` of `dest` to the queue at `at` (design D12;
    /// `gui-native-drag-and-drop` design D12): the row's own Enqueue names the
    /// tail, and a drop on the Queue list names the slot it painted.
    EnqueueMusic {
        dest: MusicDestination,
        target: MusicRowTarget,
        at: QueueInsertAt,
    },
    /// Shuffle the artist whose albums are `album_ids` in `dest` (design D8,
    /// D3).
    ShuffleArtist {
        dest: MusicDestination,
        album_ids: Vec<String>,
    },
    /// Show the artist's page in the Hero (gui-music-artist-page design D1):
    /// `dest` is the Music destination whose row was pressed, and `pick` names
    /// the collection whose artist list paints the row and the artist row's
    /// stable identity there (change `tree-accordion-library-roots` design D5).
    /// The page pick replaces any earlier one and starts the page's album track
    /// loads.
    ShowArtist {
        dest: MusicDestination,
        pick: super::music::GuiMusicArtistPagePick,
    },
    /// Play the artist whose albums are `album_ids` (gui-music-artist-page
    /// design D2): the artist page's Play control, through the blocking album
    /// walk Shuffle artist runs with shuffle on, inside `dest` (design D3).
    PlayArtist {
        dest: MusicDestination,
        album_ids: Vec<String>,
    },
    /// Add the artist whose albums are `album_ids` to the queue at `at` (D2,
    /// D12; `gui-native-drag-and-drop` design D12).
    AddArtistToQueue {
        dest: MusicDestination,
        album_ids: Vec<String>,
        at: QueueInsertAt,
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
    /// painted for the rows the open row menu covers, run through their
    /// destination menu.
    MenuEntry {
        row: GuiLibraryMenuRow,
        index: usize,
    },
    /// Run the Hero's menu entry at `index`: the entry the Hero painted for
    /// its own picked row, which names that row alone and never the row menu's
    /// multi-selection.
    HeroMenuEntry {
        row: GuiLibraryMenuRow,
        index: usize,
    },
    /// Carry the row's full menu in the frame (the right-click item menu):
    /// the next frame's `rowMenu` section names the pressed row and carries
    /// the shared menu builder's entries, and a chosen entry runs through the
    /// same `MenuEntry` command as the Hero's menu carries. `rows` are every
    /// row the entries act on, in display order — the pressed row alone, or
    /// the whole multi-selection that held it.
    RowMenu {
        pressed: GuiLibraryMenuRow,
        rows: Vec<GuiLibraryMenuRow>,
    },
    /// Close the row menu: the window's Esc close clears the row the frame
    /// carried, so the next right-press opens clean.
    RowMenuClose,
    /// Shuffle the row (gui-row-hover-actions design D4): the row's hover
    /// Shuffle control runs the row menu's own shuffle entry, so the two
    /// cannot disagree. A row whose menu carries no shuffle entry changes
    /// nothing.
    Shuffle { row: GuiLibraryMenuRow },
    /// A hover control's press on a tree root or category header: run `verb`
    /// over everything under it.
    Group { group: GuiGroup, verb: GroupVerb },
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
    /// Report the open Shows rows the tree paints, in paint order (design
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
    /// Hero (for Shows, the series whose select runs the series-detail load,
    /// and the season a press opens on its series' body), Play runs the
    /// destination's play path — a Shows episode's shared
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
    /// Send the Search field's query (design D12, row 12.1; change
    /// `expand-global-search-services` design D1): the core's own search runs
    /// the query, and the Client's tick host drains the results into the store
    /// the frame carries. `scope` names the Services it searches, so a
    /// narrowed search asks one Service and All asks each searchable one. An
    /// empty query clears the results.
    SearchQuery {
        query: String,
        scope: mbv_ui_model::search_sidebar::SearchScope,
    },
    /// Activate a Search result (design D12, row 12.1; change
    /// `expand-global-search-services` design D1): Enter or a press on the
    /// row. `key` is the hit's own Service-qualified key the row carries, so a
    /// stale frame's row navigates nowhere.
    SearchActivate { key: String },
    /// Close the Search results (design D12, row 12.1): Esc in the field.
    SearchClose,
    /// Locate an item in its library destination ("Find in Library"), shared
    /// by the Home Hero title link, Global Search, and the Queue menu.
    FindInLibrary(mbv_ui_model::context_menu::FindInLibraryRequest),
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
    /// Pin or unpin a navigation-rail section (change
    /// `add-miniview-navigation-rail` design D5): the rail's right press on
    /// `pin`, which appends a section the store does not hold and removes one
    /// it does, so the store's order is the pin order (spec
    /// `gui-navigation-rail`, "The user pins sections").
    ToggleRailPin { pin: mbv_config::GuiRailPin },
}

impl GuiLibraryCommand {
    /// The row menu over one row: the row the press named is the only row the
    /// entries act on.
    #[must_use]
    pub(crate) fn row_menu(row: GuiLibraryMenuRow) -> Self {
        Self::RowMenu {
            pressed: row.clone(),
            rows: vec![row],
        }
    }
}
