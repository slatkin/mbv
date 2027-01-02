//! The GUI Library panel's item menu (add-gui-library-panel design D8): the
//! frame's carried menu types, and the GUI core's half that builds the shared
//! context menu for one item and runs a chosen entry. The entry indexes are the
//! shared builder's, so a window that paints only some of the entries still
//! executes the one it painted. The TUI's own menu paths do not change.
//!
//! The block runs one step over its own `App` and reads and writes the GUI
//! Client's state for the row menu the window last named (design D4), so each
//! entry is a free function that takes the `App` and that state and the
//! `impl GuiCore` block hands it both.

use mbv_queue::QueueItem;
use mbv_ui_model::context_menu::AudiobookshelfMenuTarget;
use mbv_ui_model::context_menu::ContextAction;
use mbv_ui_model::context_menu::ContextMenuEntry;
use mbv_ui_model::settings::PanelFocus;

use super::GuiHomeRowId;
use super::GuiLibraryCommand;
use super::item_actions::GuiLibraryMenuTarget;
use super::music::MusicRowTarget;
use super::tabs::MusicDestination;
use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::intent::GuiListAct;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_client_state::GuiLibraryRowMenuTargets;
use mbv_client_core::App;

mod search;
mod selection;

use self::selection::{run_selection_menu_entry, selection_menu_entries};

/// The row one Library menu names: the window sends it with `rowMenu` and
/// echoes it back with `menuEntry`, so the App rebuilds the same entries the
/// frame painted. A destination row keeps its stable Service id and the
/// provider that painted it, so its menu resolves through that provider's own
/// store and never through whichever destination happens to be active; a Home
/// row keeps its own stable identity, because its menu resolves through the
/// Home sources rather than a destination's store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiLibraryMenuRow {
    /// A row of an Emby destination (Music, Shows, Favourites, or a plain
    /// Emby library), by the row's Service id.
    Emby(String),
    /// A Music row of the destination `dest` (add-subsonic-service design D3):
    /// the neutral album or track `target` names, which that destination's own
    /// album store holds. A Music row is no `EmbyItem`, so it never resolves
    /// through the Emby stores.
    Music {
        dest: MusicDestination,
        target: MusicRowTarget,
    },
    /// An Audiobooks or Podcasts row, by the row's Service id.
    Audiobookshelf(String),
    /// A Feeds row, by the row's Service id.
    Feed(String),
    /// A Home row, by its stable identity.
    Home(GuiHomeRowId),
    /// A Global Search results row, by the hit's own Service-qualified key: a
    /// hit is a row of no destination, and the Search store holds the identity
    /// its menu is built from.
    Search(String),
    /// A Filesystem Folders-view row (change `filesystem-item-rename-delete`,
    /// task 4.1, design D4 item 2): the folder `dir` under the member library
    /// `member_idx` of `dest`, or the track `track_id` inside it when the row
    /// is a track row.
    FilesystemFolder {
        dest: MusicDestination,
        member_idx: usize,
        dir: String,
        track_id: Option<String>,
    },
}

/// The Library item menu the frame's `rowMenu` section carries: the row the
/// entries are about, and the TUI menu builder's entries in the builder's
/// order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiLibraryRowMenu {
    pub row: GuiLibraryMenuRow,
    pub entries: Vec<GuiLibraryMenuItem>,
}

/// One entry of the GUI Library panel's item menu (design D8): the label the
/// row menu paints, the key hint its surface shows when the entry has one, and
/// the entry's index in the shared builder's order — the index a chosen entry
/// sends back, so a window that paints only some of the entries (the
/// Hero's More actions drops its duplicated ones) still executes the entry it
/// painted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiLibraryMenuItem {
    pub label: String,
    pub key_hint: Option<String>,
    pub index: usize,
    /// Whether the entry paints in the canvas's destructive tone (change
    /// `filesystem-item-rename-delete`, task 4.1): the flag derives from the
    /// entry's action, so a Delete entry paints the destructive tone under a
    /// divider, matching the Queue row menu's removals.
    pub destructive: bool,
}

