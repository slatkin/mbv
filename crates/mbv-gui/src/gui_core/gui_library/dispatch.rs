//! The GUI Library panel's command dispatch (add-gui-library-panel design D2):
//! the one entry the `library` command calls, the arm each request takes, the
//! destination open step, the playhead read the panel paints, and the stale
//! frame logs they share. The requests themselves are the sibling `command`
//! module's vocabulary, and the destination arms are `destination`'s.

use mbv_ui_model::settings::PanelFocus;

use super::collection_command::CollectionOp;
use super::command::GuiLibraryCommand;
use super::tabs::GuiDestinationKind;
use super::{item_actions, launch, library_view, tabs};
use super::{log_ignored_library_command, log_stale_library_item};
use crate::gui_core::GuiCore;
use mbv_client_core::App;
use mbv_client_core::dispatch::notify::ToastSeverity;
use mbv_ui_msg::QueueInsertAt;

use super::home::GuiHomeRowId;

/// What the Client reports when a drop's anchor names a slot the queue no
/// longer holds (`gui-native-drag-and-drop` design D12): the queue moved
/// between the drop's paint and its dispatch, so nothing is added.
const STALE_QUEUE_ANCHOR: &str = "The queue changed; nothing was added";

/// The insertion anchor one queued command resolved before it acts
/// (`gui-native-drag-and-drop` design D12): the owner slot its items enter
/// ahead of, or the stale anchor the Client refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GuiQueueAnchor {
    /// The items enter ahead of this owner slot; `None` is the tail.
    Resolved(Option<u64>),
    /// The drop's slot left the queue, so the command adds nothing.
    Stale,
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
            GuiLibraryCommand::ListLayout { target, layout } => {
                self.apply_gui_list_layout(target, layout);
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
            GuiLibraryCommand::AddToQueue { item_id, at } => {
                if let GuiQueueAnchor::Resolved(before) = self.gui_queue_insert_before(at) {
                    self.add_gui_library_item_to_queue(&item_id, before);
                }
            }
            GuiLibraryCommand::PlayMusic { dest, target } => {
                self.play_gui_music_row(dest, &target);
            }
            GuiLibraryCommand::EnqueueMusic { dest, target, at } => {
                if let GuiQueueAnchor::Resolved(before) = self.gui_queue_insert_before(at) {
                    self.add_gui_music_row_to_queue(dest, &target, before);
                }
            }
            GuiLibraryCommand::ShuffleArtist { dest, album_ids } => {
                self.play_gui_artist(dest, &album_ids, true);
            }
            GuiLibraryCommand::ShowArtist { dest, pick } => {
                self.show_gui_artist_page(dest, pick);
            }
            GuiLibraryCommand::PlayArtist { dest, album_ids } => {
                self.play_gui_artist(dest, &album_ids, false);
            }
            GuiLibraryCommand::AddArtistToQueue {
                dest,
                album_ids,
                at,
            } => {
                if let GuiQueueAnchor::Resolved(before) = self.gui_queue_insert_before(at) {
                    self.enqueue_gui_artist(dest, &album_ids, before);
                }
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
            GuiLibraryCommand::RowMenu { row } => self.gui.library_row_menu_target = Some(row),
            GuiLibraryCommand::RowMenuClose => self.gui.library_row_menu_target = None,
            GuiLibraryCommand::Shuffle { row } => {
                self.shuffle_gui_library_row(&row);
            }
            // The row acts and every command after them are the second pass's
            // arms: the dispatch names them here, one per variant, so a new
            // variant is a compile error rather than a silent handover.
            GuiLibraryCommand::HomeRow { .. }
            | GuiLibraryCommand::Row { .. }
            | GuiLibraryCommand::MoviesSetViewMode { .. }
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
        if launch::destinations::presents_open_position(&self.app, position) {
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

    /// The owner slot an enqueue command's items enter ahead of
    /// (`gui-native-drag-and-drop` design D12): `at` resolves once, against the
    /// full order of the queue the edit targets, before the command fetches or
    /// appends anything, and the resolved anchor travels down the enqueue
    /// path. A stale anchor flashes the Client's Warning and answers
    /// [`GuiQueueAnchor::Stale`], so the command enqueues nothing.
    pub(super) fn gui_queue_insert_before(&mut self, at: QueueInsertAt) -> GuiQueueAnchor {
        if let Ok(before) = self.app.queue_insert_before(at) {
            return GuiQueueAnchor::Resolved(before);
        }
        self.app
            .flash(STALE_QUEUE_ANCHOR.into(), ToastSeverity::Warning);
        GuiQueueAnchor::Stale
    }

    /// Select a Home row (design D2, D12): the row the Hero shows. The
    /// selection is the core's, so the frame carries it back and the launch
    /// of a window-content reload keeps it.
    pub(super) fn select_gui_home_row(&mut self, row: &GuiHomeRowId) {
        self.gui.home_selection.set(row.clone());
    }

    /// Play a Home row (design D12): the Home flat list's play path, whose
    /// resume behaviour the row's Continue Watching membership decides. A
    /// stale frame's row, one whose item the App's Home data no longer
    /// holds, changes nothing, as every stale command's item arm does.
    pub(super) fn play_gui_home_row(&mut self, row: &GuiHomeRowId) {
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
    /// intent, for the stale-frame log the item arms share, and `before` is
    /// the resolved anchor the row's Queue verb carries
    /// (`gui-native-drag-and-drop` design D12).
    pub(super) fn enqueue_gui_home_row(
        &mut self,
        row: &GuiHomeRowId,
        name: &str,
        before: Option<u64>,
    ) {
        let target = row.clone().into_home_item_target();
        let logged = home_row_command_id(name, row);
        let from_cw = row.is_continue();
        if let Some(item) = self.app.home_stable_target(&target) {
            self.app.home_enqueue_target(item, from_cw, before);
        } else {
            log_stale_library_item(name, &logged);
        }
    }

    /// Open the URL `openUrl` carries (the Hero's `IMDb` link): the scheme
    /// gate runs first — the url comes from the window, so only an http or
    /// https URL reaches the opener, and any other scheme is logged and
    /// dropped. A failed spawn logs and changes nothing else.
    pub(super) fn open_gui_library_url(url: &str) {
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

    /// The id of the Emby or Subsonic track playing at the playhead
    /// (add-gui-library-panel, the Library's playing row): the Queue panel's
    /// own authority — the Owner status and the playback queue's item at the
    /// active index — read once for the frame's Library section, so the
    /// Library's playing row and the Queue's active slot cannot disagree.
    /// `None` while idle or while the active slot holds neither.
    #[must_use]
    pub fn gui_playing_track_id(&self) -> Option<String> {
        playing_track_id(&self.app)
    }
}

/// The id of the Emby or Subsonic track playing at the playhead: the Owner
/// status and the queue's item at the active index, or `None` while idle or
/// while the active slot holds neither. A Music row keys itself by this id.
fn playing_track_id(app: &App) -> Option<String> {
    let state = app.displayed_playback_state();
    if !state.active {
        return None;
    }
    match app.queue_item_at_playhead(state) {
        Some(mbv_queue::QueueItem::Emby(item)) => Some(item.id.clone()),
        Some(mbv_queue::QueueItem::Subsonic(item)) => Some(item.track_id.clone()),
        Some(_) | None => None,
    }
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
