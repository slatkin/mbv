//! The GUI Library panel's multi-selection row menu (spec
//! `media-list-multi-select`, "Context menu acts on the whole multi-selection"):
//! the entries one menu over every marked row carries, and the execution each
//! entry runs. Each Service's own builder supplies its entries, so the GUI
//! reproduces neither the capability derivation nor the entry order; a Music
//! set, whose seam is the GUI's own, runs row by row.
//!
//! The block reads the `App` and the GUI Client's state, so each step takes both
//! and `super`'s entry points hand them over.

use mbv_emby_model::EmbyItem;
use mbv_queue::{FeedEntry, QueueItem};
use mbv_ui_model::context_menu::AudiobookshelfMenuTarget;
use mbv_ui_model::context_menu::ContextAction;
use mbv_ui_model::context_menu::ContextMenuEntry;
use mbv_ui_model::settings::PanelFocus;
use rand::seq::SliceRandom;

use super::GuiLibraryMenuRow;
use super::music_entry;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::item_actions::GuiLibraryMenuTarget;
use crate::gui_core::gui_library::music::MusicRowTarget;
use crate::gui_core::gui_library::tabs::MusicDestination;
use mbv_client_core::App;

/// The multi-selection menu for the rows a right press covered: each Service's
/// own builder over every row, and — for a set that spans Services — the Home
/// mixed menu's Play and Enqueue. Capability derivation and the entry order
/// stay in the core builders, so the GUI reproduces neither.
pub(super) fn selection_menu_entries(
    app: &App,
    rows: &[GuiLibraryMenuRow],
    targets: &[GuiLibraryMenuTarget],
) -> Option<Vec<ContextMenuEntry>> {
    if let Some(items) = emby_selection(targets) {
        // Continue Watching rows are the one library surface whose items can
        // leave the list, so Remove names every row only when all of them can
        // (spec `media-list-multi-select`, "Remove is offered only for
        // removable lists").
        let continue_watching = targets.iter().all(|target| {
            matches!(
                target,
                GuiLibraryMenuTarget::Home {
                    continue_watching: true,
                    ..
                }
            )
        });
        return App::build_emby_selection_menu(&items, continue_watching, PanelFocus::Library)
            .map(|menu| menu.entries);
    }
    if let Some(audiobookshelf) = audiobookshelf_selection(targets) {
        return Some(app.build_audiobookshelf_menu_entries(&audiobookshelf));
    }
    if let Some(entries) = feed_selection(targets) {
        return Some(App::build_feeds_menu_entries(&entries));
    }
    if music_selection(targets).is_some() {
        return Some(music_selection_entries());
    }
    // A set that spans Services names no Service's own action set: Play and
    // Enqueue over the rows themselves, in display order (spec
    // `home-latest-sections`, "Home actions resolve the row's own section and
    // Service identity").
    Some(App::build_home_mixed_menu_entries(&home_selection_items(
        app, rows,
    )?))
}

/// The items of an all-Emby set: a destination row, a Home row, and a Global
/// Search hit are the same item to the shared builder. `None` when any row
/// belongs to another Service.
fn emby_selection(targets: &[GuiLibraryMenuTarget]) -> Option<Vec<EmbyItem>> {
    targets
        .iter()
        .map(|target| match target {
            GuiLibraryMenuTarget::Library { item, .. }
            | GuiLibraryMenuTarget::Home { item, .. }
            | GuiLibraryMenuTarget::EmbyItem { item } => Some(item.clone()),
            GuiLibraryMenuTarget::Music { .. }
            | GuiLibraryMenuTarget::Audiobookshelf(_)
            | GuiLibraryMenuTarget::Feed(_)
            | GuiLibraryMenuTarget::FilesystemFolder { .. } => None,
        })
        .collect()
}

/// The targets of an all-Audiobookshelf set, and `None` when any row belongs
/// to another Service.
fn audiobookshelf_selection(
    targets: &[GuiLibraryMenuTarget],
) -> Option<Vec<AudiobookshelfMenuTarget>> {
    targets
        .iter()
        .map(|target| match target {
            GuiLibraryMenuTarget::Audiobookshelf(target) => Some(target.clone()),
            GuiLibraryMenuTarget::Library { .. }
            | GuiLibraryMenuTarget::Home { .. }
            | GuiLibraryMenuTarget::EmbyItem { .. }
            | GuiLibraryMenuTarget::Feed(_)
            | GuiLibraryMenuTarget::Music { .. }
            | GuiLibraryMenuTarget::FilesystemFolder { .. } => None,
        })
        .collect()
}