impl GuiCore {
    /// The frame's form of the shared builder's menu entries (design D8): the
    /// builder's labels and key hints, indexed by the entry's position in the
    /// builder's order — the order the execution rebuild and every carried
    /// menu share.
    fn gui_library_menu_items(entries: Vec<ContextMenuEntry>) -> Vec<GuiLibraryMenuItem> {
        entries
            .into_iter()
            .enumerate()
            .map(|(index, entry)| GuiLibraryMenuItem {
                label: entry.label.to_string(),
                key_hint: entry.key_hint.map(str::to_string),
                index,
                destructive: is_destructive_entry(&entry),
            })
            .collect()
    }

    /// The item's menu entries for the frame (design D8): the shared builder's
    /// entries for `item_id` while the Library panel has Panel focus, which is
    /// also what `execute_context_action` needs to find the library. Entry
    /// indexes are the builder's, shared by every carried menu and by the
    /// execution rebuild — the Hero's More actions drops its own duplicate
    /// labels at paint time, never here. Empty when the item is gone, no menu
    /// applies, or another panel holds focus.
    pub fn gui_library_menu(
        &mut self,
        dest: MusicDestination,
        target: &MusicRowTarget,
    ) -> Vec<GuiLibraryMenuItem> {
        if !matches!(self.app.effective_panel_focus(), PanelFocus::Library)
            || !super::item_actions::music_row_known(&self.app, &self.gui, dest, target)
        {
            return Vec::new();
        }
        Self::gui_library_menu_items(music_entries(&self.app, &self.gui, dest, target))
    }

    /// The Filesystem Folders-view folder's menu entries for the frame
    /// (change `filesystem-item-rename-delete`, task 4.1, design D4 item 2):
    /// the shared builder's entries for the folder `dir` under the member
    /// library `member_idx`, indexed by the builder's order — the order the
    /// Hero's More-actions menu and the execution rebuild share. Empty when
    /// the member folder is gone or another panel holds focus.
    pub fn gui_filesystem_folder_menu(
        &mut self,
        member_idx: usize,
        dir: &str,
    ) -> Vec<GuiLibraryMenuItem> {
        if !matches!(self.app.effective_panel_focus(), PanelFocus::Library) {
            return Vec::new();
        }
        let Some(library) = self.app.filesystem_music_library_ref(member_idx) else {
            return Vec::new();
        };
        Self::gui_library_menu_items(filesystem_folder_entries(
            &self.app,
            &library.library_id,
            dir,
            None,
        ))
    }

    /// The right-click item menu for the frame's `rowMenu` section: the
    /// shared menu builder's full entries for the rows the row-menu command
    /// named, whichever destination painted them, deferring to nothing the Hero
    /// carries. `None` while no right-click has named a row, the named row is
    /// gone, or another panel holds focus.
    pub fn gui_library_row_menu(&mut self) -> Option<GuiLibraryRowMenu> {
        let app = &mut self.app;
        let gui = &self.gui;
        let target = gui.library_row_menu_target.clone()?;
        if !matches!(app.effective_panel_focus(), PanelFocus::Library) {
            return None;
        }
        let entries = library_menu_entries(app, gui, &target.rows)?;
        if entries.iter().all(|entry| entry.action.is_none()) {
            return None;
        }
        Some(GuiLibraryRowMenu {
            row: target.pressed,
            entries: Self::gui_library_menu_items(entries),
        })
    }

    /// The pressed row's menu identity, through the destination's own
    /// row-to-menu mapping: the `Menu` act a right press resolves to, read for
    /// the row it names.
    fn gui_library_menu_row(&mut self, key: &GuiRowKey) -> Option<GuiLibraryMenuRow> {
        match self.resolve_library_list(&GuiListAct::Menu(key.clone()))? {
            GuiLibraryCommand::RowMenu { pressed, .. } => Some(pressed),
            _ => None,
        }
    }

