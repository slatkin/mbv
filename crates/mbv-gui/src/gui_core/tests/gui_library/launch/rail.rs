//! A navigation-rail pin in the launch file (change
//! `add-miniview-navigation-rail` design D5): the pins save in rail order and
//! restore on the next start, a pin of a library the launched catalogue does
//! not present stays saved, and the second restore the landing catalogue brings
//! does not undo an unpin.

use super::*;
use mbv_config::{GuiRailPin, TabIdentity};

/// The stub's one library, so the catalogue presents a destination and the
/// launch opens on it.
const PRESENT: &str = "lib-movies";

/// A stub `App` whose one library is a presented destination.
fn rail_launch_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = PRESENT.into();
    library.collection_type = "movies".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// The pin of a library the launched catalogue does not hold.
fn absent_library_pin() -> GuiRailPin {
    GuiRailPin::Destination {
        destination: TabIdentity::ServiceLibrary {
            kind: ServiceKind::Emby,
            library_id: "lib-gone".to_owned(),
        },
    }
}

/// The launch state a test restores from: the pins it names, and nothing else.
fn launch_state(pins: Vec<GuiRailPin>) -> mbv_config::GuiLaunchState {
    let mut state = mbv_config::first_launch();
    state.rail_pins = pins;
    state
}

/// Contract (design D5; spec `gui-navigation-rail`, "Pins persist"): a pin of a
/// library the launched catalogue does not present stays in the store and in
/// the saved file, in rail order, so a later launch that presents the library
/// shows its section again. The rail's resolution leaves it out of the frame
/// (row 3.4).
#[test]
fn a_pin_of_an_absent_library_stays_saved() {
    let mut app = rail_launch_app();
    let state = launch_state(vec![absent_library_pin(), GuiRailPin::Queue]);
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut app, &state),
        GuiLaunchOpen::Opened(_)
    ));

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.gui_launch_state());

    assert_eq!(saved.rail_pins, state.rail_pins, "the absent library's pin");
}

/// Contract (design D5; spec `gui-navigation-rail`, "Pins persist"): the
/// restore runs again when the catalogue lands, and it installs the saved pins
/// only while the session has not changed them, so an unpin the user made
/// before that second restore stays unpinned.
#[test]
fn a_second_restore_does_not_undo_an_unpin() {
    let mut app = rail_launch_app();
    let state = launch_state(vec![GuiRailPin::Queue, GuiRailPin::Playlists]);
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut app, &state),
        GuiLaunchOpen::Opened(_)
    ));
    crate::gui_core::test_support::stub_gui_state(|gui| gui.rail_pins.toggle(GuiRailPin::Queue));
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut app, &state),
        GuiLaunchOpen::Opened(_)
    ));

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.gui_launch_state());

    assert_eq!(
        saved.rail_pins,
        vec![GuiRailPin::Playlists],
        "the unpin survives the second restore"
    );
}
