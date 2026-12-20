//! A Movies library's launch entries (change `movies-grouped-tree-view` design
//! D7, and change `share-tree-accordion-and-view-modes` design D6): the view
//! mode saves in the shared `view_modes` entry and the grouped tree's open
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

/// The second stub's Movies library id, a library of the same kind.
const MOVIES_B: &str = "lib-movies-b";

/// A stub `App` whose two Movies libraries present destinations of their own,
/// so one save holds two open sections to order. Aggregation off keeps one
/// destination per library (change `aggregate-libraries` design D2).
fn two_movies_launch_app() -> App {
    let mut app = make_app_stub();
    app.config_for_test(|config| {
        config.library_aggregation.insert(
            "movies".to_string(),
            mbv_config::LibraryAggregation {
                aggregate_libraries: false,
                aggregate_name: None,
            },
        );
    });
    for (id, name) in [(MOVIES, "Movies"), (MOVIES_B, "Movies B")] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.into();
        library.collection_type = "movies".into();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app
}

/// The mode the Movies view paints for the stub's one library: the store's
/// saved key read back the way the projection reads it, and Grouped when the
/// store holds no key or a key no view offers.
fn painted_mode() -> GuiMoviesViewMode {
    let identity = emby_library_identity(MOVIES);
    stub_gui_state(|gui| {
        gui.view_modes
            .get(&identity)
            .and_then(GuiMoviesViewMode::from_key)
    })
    .unwrap_or_default()
}

/// The section the GUI holds open for the stub's one Movies library.
fn held_section() -> Option<GuiMoviesSection> {
    stub_gui_state(|gui| gui.movies_open.open(0))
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
        saved.view_modes,
        vec![mbv_config::GuiLaunchViewMode {
            destination: emby_library_identity(MOVIES),
            mode: "flat".to_owned(),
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

    assert_eq!(painted_mode(), GuiMoviesViewMode::Flat);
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

    assert_eq!(
        (painted_mode(), held_section()),
        (GuiMoviesViewMode::Grouped, None)
    );
}

/// Contract (change `share-tree-accordion-and-view-modes`, spec delta
/// `gui-client`, regression for issue #1143): a saved key that no Movies view
/// offers installs as the file holds it, so the library opens Grouped.
#[test]
fn a_saved_mode_no_movies_view_offers_opens_grouped() {
    let mut app = movies_launch_app();
    let mut state = mbv_config::first_launch();
    state.view_modes = vec![mbv_config::GuiLaunchViewMode {
        destination: emby_library_identity(MOVIES),
        mode: "carousel".to_owned(),
    }];
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut app, &state),
        GuiLaunchOpen::Opened(_)
    ));

    assert_eq!(painted_mode(), GuiMoviesViewMode::Grouped);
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
        gui.movies_open
            .set(0, GuiMoviesSection::from_key("group-a-c"));
    });

    crate::gui_core::test_support::with_stub_gui(
        &mut app,
        crate::gui_core::GuiCore::reset_gui_ui_state,
    );

    assert_eq!(
        (painted_mode(), held_section()),
        (GuiMoviesViewMode::Grouped, None)
    );
}

/// Contract (change `share-tree-accordion-and-view-modes`, regression for the
/// shared open-section store of commit 06961fd40): the save walks the presented
/// destinations in catalog order and reads each one's open section, so two
/// Movies trees that hold one save in the order the catalog and the file's
/// reader agree on, whatever order the store's hash put them in.
#[test]
fn the_saved_open_sections_follow_catalog_order() {
    let mut app = two_movies_launch_app();
    stub_gui_state(|gui| {
        gui.movies_open
            .set(1, GuiMoviesSection::from_key("group-a-c"));
        gui.movies_open
            .set(0, GuiMoviesSection::from_key("group-d-f"));
    });

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.gui_launch_state());

    let destinations: Vec<_> = saved
        .collections
        .iter()
        .map(|entry| entry.destination.clone())
        .collect();
    assert_eq!(
        destinations,
        vec![
            emby_library_identity(MOVIES),
            emby_library_identity(MOVIES_B),
        ],
        "the second library opens last in the store and still saves last"
    );
}