    /// The rows a row menu opened on `key` covers when the list's marks hold a
    /// multi-selection that includes it (spec `media-list-multi-select`,
    /// "Context menu acts on the whole multi-selection"): the pressed row, and
    /// every marked row in display order. `None` while the marks hold no such
    /// selection, so the menu covers the pressed row alone.
    pub(crate) fn gui_library_menu_selection(
        &mut self,
        list: &GuiListId,
        key: &GuiRowKey,
    ) -> Option<GuiLibraryRowMenuTargets> {
        let keys = self.gui.list_marks.context_selection(list, key)?;
        let pressed = self.gui_library_menu_row(key)?;
        let rows = keys
            .iter()
            .filter_map(|key| self.gui_library_menu_row(key))
            .collect::<Vec<_>>();
        (rows.len() > 1).then_some(GuiLibraryRowMenuTargets { pressed, rows })
    }

    /// Run the row menu's entry at `index` (design D8): the entry the frame
    /// painted, rebuilt from the rows the menu covers so the action targets
    /// them, resolved by stable id and never by the TUI's library cursor. The
    /// two actions whose shared executor resolves through the cursor (bare
    /// Play and bare Enqueue) run through the row's own destination path: an
    /// Emby Library row takes the GUI Library's explicit play and add (with
    /// the autoload rule), and a Home row takes the Home play and enqueue
    /// paths. The GUI never arms the TUI's `pending_overlay`.
    pub(super) fn run_gui_library_menu_entry(&mut self, row: &GuiLibraryMenuRow, index: usize) {
        let rows = self.gui_row_menu_rows(row);
        run_library_menu_entry(&mut self.app, &mut self.gui, &rows, index);
    }

    /// Run the Hero's menu entry at `index` for its picked row: the Hero's
    /// menu is the row's own single-row set, so it never reads the row menu's
    /// multi-selection.
    pub(super) fn run_gui_library_hero_menu_entry(
        &mut self,
        row: &GuiLibraryMenuRow,
        index: usize,
    ) {
        run_library_menu_entry(
            &mut self.app,
            &mut self.gui,
            std::slice::from_ref(row),
            index,
        );
    }

    /// The rows the open row menu covers for `row`: every row of the menu the
    /// state recorded for it, or `row` alone while the state holds no such
    /// menu (a press whose menu a destination change cleared).
    fn gui_row_menu_rows(&self, row: &GuiLibraryMenuRow) -> Vec<GuiLibraryMenuRow> {
        match &self.gui.library_row_menu_target {
            Some(target) if target.pressed == *row => target.rows.clone(),
            _ => vec![row.clone()],
        }
    }

    /// Shuffle the row (gui-row-hover-actions design D4): the row's hover
    /// Shuffle control runs the row menu's own shuffle entry, so the two
    /// cannot disagree. The row resolves through the same target and builder
    /// the row menu paints, and the first entry whose action is a shuffle runs
    /// through the same executor. A row whose menu carries no shuffle entry
    /// changes nothing.
    pub(super) fn shuffle_gui_library_row(&mut self, row: &GuiLibraryMenuRow) {
        let index = {
            let app = &mut self.app;
            let gui = &self.gui;
            menu_target(app, gui, row)
                .and_then(|target| single_menu_entries(app, gui, &target))
                .and_then(|entries| entries.iter().position(is_shuffle_entry))
        };
        if let Some(index) = index {
            run_library_menu_entry(
                &mut self.app,
                &mut self.gui,
                std::slice::from_ref(row),
                index,
            );
        } else {
            super::log_ignored_library_command(
                "shuffle",
                format_args!("the row's menu carries no shuffle entry"),
            );
        }
    }
}

/// Run the row menu's entry at `index` (design D8): the entry the frame
/// painted, rebuilt from the rows the menu covers so the action targets them,
/// resolved by stable id and never by the TUI's library cursor. The two
/// actions whose shared executor resolves through the cursor (bare Play and
/// bare Enqueue) run through the row's own destination path: an Emby Library
/// row takes the GUI Library's explicit play and add (with the autoload
/// rule), and a Home row takes the Home play and enqueue paths. The GUI never
/// arms the TUI's `pending_overlay`.
fn run_library_menu_entry(
    app: &mut App,
    gui: &mut GuiClientState,
    rows: &[GuiLibraryMenuRow],
    index: usize,
) {
    let Some(entries) = library_menu_entries(app, gui, rows) else {
        super::log_ignored_library_command(
            "menuEntry",
            format_args!("the row names nothing the Service data holds"),
        );
        return;
    };
    let action = entries
        .into_iter()
        .nth(index)
        .and_then(|entry| entry.action);
    let targets = menu_targets(app, gui, rows);
    match targets.as_slice() {
        [] => super::log_ignored_library_command(
            "menuEntry",
            format_args!("the rows name nothing the Service data holds"),
        ),
        [target] => run_single_menu_entry(app, gui, target, action),
        many => run_selection_menu_entry(app, gui, many, action),
    }
}

