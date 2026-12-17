//! The Library summary panel's launch entries and its Reset UI State (change
//! `library-summary-panel` design D6): each destination's view mode and Hide
//! played choice save in the file's `summary_prefs`, the rolling window its
//! `Recent` covers saves in the shared `incoming_windows`, both restore by the
//! destination's stable identity so two libraries of one kind keep their own
//! panel, an open-section entry naming a band the panel paints now restores
//! every tree group closed, and Reset UI State clears all of it.

use super::*;
use crate::bridge::frame::summary::{GuiSummaryMode, GuiSummaryTab};
use mbv_ui_model::feed::IncomingWindow;

/// The first stub feed-view library's id.
const YOUTUBE: &str = "lib-youtube";
/// The second stub feed-view library's id, a library of the first's kind.
const YOUTUBE_B: &str = "lib-youtube-b";
/// The stub Shows library's id.
const SHOWS: &str = "lib-tv";
/// The stub Movies library's id.
const MOVIES: &str = "lib-movies";

/// One library a launch test presents: its id, its name, and its Service
/// collection type.
fn stub_library(id: &str, name: &str, collection_type: &str) -> LibraryTab {
    let mut library = make_item(name, "CollectionFolder");
    library.id = id.into();
    library.collection_type = collection_type.into();
    library.is_folder = true;
    LibraryTab::new(library)
}

/// A stub `App` whose one Emby library is a feed-view `homevideos` library, the
/// destination whose summary `Recent` tab carries the rolling window.
fn summary_launch_app() -> App {
    let mut app = make_app_stub();
    app.push_library_for_test(stub_library(YOUTUBE, "YouTube", "homevideos"));
    app.config_for_test(|config| config.feed_view_libraries.push("YouTube".into()));
    app
}

/// A stub `App` whose two Emby libraries are feed-view `homevideos` libraries,
/// so one destination kind holds two destinations.
fn two_feed_view_launch_app() -> App {
    let mut app = make_app_stub();
    app.push_library_for_test(stub_library(YOUTUBE, "YouTube A", "homevideos"));
    app.push_library_for_test(stub_library(YOUTUBE_B, "YouTube B", "homevideos"));
    app.config_for_test(|config| {
        config.feed_view_libraries.push("YouTube A".into());
        config.feed_view_libraries.push("YouTube B".into());
    });
    app
}

/// A stub `App` presenting a Shows tree, a Movies tree, and a feed-view
/// `homevideos` tree: the three destinations a saved open-section entry can name
/// a summary band of.
fn three_trees_launch_app() -> App {
    let mut app = make_app_stub();
    app.push_library_for_test(stub_library(SHOWS, "Shows", "tvshows"));
    app.push_library_for_test(stub_library(MOVIES, "Movies", "movies"));
    app.push_library_for_test(stub_library(YOUTUBE, "YouTube", "homevideos"));
    app.config_for_test(|config| config.feed_view_libraries.push("YouTube".into()));
    app
}

/// The summary mode, Hide played choice, and rolling window the GUI holds for
/// `destination`.
fn held_summary(destination: &mbv_config::TabIdentity) -> (GuiSummaryMode, bool, IncomingWindow) {
    stub_gui_state(|gui| {
        (
            gui.summary_mode(destination),
            gui.summary_hide_played(destination),
            gui.incoming_window(destination),
        )
    })
}

/// One saved collection entry naming `keys` under `target`.
fn collection_entry(
    destination: mbv_config::TabIdentity,
    target: mbv_config::GuiLaunchCollectionTarget,
    keys: &[&str],
) -> mbv_config::GuiDestinationCollections {
    mbv_config::GuiDestinationCollections {
        destination,
        target,
        group_ids: keys.iter().map(ToString::to_string).collect(),
        order: None,
        picks: Vec::new(),
    }
}

/// A saved location whose three trees each name a summary band the panel paints
/// now: Shows `recent`, Movies `favourites`, and the feed-view library's
/// `incoming`.
fn moved_band_location() -> mbv_config::GuiLaunchState {
    mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: mbv_config::TabIdentity::Home,
        collections: vec![
            collection_entry(
                emby_library_identity(SHOWS),
                mbv_config::GuiLaunchCollectionTarget::Shows,
                &["recent"],
            ),
            collection_entry(
                emby_library_identity(MOVIES),
                mbv_config::GuiLaunchCollectionTarget::Movies,
                &["favourites"],
            ),
            collection_entry(
                emby_library_identity(YOUTUBE),
                mbv_config::GuiLaunchCollectionTarget::EmbyFeed,
                &["incoming"],
            ),
        ],
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        incoming_windows: Vec::new(),
        summary_prefs: Vec::new(),
        movies_view_modes: Vec::new(),
    }
}

/// Write `saved` and read it back, as a start reads the location its previous
/// session saved.
fn round_trip(saved: &mbv_config::GuiLaunchState) -> mbv_config::GuiLaunchState {
    mbv_config::save_gui_launch_state(saved).expect("the snapshot is written");
    mbv_config::load_gui_launch_state().expect("the snapshot is read")
}

/// Restore `loaded` over a fresh app of the same catalog, as a start runs the
/// launch location's two phases.
fn restore_location(app: &mut App, loaded: &mbv_config::GuiLaunchState) {
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(app, loaded),
        GuiLaunchOpen::Opened(_)
    ));
    assert!(crate::gui_core::test_support::restore_launch_collections(
        app,
        loaded,
        &mbv_config::TabIdentity::Home
    ));
}

