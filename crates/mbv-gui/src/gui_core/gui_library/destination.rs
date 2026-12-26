//! The GUI Library command's destination arms (design D2): the routing pass's
//! second pass, from the row acts down. The pass names every variant the
//! dispatch routes here, so a new variant is a compile error in both, and a
//! row act resolves through one exhaustive `(destination, verb)` match rather
//! than one pass per provider.

use super::GuiLibraryCommand;
use super::GuiRowDestination;
use super::GuiRowVerb;
use super::dispatch::GuiQueueAnchor;
use super::home::GuiHomeRowId;
use super::log_ignored_library_command;
use super::shows;
use crate::gui_core::GuiCore;

impl GuiCore {
    /// The Library command's destination arms (design D2), from the row acts
    /// down: the dispatch's second pass, which owns the row verbs and the
    /// commands that name no row.
    pub(super) fn dispatch_gui_library_destination_command(&mut self, command: GuiLibraryCommand) {
        match command {
            GuiLibraryCommand::HomeRow { verb, row } => self.dispatch_gui_home_row(verb, &row),
            GuiLibraryCommand::Row { dest, verb, id } => self.dispatch_gui_row(dest, verb, &id),
            GuiLibraryCommand::ShowsOpenInView {
                lib_idx,
                series,
                seasons,
            } => self.apply_gui_shows_open_in_view(lib_idx, series, seasons),
            GuiLibraryCommand::MoviesSetViewMode { lib_idx, mode } => {
                self.apply_gui_movies_set_view_mode(lib_idx, mode);
            }
            GuiLibraryCommand::MusicOpenInView { album_ids } => {
                self.apply_gui_music_open_in_view(album_ids);
            }
            GuiLibraryCommand::Refresh { album_ids } => {
                self.refresh_gui_destination(&album_ids);
            }
            GuiLibraryCommand::AbsPlayChapter {
                lib_idx,
                book_id,
                chapter,
            } => self.play_gui_abs_chapter(lib_idx, &book_id, chapter),
            GuiLibraryCommand::SearchQuery { query, scope } => {
                self.gui_search_query(query, scope);
            }
            GuiLibraryCommand::SearchActivate { key } => self.gui_search_activate(&key),
            GuiLibraryCommand::SearchClose => self.gui_search_close(),
            GuiLibraryCommand::FindInLibrary(request) => {
                self.app.find_in_library(request);
            }
            GuiLibraryCommand::RowsInView { scope, ids } => {
                self.apply_gui_rows_in_view(scope, ids);
            }
            // The OPDS catalog's own arms (change `add-opds-ebook-reader`,
            // design D4): the mode pill, the Back control, the navigation row,
            // and the next page all run the core's browse intents, so the
            // destination holds no catalog state of its own.
            GuiLibraryCommand::OpdsMode { index } => self.app.opds_select_mode(index),
            GuiLibraryCommand::OpdsBack => self.app.opds_navigate_back(),
            GuiLibraryCommand::OpdsNavigateInto { id } => self.open_opds_navigation(&id),
            GuiLibraryCommand::OpdsNextPage => self.app.opds_load_next_page(),
            GuiLibraryCommand::OpdsSearch { query } => self.app.opds_search(&query),
            GuiLibraryCommand::OpdsClearSearch => self.app.opds_clear_search(),
            GuiLibraryCommand::OpdsReadBook { id, format } => {
                self.open_gui_opds_book(&id, format);
            }
            GuiLibraryCommand::OpenUrl { url } => Self::open_gui_library_url(&url),
            // The routing pass's arms, which this pass never receives: the
            // dispatch routes them before it hands the command over. Each is
            // named, so a new variant is a compile error here too, and the one
            // that reaches this arm is the routing mistake the log reports
            // rather than a silent drop.
            GuiLibraryCommand::OpenDestination { .. }
            | GuiLibraryCommand::CollectionToggle { .. }
            | GuiLibraryCommand::CollectionAll { .. }
            | GuiLibraryCommand::ListSort { .. }
            | GuiLibraryCommand::ListLayout { .. }
            | GuiLibraryCommand::ShowDetail { .. }
            | GuiLibraryCommand::ShowAlbum { .. }
            | GuiLibraryCommand::ShowTrack { .. }
            | GuiLibraryCommand::SetFavourite { .. }
            | GuiLibraryCommand::OpenAlbum { .. }
            | GuiLibraryCommand::Play { .. }
            | GuiLibraryCommand::AddToQueue { .. }
            | GuiLibraryCommand::PlayMusic { .. }
            | GuiLibraryCommand::EnqueueMusic { .. }
            | GuiLibraryCommand::ShuffleArtist { .. }
            | GuiLibraryCommand::ShowArtist { .. }
            | GuiLibraryCommand::PlayArtist { .. }
            | GuiLibraryCommand::AddArtistToQueue { .. }
            | GuiLibraryCommand::PlayArtistTrack { .. }
            | GuiLibraryCommand::MenuEntry { .. }
            | GuiLibraryCommand::HeroMenuEntry { .. }
            | GuiLibraryCommand::RowMenu { .. }
            | GuiLibraryCommand::RowMenuClose
            | GuiLibraryCommand::Shuffle { .. }
            | GuiLibraryCommand::Group { .. }
            | GuiLibraryCommand::ToggleRailPin { .. } => log_ignored_library_command(
                "dispatch",
                format_args!("{command:?} is no destination command of the second pass"),
            ),
        }
    }