/// The shared GUI step for the Filesystem rename and delete actions (change
/// `filesystem-item-rename-delete`, task 4.1, design D4 item 7): the core's
/// shared executor names no overlay, so both actions are documented no-ops
/// there — the GUI opens the rename dialog and calls the delete request
/// itself. Returns whether the action was one of the two, so the caller's own
/// match never sees them.
fn run_filesystem_context_action(
    app: &mut App,
    gui: &mut GuiClientState,
    action: &ContextAction,
) -> bool {
    match action {
        ContextAction::FilesystemRename(target) => {
            crate::gui_core::gui_client_state::open_rename_filesystem_overlay(gui, target.clone());
            true
        }
        ContextAction::FilesystemDelete(targets) => {
            app.request_delete_filesystem_items(targets.clone());
            true
        }
        _ => false,
    }
}

/// Run a Filesystem Folders-view row's playback entry (change
/// `filesystem-item-rename-delete`, task 4.1, design D4 item 7): Play and
/// Shuffle run the folder play path (Shuffle with shuffle on), and Enqueue
/// runs the folder enqueue path, inside the row's own member library. Any
/// other action changes nothing.
fn run_filesystem_folder_playback(
    app: &mut App,
    action: &ContextAction,
    target: &GuiLibraryMenuTarget,
) {
    let GuiLibraryMenuTarget::FilesystemFolder {
        dest,
        library_root,
        dir,
        track_id,
    } = target
    else {
        return;
    };
    let library = mbv_music_model::MusicLibraryRef {
        service: dest.service,
        library_id: library_root.clone(),
    };
    match action {
        ContextAction::Play => {
            app.play_filesystem_folder(&library, dir, track_id.as_deref(), false);
        }
        ContextAction::ShuffleMusicRow => {
            app.play_filesystem_folder(&library, dir, track_id.as_deref(), true);
        }
        ContextAction::Enqueue => {
            app.enqueue_filesystem_folder(&library, dir, track_id.as_deref(), false, None);
        }
        _ => {}
    }
}