/// Contract (design D6): a destination's summary mode, Hide played choice, and
/// rolling window save under its stable identity and restore from the file.
#[test]
fn a_saved_summary_preference_and_window_restore() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut source = summary_launch_app();
    stub_gui_state(|gui| {
        gui.set_summary_mode(emby_library_identity(YOUTUBE), GuiSummaryMode::List);
        gui.set_summary_hide_played(emby_library_identity(YOUTUBE), true);
        gui.set_incoming_window(emby_library_identity(YOUTUBE), IncomingWindow::Days14);
    });

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut source, |core| core.gui_launch_state());
    assert_eq!(
        saved.summary_prefs,
        vec![mbv_config::GuiLaunchSummaryPrefs {
            destination: emby_library_identity(YOUTUBE),
            mode: mbv_config::GuiLaunchSummaryMode::List,
            hide_played: true,
        }],
        "the mode and Hide played save under the destination's stable identity"
    );
    assert_eq!(
        saved.incoming_windows,
        vec![mbv_config::GuiLaunchIncomingWindow {
            destination: emby_library_identity(YOUTUBE),
            days: mbv_config::GuiLaunchIncomingDays::Days14,
        }],
        "the rolling window saves in the shared window table"
    );
    let loaded = round_trip(&saved);

    // The Client state belongs to one Client, so the fresh start begins with a
    // fresh one: the panel must come from the file.
    stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut restored = summary_launch_app();
    restore_location(&mut restored, &loaded);

    assert_eq!(
        held_summary(&emby_library_identity(YOUTUBE)),
        (GuiSummaryMode::List, true, IncomingWindow::Days14),
        "the saved panel and window install on the destination they name"
    );
}

/// Contract (design D6): two libraries of one kind keep their own summary mode,
/// Hide played choice, and rolling window, so neither destination's press lands
/// on the other's panel.
#[test]
fn two_libraries_of_one_kind_keep_their_own_summary() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut source = two_feed_view_launch_app();
    stub_gui_state(|gui| {
        gui.set_summary_mode(emby_library_identity(YOUTUBE), GuiSummaryMode::List);
        gui.set_summary_hide_played(emby_library_identity(YOUTUBE), true);
        gui.set_incoming_window(emby_library_identity(YOUTUBE), IncomingWindow::Days30);
        gui.set_incoming_window(emby_library_identity(YOUTUBE_B), IncomingWindow::Days14);
    });

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut source, |core| core.gui_launch_state());
    let loaded = round_trip(&saved);
    stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut restored = two_feed_view_launch_app();
    restore_location(&mut restored, &loaded);

    assert_eq!(
        held_summary(&emby_library_identity(YOUTUBE)),
        (GuiSummaryMode::List, true, IncomingWindow::Days30),
        "the library the session changed keeps its own panel"
    );
    assert_eq!(
        held_summary(&emby_library_identity(YOUTUBE_B)),
        (GuiSummaryMode::Carousel, false, IncomingWindow::Days14),
        "the other library of the same kind keeps the defaults it was saved with"
    );
}

/// Contract (design D6): a saved open-section entry naming a summary band the
/// panel paints now — Shows `recent`, Movies `favourites`, a feed-view library's
/// `incoming` — matches no remaining tree group, so it restores every group
/// closed.
#[test]
fn a_moved_summary_band_opens_no_tree_group() {
    let mut app = three_trees_launch_app();
    let state = moved_band_location();

    restore_location(&mut app, &state);

    let held = stub_gui_state(|gui| {
        (
            gui.shows_open_sections.get(&0).copied().flatten(),
            gui.movies_open_sections.get(&1).copied().flatten(),
            gui.emby_feed_open_groups.get(&2).cloned().flatten(),
        )
    });
    assert_eq!(
        held,
        (None, None, None),
        "every tree opens on all groups closed"
    );
}

/// Contract (design D6): Reset UI State clears the summary tab, mode, Hide
/// played choice, and rolling window of every destination, so each opens on its
/// defaults.
#[test]
fn reset_ui_state_clears_the_summary_state() {
    let mut app = summary_launch_app();
    stub_gui_state(|gui| {
        gui.set_summary_tab(emby_library_identity(YOUTUBE), GuiSummaryTab::Favourites);
        gui.set_summary_mode(emby_library_identity(YOUTUBE), GuiSummaryMode::List);
        gui.set_summary_hide_played(emby_library_identity(YOUTUBE), true);
        gui.set_incoming_window(emby_library_identity(YOUTUBE), IncomingWindow::Days30);
    });

    crate::gui_core::test_support::with_stub_gui(
        &mut app,
        crate::gui_core::GuiCore::reset_gui_ui_state,
    );

    let destination = emby_library_identity(YOUTUBE);
    let held = stub_gui_state(|gui| {
        (
            gui.summary_tab(&destination),
            gui.summary_mode(&destination),
            gui.summary_hide_played(&destination),
            gui.incoming_window(&destination),
        )
    });
    assert_eq!(
        held,
        (
            GuiSummaryTab::Recent,
            GuiSummaryMode::Carousel,
            false,
            IncomingWindow::Days7,
        ),
        "every summary store returns to the panel's defaults"
    );
}