/// The entries of an all-Feeds set, and `None` when any row belongs to another
/// Service.
fn feed_selection(targets: &[GuiLibraryMenuTarget]) -> Option<Vec<FeedEntry>> {
    targets
        .iter()
        .map(|target| match target {
            GuiLibraryMenuTarget::Feed(entry) => Some(entry.clone()),
            GuiLibraryMenuTarget::Library { .. }
            | GuiLibraryMenuTarget::Home { .. }
            | GuiLibraryMenuTarget::EmbyItem { .. }
            | GuiLibraryMenuTarget::Audiobookshelf(_)
            | GuiLibraryMenuTarget::Music { .. }
            | GuiLibraryMenuTarget::FilesystemFolder { .. } => None,
        })
        .collect()
}

/// The rows of an all-Music set with their destinations, and `None` when any
/// row belongs to another Service.
fn music_selection(
    targets: &[GuiLibraryMenuTarget],
) -> Option<Vec<(MusicDestination, MusicRowTarget)>> {
    targets
        .iter()
        .map(|target| match target {
            GuiLibraryMenuTarget::Music { dest, target } => Some((*dest, target.clone())),
            GuiLibraryMenuTarget::Library { .. }
            | GuiLibraryMenuTarget::Home { .. }
            | GuiLibraryMenuTarget::EmbyItem { .. }
            | GuiLibraryMenuTarget::Audiobookshelf(_)
            | GuiLibraryMenuTarget::Feed(_)
            | GuiLibraryMenuTarget::FilesystemFolder { .. } => None,
        })
        .collect()
}

/// The queue items a Home multi-selection names, in display order: the rows'
/// own stable identities, which the mixed menu's actions resolve themselves.
fn home_selection_items(app: &App, rows: &[GuiLibraryMenuRow]) -> Option<Vec<QueueItem>> {
    rows.iter()
        .map(|row| match row {
            GuiLibraryMenuRow::Home(home) => {
                app.home_stable_target(&home.clone().into_home_item_target())
            }
            GuiLibraryMenuRow::Emby(_)
            | GuiLibraryMenuRow::Music { .. }
            | GuiLibraryMenuRow::Audiobookshelf(_)
            | GuiLibraryMenuRow::Feed(_)
            | GuiLibraryMenuRow::Search(_)
            | GuiLibraryMenuRow::FilesystemFolder { .. } => None,
        })
        .collect()
}

/// The Music multi-selection menu: a Music row carries no played state and no
/// favourite flag, so Play, Shuffle, and Enqueue are its whole standard set
/// (spec `context-menu`, "Library lists share one standard action set").
fn music_selection_entries() -> Vec<ContextMenuEntry> {
    vec![
        music_entry("Play", ContextAction::Play),
        music_entry("Shuffle", ContextAction::ShuffleMusicRow),
        music_entry("Enqueue", ContextAction::Enqueue),
    ]
}

/// Run one entry of a multi-selection menu (spec `media-list-multi-select`,
/// "Context menu acts on the whole multi-selection"): every entry acts on all
/// the rows, so the core runs one bulk action, and a Music set — whose seam is
/// the GUI's own — runs row by row.
pub(super) fn run_selection_menu_entry(
    app: &mut App,
    gui: &mut GuiClientState,
    targets: &[GuiLibraryMenuTarget],
    action: Option<ContextAction>,
) {
    let Some(action) = action else {
        return;
    };
    if let Some(music) = music_selection(targets) {
        run_music_selection_entry(app, gui, &music, &action);
        return;
    }
    app.execute_context_action_with_stores(Some(action), None, Some(gui));
}

/// Run one Music multi-selection entry: `Play` plays the first row and appends
/// the rest in display order, Shuffle orders the rows at random first, and
/// `Enqueue` appends every row. A row the seam no longer resolves changes
/// nothing.
fn run_music_selection_entry(
    app: &mut App,
    gui: &GuiClientState,
    music: &[(MusicDestination, MusicRowTarget)],
    action: &ContextAction,
) {
    let mut rows = music.to_vec();
    match action {
        ContextAction::Play | ContextAction::ShuffleMusicRow => {
            if matches!(action, ContextAction::ShuffleMusicRow) {
                rows.shuffle(&mut rand::rng());
            }
            let mut rows = rows.into_iter();
            if let Some((dest, target)) = rows.next() {
                crate::gui_core::gui_library::item_actions::play_music_row(
                    app, gui, dest, &target, false,
                );
            }
            for (dest, target) in rows {
                crate::gui_core::gui_library::item_actions::enqueue_music_row(
                    app, gui, dest, &target, None,
                );
            }
        }
        ContextAction::Enqueue => {
            for (dest, target) in rows {
                crate::gui_core::gui_library::item_actions::enqueue_music_row(
                    app, gui, dest, &target, None,
                );
            }
        }
        _ => {}
    }
}