/// Run one entry of a single row's menu: the destination's own path for the
/// two cursor-resolved actions, and the shared executor for the rest.
fn run_single_menu_entry(
    app: &mut App,
    gui: &mut GuiClientState,
    target: &GuiLibraryMenuTarget,
    action: Option<ContextAction>,
) {
    // The shared GUI step of design D4 item 7 runs before the match: the
    // Filesystem rename and delete actions name no library row, so the
    // match below would drop them silently.
    if let Some(action) = action.as_ref()
        && run_filesystem_context_action(app, gui, action)
    {
        return;
    }
    match (action, target) {
        (Some(ContextAction::Play), GuiLibraryMenuTarget::Library { lib_idx, item }) => {
            super::item_actions::play_library_item(app, gui, *lib_idx, item.clone());
        }
        (Some(ContextAction::Enqueue), GuiLibraryMenuTarget::Library { item, .. }) => {
            super::item_actions::add_library_item(app, gui, &item.id, None);
        }
        // A Music row's entries run the Music seam's own intents
        // (add-subsonic-service design D12): the album, the track, or the
        // artist's albums the row names, inside its own member library, and
        // never the Emby item stores.
        (Some(ContextAction::Play), GuiLibraryMenuTarget::Music { dest, target }) => {
            super::item_actions::play_music_row(app, gui, *dest, target, false);
        }
        // An album or artist row's Shuffle runs the same seam play with shuffle
        // on, which is the entry its hover Shuffle control and the Hero's
        // Shuffle button both find (gui-row-hover-actions design D4).
        (Some(ContextAction::ShuffleMusicRow), GuiLibraryMenuTarget::Music { dest, target }) => {
            super::item_actions::play_music_row(app, gui, *dest, target, true);
        }
        (Some(ContextAction::Enqueue), GuiLibraryMenuTarget::Music { dest, target }) => {
            super::item_actions::enqueue_music_row(app, gui, *dest, target, None);
        }
        // A Filesystem Folders-view row's playback entries run the folder
        // play and enqueue paths (change `filesystem-item-rename-delete`,
        // task 4.1, design D4 item 7): the row's own member library decides
        // the fetch, never the tab the window shows last.
        (Some(action), GuiLibraryMenuTarget::FilesystemFolder { .. }) => {
            run_filesystem_folder_playback(app, &action, target);
        }
        // A Music row and a Filesystem Folders-view row offer no other entry:
        // a Music row carries no played state, no favourite flag, and no
        // folder of its own; a Filesystem row's rename and delete actions ran
        // in the shared step above. The shared executor's remaining actions
        // change nothing for either.
        (_, GuiLibraryMenuTarget::Music { .. } | GuiLibraryMenuTarget::FilesystemFolder { .. }) => {
        }
        // A music artist row's Play All, Shuffle, and Enqueue fetch the
        // artist's tracks through `get_artist_audio_tracks` (emby-favourites
        // design D8), so no path sends `ParentId=<artist id>`: the row menu's
        // folder actions run the artist path instead of the folder walk.
        (Some(ContextAction::PlayFolder(_)), GuiLibraryMenuTarget::Library { item, .. })
            if super::item_actions::is_music_artist(item) =>
        {
            super::favourites::play_favourite_artist(app, &item.id, false);
        }
        (Some(ContextAction::ShuffleFolder(_)), GuiLibraryMenuTarget::Library { item, .. })
            if super::item_actions::is_music_artist(item) =>
        {
            super::favourites::play_favourite_artist(app, &item.id, true);
        }
        (
            Some(ContextAction::EnqueueFolder(_)),
            GuiLibraryMenuTarget::Library { lib_idx, item },
        ) if super::item_actions::is_music_artist(item) => {
            super::favourites::enqueue_favourite_artist(app, *lib_idx, &item.id, None);
        }
        (
            Some(ContextAction::Play),
            GuiLibraryMenuTarget::Home {
                item,
                continue_watching,
            },
        ) => {
            app.home_play_target(QueueItem::Emby(Box::new(item.clone())), *continue_watching);
        }
        (
            Some(ContextAction::Enqueue),
            GuiLibraryMenuTarget::Home {
                item,
                continue_watching,
            },
        ) => {
            app.home_enqueue_target(
                QueueItem::Emby(Box::new(item.clone())),
                *continue_watching,
                None,
            );
        }
        // An Emby item no destination names (a Global Search hit) plays and
        // enqueues on the Home path, and no Continue Watching row sits behind
        // it to resume.
        (Some(ContextAction::Play), GuiLibraryMenuTarget::EmbyItem { item }) => {
            app.home_play_target(QueueItem::Emby(Box::new(item.clone())), false);
        }
        (Some(ContextAction::Enqueue), GuiLibraryMenuTarget::EmbyItem { item }) => {
            app.home_enqueue_target(QueueItem::Emby(Box::new(item.clone())), false, None);
        }
        // The row's own library rides the shared executor (the folder Play All,
        // the folder Shuffle, and every other entry it carries): the library
        // the row was painted from decides the fetch and the route, never the
        // tab the window shows last, so the row menu runs one action on every
        // screen — the Library panel, the pinned Queue view's Mini browse, and
        // the Hero's menu.
        (action, GuiLibraryMenuTarget::Library { lib_idx, .. }) => {
            app.execute_context_action_for_library(action, None, Some(*lib_idx), Some(gui));
        }
        // A Home row and a Global Search hit name no library: their folder
        // actions run with the broad playable fetch and the navigation
        // context's route, and the Continue Watching removal needs the row's
        // item, as the TUI's own Home menu passes it. Every other action
        // carries its own targets. The stores ride the dispatch so a favourite
        // write's landing flips this Client's own copies (emby-favourites
        // design D4).
        (
            action,
            GuiLibraryMenuTarget::Home { item, .. } | GuiLibraryMenuTarget::EmbyItem { item },
        ) => {
            app.execute_context_action_for_library(action, Some(item.clone()), None, Some(gui));
        }
        (action, _) => app.execute_context_action_with_stores(action, None, Some(gui)),
    }
}

