//! A Movies library's launch entries (change `movies-grouped-tree-view` design
//! D7): the view mode saves in `movies_view_modes` and the grouped tree's open
//! section under the `Movies` collection target, both keyed by the
//! destination's stable identity, and both restore on the next start. Reset UI
//! State clears the session's mode and open section.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;

/// The stub's Movies library id.
const MOVIES: &str = "lib-movies";

/// A stub `App` whose one library is the active Movies destination.
fn movies_launch_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = MOVIES.into();
    library.collection_type = "movies".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// The view mode the GUI holds for the stub's one Movies library.
fn held_mode() -> Option<GuiMoviesViewMode> {
    stub_gui_state(|gui| gui.movies_view_modes.first().map(|(_, mode)| *mode))
}

/// The section the GUI holds open for the stub's one Movies library.
fn held_section() -> Option<GuiMoviesSection> {
    stub_gui_state(|gui| gui.movies_open_sections.get(&0).copied().flatten())
}

/// Contract (design D7): the mode and the open section save under the
/// destination's identity, and a fresh start restores both from the file. The
/// section is a letter group, because an entry naming a summary band (`recent`,
/// `favourites`) restores every section closed (change `library-summary-panel`
/// design D6).
#[test]
fn a_saved_movies_mode_and_open_section_restore() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut source = movies_launch_app();
    let open = GuiListAct::OpenCollection(Some(GuiRowKey::new("movies-section:group-a-c")));
    crate::gui_core::test_support::with_stub_gui(&mut source, |core| {
        core.resolve_library_list(&open);
    });
    apply_gui_library_command(
        &mut source,
        GuiLibraryCommand::MoviesSetViewMode {
            lib_idx: 0,
            mode: GuiMoviesViewMode::Flat,
        },
    );
    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut source, |core| core.gui_launch_state());
    assert_eq!(
        saved.movies_view_modes,
        vec![mbv_config::GuiLaunchMoviesViewMode {
            destination: emby_library_identity(MOVIES),
            mode: mbv_config::GuiLaunchMoviesMode::Flat,
        }]
    );
    let entry = saved.collections.first().expect("the open section saves");
    assert_eq!(entry.target, mbv_config::GuiLaunchCollectionTarget::Movies);
    assert_eq!(entry.group_ids, ["group-a-c".to_string()].as_slice());

    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");
    // The Client state belongs to one Client, so the fresh start begins with a
    // fresh one: the mode and the section must come from the file.
    stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut restored = movies_launch_app();
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut restored, &loaded),
        GuiLaunchOpen::Opened(_)
    ));
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut restored,
        &loaded,
        &loaded.destination
    ));

    assert_eq!(held_mode(), Some(GuiMoviesViewMode::Flat));
    assert_eq!(held_section(), GuiMoviesSection::from_key("group-a-c"));
}

/// Contract (design D7): a file with no Movies entry restores nothing, so a
/// library opens Grouped with every section closed.
#[test]
fn a_launch_file_without_movies_entries_restores_none() {
    let mut app = movies_launch_app();
    let state = mbv_config::first_launch();
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut app, &state),
        GuiLaunchOpen::Opened(_)
    ));

    assert_eq!((held_mode(), held_section()), (None, None));
}

/// Contract (design D2): Reset UI State clears the session's Movies mode and
/// open section.
#[test]
fn reset_ui_state_clears_the_movies_mode_and_open_section() {
    let mut app = movies_launch_app();
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::MoviesSetViewMode {
            lib_idx: 0,
            mode: GuiMoviesViewMode::Flat,
        },
    );
    stub_gui_state(|gui| {
        gui.movies_open_sections
            .insert(0, GuiMoviesSection::from_key("group-a-c"));
    });

    crate::gui_core::test_support::with_stub_gui(
        &mut app,
        crate::gui_core::GuiCore::reset_gui_ui_state,
    );

    assert_eq!((held_mode(), held_section()), (None, None));
}
