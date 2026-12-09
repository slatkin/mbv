//! The Audiobooks destination's contracts (add-gui-library-panel design D12,
//! row 9.1): the presented tabs name both Audiobookshelf destinations — the
//! book libraries as Audiobooks and the podcast libraries as Podcasts (row
//! 10.1) — and the open-destination command activates the book library through
//! the same presented-position gate every destination shares.

use mbv_client_core::ClientTickHost;
use mbv_queue::ServiceKind;
use mbv_ui_model::tab_selection::TabSelection;

use super::send_library;

/// A core thread over an App whose catalog holds one Audiobookshelf book
/// library and one podcast library, with no Emby library: the Audiobooks and
/// Podcasts destinations are the presented ones (rows 9.1 and 10.1).
fn audiobooks_core() -> crate::TestCore {
    let mut test = crate::test_core(0);
    test.core.app_mut().seed_gui_abs_libraries_for_test();
    test
}

/// The presented tabs carry both Audiobookshelf destinations (row 9.1,
/// contract c; row 10.1 presents Podcasts): the Audiobooks destination joins
/// the presented set with its library's label and the podcast library joins
/// with its own, so the top bar paints both and the launch restore's fallback
/// reads the same set.
#[test]
fn the_presented_tabs_carry_the_book_library_and_the_podcast_library() {
    let test = audiobooks_core();

    let tabs = test.core.gui_library_tabs_for_test();
    let labels: Vec<&str> = tabs.tabs.iter().map(|tab| tab.label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Audiobooks", "Podcasts"],
        "each Audiobookshelf library presents its own destination"
    );
}

/// The open-destination command activates the book library (row 9.1): the
/// Audiobooks tab's position opens it, and the active destination's kind is
/// the Audiobooks one the frame path and the open step read.
#[test]
fn the_open_destination_command_opens_the_audiobooks_tab() {
    let mut test = audiobooks_core();

    let position = test
        .core
        .gui_library_tabs_for_test()
        .tabs
        .iter()
        .find(|tab| tab.label == "Audiobooks")
        .map(|tab| tab.position)
        .expect("the presented tabs carry the Audiobooks tab");
    send_library(
        &mut test,
        mbv_gui::bridge::library::GuiLibraryCommand::OpenDestination { position },
    );

    let app = test.core.app_mut();
    assert_eq!(
        app.tab_for_test(),
        TabSelection::library(ServiceKind::Audiobookshelf, 0),
        "the Audiobooks destination is active"
    );
    assert_eq!(
        test.core
            .gui_active_destination_for_test()
            .and_then(mbv_gui::gui_core::GuiDestinationKind::library_index),
        Some(0),
        "the active destination's kind is the Audiobooks one"
    );
}