/// Whether the entry's action shuffles the row (gui-row-hover-actions design
/// D4): the hover Shuffle control finds its entry by this question, never by
/// the entry's label or its fixed index.
fn is_shuffle_entry(entry: &ContextMenuEntry) -> bool {
    entry.action.as_ref().is_some_and(ContextAction::is_shuffle)
}

/// Whether the entry paints in the canvas's destructive tone (change
/// `filesystem-item-rename-delete`, task 4.1): a Filesystem Delete moves items
/// to Trash, so it paints the destructive tone under a divider, matching the
/// Queue row menu's removals. The flag derives from the action, never from the
/// label or the position.
fn is_destructive_entry(entry: &ContextMenuEntry) -> bool {
    matches!(
        entry.action.as_ref(),
        Some(ContextAction::FilesystemDelete(_))
    )
}

/// The entries the menu over `rows` carries: one row's own destination menu,
/// or the multi-selection set when the press covered several (standard-media-
/// context-menus design D3, spec `media-list-multi-select`).
fn library_menu_entries(
    app: &mut App,
    gui: &GuiClientState,
    rows: &[GuiLibraryMenuRow],
) -> Option<Vec<ContextMenuEntry>> {
    let targets = menu_targets(app, gui, rows);
    match targets.as_slice() {
        [] => None,
        [target] => single_menu_entries(app, gui, target),
        many => selection_menu_entries(app, rows, many),
    }
}

/// Every row's menu target, in display order: a row the Service data no longer
/// holds names nothing, so it contributes no entry and no action.
fn menu_targets(
    app: &App,
    gui: &GuiClientState,
    rows: &[GuiLibraryMenuRow],
) -> Vec<GuiLibraryMenuTarget> {
    rows.iter()
        .filter_map(|row| menu_target(app, gui, row))
        .collect()
}

/// The entries one row's destination builder produces for `target`
/// (standard-media-context-menus design D3): one builder per Service, so
/// the GUI carries the same standard action set the row menus do.
fn single_menu_entries(
    app: &mut App,
    gui: &GuiClientState,
    target: &GuiLibraryMenuTarget,
) -> Option<Vec<ContextMenuEntry>> {
    match target {
        GuiLibraryMenuTarget::Library { item, .. } => app
            .build_context_menu_for(Some(item.clone()), false, None)
            .map(|menu| menu.entries),
        GuiLibraryMenuTarget::Home {
            item,
            continue_watching,
        } => {
            let menu = if *continue_watching {
                app.build_continue_watching_context_menu(item)
            } else {
                app.build_explicit_item_context_menu(item)
            };
            menu.map(|menu| menu.entries)
        }
        GuiLibraryMenuTarget::EmbyItem { item } => app
            .build_explicit_item_context_menu(item)
            .map(|menu| menu.entries),
        GuiLibraryMenuTarget::Audiobookshelf(target) => {
            Some(app.build_audiobookshelf_menu_entries(std::slice::from_ref(target)))
        }
        GuiLibraryMenuTarget::Feed(entry) => {
            Some(App::build_feeds_menu_entries(std::slice::from_ref(entry)))
        }
        // A Music row is a neutral row, so the Emby builder cannot build its
        // menu: the seam's own actions are its whole entry set
        // (add-subsonic-service design D3, D12).
        GuiLibraryMenuTarget::Music { dest, target } => {
            Some(music_entries(app, gui, *dest, target))
        }
        // A Filesystem Folders-view row builds its own entries (change
        // `filesystem-item-rename-delete`, task 4.1, design D4 item 2): the
        // playback entries plus Rename and Delete when the eligibility gate
        // answers a target.
        GuiLibraryMenuTarget::FilesystemFolder {
            library_root,
            dir,
            track_id,
            ..
        } => Some(filesystem_folder_entries(
            app,
            library_root,
            dir,
            track_id.as_deref(),
        )),
    }
}

