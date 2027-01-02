//! Shared helpers for the Filesystem rename/delete test files (change
//! `filesystem-item-rename-delete`, tasks 4.1-4.4): the one readable root and
//! its sub-folder, the track row a folder listing lands, the stub `App` whose
//! Filesystem Service holds that tree, and the list-act and row-menu resolves
//! the menu tests share.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;
use mbv_music_model::MusicTrack;

/// The one readable Filesystem root these tests resolve against.
pub(super) const ROOT: &str = "/library/music";

/// The sub-folder inside [`ROOT`] the tree holds.
pub(super) const SUBFOLDER: &str = "/library/music/Jazz";

/// The track inside [`SUBFOLDER`] the tree holds.
pub(super) const TRACK: &str = "/library/music/Jazz/blue-in-green.flac";

/// One audio track as a folder listing lands it.
pub(super) fn track(id: &str, title: &str) -> MusicTrack {
    MusicTrack {
        id: id.to_owned(),
        title: title.to_owned(),
        album_id: String::new(),
        disc: 1,
        number: 1,
        duration_secs: 200,
        artist: String::new(),
    }
}

/// The Filesystem Music destination of the one seeded folder.
pub(super) fn dest() -> MusicDestination {
    MusicDestination::filesystem(0)
}

/// A stub `App` whose Filesystem Service holds [`ROOT`] readable, with the
/// sub-folder `Jazz` and `tracks` inside it, the Filesystem tab active, and
/// the Library panel focused.
pub(super) fn app_with_filesystem_tree(tracks: Vec<MusicTrack>) -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(ROOT, true)]);
    app.seed_filesystem_folder_listing_for_test(ROOT, &[(SUBFOLDER, "Jazz")], vec![]);
    app.seed_filesystem_folder_listing_for_test(SUBFOLDER, &[], tracks);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));
    app.set_panel_focus_for_test(PanelFocus::Library);
    app
}

/// Resolve a list act over the stub app and return the command.
pub(super) fn resolve_list(app: &mut App, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    with_stub_gui(app, |core| core.resolve_library_list(act))
}

/// Open the row menu on `key` and return its entries as `(label, destructive)`
/// pairs, or `None` when no menu opens.
pub(super) fn open_row_menu(app: &mut App, key: &GuiRowKey) -> Option<Vec<(String, bool)>> {
    let command = resolve_list(app, &GuiListAct::Menu(key.clone()))?;
    apply_gui_library_command(app, command);
    let menu = gui_library_row_menu(app)?;
    Some(
        menu.entries
            .iter()
            .map(|entry| (entry.label.clone(), entry.destructive))
            .collect(),
    )
}