    /// Open the book the Book Hero's Read action names (change
    /// `add-opds-ebook-reader`, design D4): the format the press read becomes
    /// the book's pick, so the selector that follows paints what the next Read
    /// opens. A book the feed on display no longer holds opens nothing, as a
    /// stale frame's action must. The press then opens the book itself (design
    /// D4): the core downloads it, and the window mounts the reader for it.
    fn open_gui_opds_book(&mut self, id: &str, format: mbv_opds::BookFormat) {
        let held = self
            .app
            .opds_browse_feed()
            .is_some_and(|feed| feed.books.iter().any(|book| book.id == id));
        if !held {
            return;
        }
        self.gui.set_opds_format(id, format);
        // The book the reader paints (design D4): the core downloads it into
        // the book cache and holds its bytes, and the reader section carries
        // them to the window's mount. A download that fails leaves the reader
        // where it is, so the frame reports the failure instead of blanking a
        // book the window already shows.
        if let Err(error) = self.app.open_opds_reader_book(id, format) {
            tracing::warn!(
                name: "opds.reader.open.failed",
                target: "opds",
                book_id = id,
                error = %error,
                "could not open the OPDS book for reading"
            );
        }
    }

    /// Drill into the OPDS navigation entry with the stable id `id` (change
    /// `add-opds-ebook-reader`, design D4): the entry's own index in the feed on
    /// display names the core's intent, because the core resolves the feed by
    /// index. An entry the feed no longer holds drills into nothing, as a stale
    /// frame's row must.
    fn open_opds_navigation(&mut self, id: &str) {
        let index = self
            .app
            .opds_browse_feed()
            .and_then(|feed| feed.nav_entries.iter().position(|entry| entry.id == id));
        if let Some(index) = index {
            self.app.opds_navigate_into(index);
        }
    }

    /// A Home row's verb (design D2, D12): the Home flat list's own step for
    /// it. The Queue verb's anchor resolves once, before the row's enqueue path
    /// runs (`gui-native-drag-and-drop` design D12), and a stale anchor sends
    /// nothing.
    fn dispatch_gui_home_row(&mut self, verb: GuiRowVerb, row: &GuiHomeRowId) {
        match verb {
            GuiRowVerb::Select => self.select_gui_home_row(row),
            GuiRowVerb::Play => self.play_gui_home_row(row),
            GuiRowVerb::Queue(at) => {
                if let GuiQueueAnchor::Resolved(before) = self.gui_queue_insert_before(at) {
                    self.enqueue_gui_home_row(row, "homeQueue", before);
                }
            }
        }
    }

    /// A destination row's verb (design D12, rows 8.1, 9.1, 10.1, 11.1): one
    /// exhaustive `(destination, verb)` match, so each provider's list states
    /// its own step for each verb and the row never resolves through the
    /// active destination. The Queue verb's anchor resolves once, before the
    /// row's enqueue path runs (`gui-native-drag-and-drop` design D12), and a
    /// stale anchor sends nothing.
    fn dispatch_gui_row(&mut self, dest: GuiRowDestination, verb: GuiRowVerb, id: &str) {
        let before = match verb {
            GuiRowVerb::Queue(at) => match self.gui_queue_insert_before(at) {
                GuiQueueAnchor::Resolved(before) => before,
                GuiQueueAnchor::Stale => return,
            },
            GuiRowVerb::Select | GuiRowVerb::Play => None,
        };
        match (dest, verb) {
            (GuiRowDestination::Shows { lib_idx }, GuiRowVerb::Select) => {
                self.select_gui_shows_row(lib_idx, id);
            }
            (GuiRowDestination::Shows { lib_idx }, GuiRowVerb::Play) => {
                shows::play_shows_item(&mut self.app, &self.gui, lib_idx, id);
            }
            (GuiRowDestination::Shows { lib_idx }, GuiRowVerb::Queue(_)) => {
                shows::enqueue_shows_item(&mut self.app, &self.gui, lib_idx, id, before);
            }
            (GuiRowDestination::Emby { lib_idx }, GuiRowVerb::Select) => {
                self.gui_emby_select(lib_idx, id);
            }
            (GuiRowDestination::Emby { lib_idx }, GuiRowVerb::Play) => {
                self.play_gui_emby_item(lib_idx, id);
            }
            (GuiRowDestination::Emby { lib_idx }, GuiRowVerb::Queue(_)) => {
                self.enqueue_gui_emby_item(lib_idx, id, before);
            }
            (GuiRowDestination::Abs { lib_idx }, GuiRowVerb::Select) => {
                self.gui_abs_select(lib_idx, id);
            }
            (GuiRowDestination::Abs { lib_idx }, GuiRowVerb::Play) => {
                self.play_gui_abs_book(lib_idx, id);
            }
            (GuiRowDestination::Abs { lib_idx }, GuiRowVerb::Queue(_)) => {
                self.enqueue_gui_abs_book(lib_idx, id, before);
            }
            (GuiRowDestination::Podcasts { lib_idx }, GuiRowVerb::Select) => {
                self.select_gui_podcast_row(lib_idx, id);
            }
            (GuiRowDestination::Podcasts { lib_idx }, GuiRowVerb::Play) => {
                self.play_gui_podcast_row(lib_idx, id);
            }
            (GuiRowDestination::Podcasts { lib_idx }, GuiRowVerb::Queue(_)) => {
                self.enqueue_gui_podcast_row(lib_idx, id, before);
            }
            (GuiRowDestination::Feeds, GuiRowVerb::Select) => self.gui_feeds_select(id),
            (GuiRowDestination::Feeds, GuiRowVerb::Play) => self.play_gui_feed_row(id),
            (GuiRowDestination::Feeds, GuiRowVerb::Queue(_)) => {
                self.enqueue_gui_feed_row(id, before);
            }
        }
    }
}