/// The Filesystem Folders-view row's entries (change
/// `filesystem-item-rename-delete`, task 4.1, design D4 item 2): a folder row
/// offers Play All, Shuffle, and Enqueue; a track row offers Play and Enqueue.
/// Both append Rename and Delete when `App::filesystem_item_target` answers a
/// target — a top-level aggregated library root row fails the gate (the root
/// is not strictly inside itself), so it omits them while sub-folders and
/// tracks include them.
fn filesystem_folder_entries(
    app: &App,
    library_root: &str,
    dir: &str,
    track_id: Option<&str>,
) -> Vec<ContextMenuEntry> {
    use mbv_ui_model::filesystem::FilesystemEntryKind;

    let mut entries = Vec::new();
    let target = if let Some(track_id) = track_id {
        entries.push(music_entry("Play", ContextAction::Play));
        entries.push(music_entry("Enqueue", ContextAction::Enqueue));
        app.filesystem_item_target(library_root, track_id, FilesystemEntryKind::File)
    } else {
        entries.push(music_entry("Play All", ContextAction::Play));
        entries.push(music_entry("Shuffle", ContextAction::ShuffleMusicRow));
        entries.push(music_entry("Enqueue", ContextAction::Enqueue));
        app.filesystem_item_target(library_root, dir, FilesystemEntryKind::Directory)
    };
    if let Some(target) = target {
        entries.push(music_entry(
            "Rename",
            ContextAction::FilesystemRename(target.clone()),
        ));
        entries.push(music_entry(
            "Delete",
            ContextAction::FilesystemDelete(vec![target]),
        ));
    }
    entries
}

/// The Music row's entries (add-subsonic-service design D3, D12): the actions
/// the Music seam answers for a neutral row. An album plays as the pre-seam
/// album menu's Play All, and an album or an artist row adds Shuffle between
/// Play and Enqueue — the entry the row's hover Shuffle control and the Hero's
/// Shuffle button find — while a track is no collection, so it offers Play and
/// Enqueue alone. Music ignores its played state everywhere, so no mark entry
/// applies, and a Grouped Music destination is excluded from favourites
/// everywhere (emby-favourites design D11), so no favourites entry applies
/// either: a Music destination is always the Grouped one.
///
/// A Filesystem Music row appends Rename and Delete after Enqueue when the
/// eligibility gate answers a target (change `filesystem-item-rename-delete`,
/// task 4.2, design D4 item 3): the owning member `music_row_destination`
/// answers decides the library root. An artist row constructs no target.
fn music_entries(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    target: &MusicRowTarget,
) -> Vec<ContextMenuEntry> {
    use mbv_ui_model::filesystem::FilesystemEntryKind;
    let mut entries = vec![music_entry(music_play_label(target), ContextAction::Play)];
    if !matches!(target, MusicRowTarget::Track { .. }) {
        entries.push(music_entry("Shuffle", ContextAction::ShuffleMusicRow));
    }
    entries.push(music_entry("Enqueue", ContextAction::Enqueue));
    let fs_target = (dest.service == mbv_music_model::MusicService::Filesystem)
        .then(|| {
            let library = super::item_actions::music_row_destination(app, gui, dest, target)
                .library_ref(app)?;
            let (path, kind) = match target {
                MusicRowTarget::Album(id) => (id, FilesystemEntryKind::Directory),
                MusicRowTarget::Track { track_id, .. } => (track_id, FilesystemEntryKind::File),
                MusicRowTarget::Artist(_) => return None,
            };
            app.filesystem_item_target(&library.library_id, path, kind)
        })
        .flatten();
    if let Some(fs_target) = fs_target {
        entries.push(music_entry(
            "Rename",
            ContextAction::FilesystemRename(fs_target.clone()),
        ));
        entries.push(music_entry(
            "Delete",
            ContextAction::FilesystemDelete(vec![fs_target]),
        ));
    }
    entries
}

