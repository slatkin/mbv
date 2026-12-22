//! The GUI launch location (add-gui-library-panel design D9): the exit save
//! into the GUI's own state file, and the start restore of the destination and
//! the saved album of its Music destinations. The state directory is a `TestStateDirGuard`
//! scratch path, and every Emby answer comes from the in-memory mock transport,
//! so no request leaves the process and no live Owner, Service, or window runs
//! (design D13).

use mbv_client_core::{ClientTickHost, stub_app_with_local_daemon_events, stub_app_with_queue};
use mbv_config::{
    GUI_LAUNCH_STATE_VERSION, GuiDestinationCollections, GuiGroupPick, GuiLaunchCollectionTarget,
    GuiLaunchState, TabIdentity, TestStateDirGuard, first_launch, load_gui_launch_state,
    save_gui_launch_state,
};
use mbv_emby_model::EmbyItem;
use mbv_gui::bridge::library::GuiLibraryCommand;
use mbv_gui::gui_core::test_support::GuiStateSeams;
use mbv_net::mock_http::MockHttp;
use mbv_queue::ServiceKind;
use mbv_ui_model::tab_selection::TabSelection;

use crate::{TestCore, test_core_with};

/// The library id and name the seeded Music tab holds.
const MUSIC_LIBRARY: (&str, &str) = ("lib-music", "Music");

/// The id of a Shows library tab the GUI presents as its own destination
/// (row 7.1).
const SHOWS_LIBRARY: (&str, &str) = ("lib-shows", "Shows");

/// The identity the saved location names for a library.
fn library_identity(library_id: &str) -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: library_id.to_string(),
    }
}

/// A core thread over an App that already holds the seeded grouped Music
/// library, so the saved location's restore runs at construction: the catalog
/// is present before the first step, and with no Service client the launch
/// Home load starts no Emby request and leaves the seeded tabs alone.
fn core_with_seeded_catalog(build: impl FnOnce(&mut mbv_client_core::App, &MockHttp)) -> TestCore {
    let http = MockHttp::new();
    let mut app = stub_app_with_queue(0);
    build(&mut app, &http);
    test_core_with(app)
}

/// Seed the grouped Music library without a Service client.
fn seed_music(app: &mut mbv_client_core::App, _http: &MockHttp) {
    app.seed_gui_music_library_tab_for_test();
}

/// Seed the grouped Music library and one Shows library the GUI presents, and
/// leave Home active.
fn seed_music_and_shows(app: &mut mbv_client_core::App, http: &MockHttp) {
    seed_music(app, http);
    app.push_library_tab_for_test(EmbyItem::folder(
        SHOWS_LIBRARY.0.into(),
        SHOWS_LIBRARY.1.into(),
        "tvshows".into(),
    ));
    let mut core = mbv_gui::gui_core::GuiCore::new(std::mem::replace(
        app,
        mbv_gui::test_support::handoff_app(),
    ));
    core.apply_gui_library_command(GuiLibraryCommand::OpenDestination { position: 0 }.into());
    *app = core.into_app();
}

/// A saved pin survives an orderly exit that sends no pin command (spec
/// `gui-pin-window` "The pinned state persists across launches"): a launch
/// whose window never re-accepts a pin holds the saved state, so the exit save
/// writes `pinned: true` back rather than the default. The announced Owner
/// shutdown ends the run with no window or live Owner (design D13).
#[test]
fn a_saved_pin_survives_an_orderly_exit_without_a_pin_command() {
    let _guard = TestStateDirGuard::new();
    save_gui_launch_state(&GuiLaunchState {
        pinned: true,
        ..first_launch()
    })
    .unwrap();
    let (app, events) = stub_app_with_local_daemon_events(2);
    events
        .send(mbv_ctrl::player::PlayerEvent::DaemonShutdownAnnounced)
        .unwrap();
    let mut test = test_core_with(app);

    test.core.run();

    let saved = load_gui_launch_state().expect("the saved GUI launch location loads");
    assert!(saved.pinned, "the held pin was saved at exit");
}

/// The start restore opens the saved destination and keeps the collection its
/// one key names, with the album its pick names (change
/// `tree-accordion-library-roots` design D9): the entry's single key is
/// Hip-Hop, which the library still holds.
#[test]
fn a_restored_location_opens_the_saved_collection() {
    let _guard = TestStateDirGuard::new();
    save_gui_launch_state(&music_location(
        &["grp-hiphop"],
        &[GuiGroupPick {
            group_id: "grp-hiphop".into(),
            album_id: "alb-ill".into(),
        }],
    ))
    .unwrap();

    let mut test = core_with_seeded_catalog(seed_music);

    assert_eq!(
        test.core.app_mut().tab_for_test(),
        TabSelection::library(ServiceKind::Emby, 0)
    );
    assert_eq!(
        test.core.app_mut().gui_music_open_collection_for_test(0),
        Some("grp-hiphop".to_string()),
        "the saved key is the destination's open collection"
    );
}