/// The Play entry's label: an album row keeps the pre-seam album menu's Play
/// All, and a track or an artist row plays with plain Play.
fn music_play_label(target: &MusicRowTarget) -> &'static str {
    match target {
        MusicRowTarget::Album(_) => "Play All",
        MusicRowTarget::Track { .. } | MusicRowTarget::Artist(_) => "Play",
    }
}

/// One Music menu entry: the label the row menu paints, and the seam action a
/// chosen entry sends. Music names no key hint, as the TUI's music menus do
/// not.
fn music_entry(label: &'static str, action: ContextAction) -> ContextMenuEntry {
    ContextMenuEntry {
        label,
        action: Some(action),
        key_hint: None,
    }
}

/// The row a command named, resolved to its provider's menu target (design
/// D2): the row carries the provider that painted it, so each variant has one
/// lookup and no fallback — a press whose destination changed under a stale
/// frame still addresses the row it painted, and no active destination is
/// read.
fn menu_target(
    app: &App,
    gui: &GuiClientState,
    row: &GuiLibraryMenuRow,
) -> Option<GuiLibraryMenuTarget> {
    match row {
        GuiLibraryMenuRow::Emby(item_id) => emby_target(app, gui, item_id),
        // A Music row resolves through its own destination's album store
        // (add-subsonic-service design D3): a row the store no longer holds
        // names nothing, so its menu, play, and enqueue change nothing.
        GuiLibraryMenuRow::Music { dest, target } => super::item_actions::music_row_known(
            app, gui, *dest, target,
        )
        .then_some(GuiLibraryMenuTarget::Music {
            dest: *dest,
            target: target.clone(),
        }),
        GuiLibraryMenuRow::Audiobookshelf(item_id) => {
            super::item_actions::audiobookshelf_target(app, item_id)
                .map(GuiLibraryMenuTarget::Audiobookshelf)
        }
        GuiLibraryMenuRow::Feed(item_id) => {
            super::feeds::feed_entry(app, gui, item_id).map(GuiLibraryMenuTarget::Feed)
        }
        GuiLibraryMenuRow::Home(home) => {
            let target = home.clone().into_home_item_target();
            match app.home_stable_target(&target)? {
                QueueItem::Emby(item) => Some(GuiLibraryMenuTarget::Home {
                    item: *item,
                    continue_watching: target.is_continue(),
                }),
                QueueItem::Audiobookshelf(item) => Some(GuiLibraryMenuTarget::Audiobookshelf(
                    AudiobookshelfMenuTarget::for_item(&item),
                )),
                QueueItem::Feed(entry) => Some(GuiLibraryMenuTarget::Feed(entry)),
                // A track's Home menu target arrives with the Subsonic Music
                // library (task 9.1), so it names nothing until then. A
                // Filesystem item reaches no Home row until the Home fetch
                // dispatch answers one (`add-filesystem-service` task 8.2), so
                // it names nothing either.
                QueueItem::Twitch(_) | QueueItem::Subsonic(_) | QueueItem::Filesystem(_) => None,
            }
        }
        GuiLibraryMenuRow::Search(key) => self::search::search_menu_target(app, gui, key),
        // A Filesystem Folders-view row resolves through its member library's
        // own root (change `filesystem-item-rename-delete`, task 4.1): a row
        // whose member folder is gone names nothing.
        GuiLibraryMenuRow::FilesystemFolder {
            dest,
            member_idx,
            dir,
            track_id,
        } => {
            let library = app.filesystem_music_library_ref(*member_idx)?;
            Some(GuiLibraryMenuTarget::FilesystemFolder {
                dest: *dest,
                library_root: library.library_id,
                dir: dir.clone(),
                track_id: track_id.clone(),
            })
        }
    }
}

/// An Emby Library row's menu target: the item's own library store.
fn emby_target(app: &App, gui: &GuiClientState, item_id: &str) -> Option<GuiLibraryMenuTarget> {
    let (lib_idx, item) = super::item_actions::library_item(app, gui, item_id)?;
    Some(GuiLibraryMenuTarget::Library { lib_idx, item })
}