/// An older entry's checked set holds several keys, so it opens no collection
/// (change `tree-accordion-library-roots` design D9, spec "A Music destination
/// with no saved open collection SHALL open with every collection row closed"),
/// and the entry's album still restores: the Hero takes the saved album whatever
/// the keys say.
#[test]
fn an_old_two_key_entry_restores_no_open_collection() {
    let _guard = TestStateDirGuard::new();
    save_gui_launch_state(&music_location(
        &["grp-hiphop", "grp-gone"],
        &[GuiGroupPick {
            group_id: "grp-hiphop".into(),
            album_id: "alb-ill".into(),
        }],
    ))
    .unwrap();

    let mut test = core_with_seeded_catalog(seed_music);

    assert_eq!(
        test.core.app_mut().gui_music_open_collection_for_test(0),
        None,
        "several saved keys open nothing"
    );
    assert_eq!(
        test.core.app_mut().gui_music_saved_albums_for_test(0),
        Some(vec!["alb-ill".to_string()]),
        "the saved album survives the launch"
    );
}

/// A saved key the destination no longer holds restores no collection (change
/// `tree-accordion-library-roots` design D9, spec "A saved collection that the
/// destination no longer holds SHALL restore none"), so the destination opens
/// with every collection row closed.
#[test]
fn a_restored_collection_key_the_library_lost_opens_nothing() {
    let _guard = TestStateDirGuard::new();
    save_gui_launch_state(&music_location(
        &["grp-gone"],
        &[GuiGroupPick {
            group_id: "grp-gone".into(),
            album_id: "alb-gone".into(),
        }],
    ))
    .unwrap();

    let mut test = core_with_seeded_catalog(seed_music);

    assert_eq!(
        test.core.app_mut().gui_music_open_collection_for_test(0),
        None,
        "a key the library no longer holds opens no collection"
    );
}

/// A saved Music location: the destination's identity, and one entry whose keys
/// and picks name the collections and albums the launch file carries.
fn music_location(keys: &[&str], picks: &[GuiGroupPick]) -> GuiLaunchState {
    GuiLaunchState {
        version: GUI_LAUNCH_STATE_VERSION,
        destination: library_identity(MUSIC_LIBRARY.0),
        collections: vec![GuiDestinationCollections {
            destination: library_identity(MUSIC_LIBRARY.0),
            target: GuiLaunchCollectionTarget::Music,
            group_ids: keys.iter().map(ToString::to_string).collect(),
            order: None,
            picks: picks.to_vec(),
        }],
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        incoming_windows: Vec::new(),
        summary_prefs: Vec::new(),
        view_modes: Vec::new(),
        rail_pins: Vec::new(),
    }
}

/// Every start opens on Home, whatever destination the saved location holds;
/// the sticky part of the location is each destination's own selection, which
/// `a_saved_resting_destination_restores_before_the_user_opens_it` owns.
#[test]
fn every_start_opens_on_home_whatever_destination_was_saved() {
    let _guard = TestStateDirGuard::new();
    save_gui_launch_state(&GuiLaunchState {
        version: GUI_LAUNCH_STATE_VERSION,
        destination: library_identity(SHOWS_LIBRARY.0),
        collections: Vec::new(),
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        incoming_windows: Vec::new(),
        summary_prefs: Vec::new(),
        view_modes: Vec::new(),
        rail_pins: Vec::new(),
    })
    .unwrap();

    let mut test = core_with_seeded_catalog(seed_music_and_shows);

    assert_eq!(test.core.app_mut().tab_for_test(), TabSelection::Home);
}

/// Contract: a user selection or accordion change persists to the GUI launch
/// state file immediately on change (not waiting for an orderly exit), so
/// selections survive crashes and forced restarts.
#[test]
fn a_user_change_persists_launch_state_immediately_without_waiting_for_exit() {
    let _guard = TestStateDirGuard::new();
    let mut test = core_with_seeded_catalog(seed_music);
    assert!(
        load_gui_launch_state().is_none(),
        "construction alone writes no launch file"
    );
    test.tx
        .send(mbv_gui::core_thread::CoreInput::Pin(
            mbv_gui::gui_core::GuiPinCommand::Pinned(true),
        ))
        .unwrap();
    assert!(test.core.step(), "the core thread processed the input");
    let saved = load_gui_launch_state().expect("the launch state was written on change");
    assert!(saved.pinned, "the change reached disk immediately");
}
