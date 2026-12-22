use crate::gui_launch_state::{load_gui_launch_state_at, save_gui_launch_state_at};
use crate::{
    GUI_LAUNCH_STATE_VERSION, GuiDestinationCollections, GuiLaunchCollectionTarget,
    GuiLaunchIncomingDays, GuiLaunchIncomingWindow, GuiLaunchLayout, GuiLaunchListLayout,
    GuiLaunchListPick, GuiLaunchPickScope, GuiLaunchState, GuiLaunchSummaryMode,
    GuiLaunchSummaryPrefs, TabIdentity, TestTempDir, first_launch,
};
use mbv_queue::ServiceKind;

// Focused filesystem tests for the GUI launch location
// (`gui_launch_state.rs`). Hermetic by construction: every test writes through
// the explicit-path `_at` variants into fresh `TestTempDir` scratch
// directories (uuid-qualified, removed on drop), so no test touches the real
// state dir or a sibling test's files.

/// The identity of the Music destination the location names.
fn music_destination() -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: "lib-music".to_string(),
    }
}

/// The identity of a feed-view library that holds a rolling window.
fn homevideos_destination() -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: "lib-homevideos".to_string(),
    }
}

/// The GUI launch location a Music session with two selected groups leaves.
fn two_group_location() -> GuiLaunchState {
    GuiLaunchState {
        version: GUI_LAUNCH_STATE_VERSION,
        destination: music_destination(),
        collections: vec![GuiDestinationCollections {
            destination: music_destination(),
            target: GuiLaunchCollectionTarget::Music,
            group_ids: vec!["grp-hiphop".to_string(), "grp-soul".to_string()],
            order: None,
            picks: Vec::new(),
        }],
        sorts: Vec::new(),
        layouts: vec![GuiLaunchListLayout {
            destination: music_destination(),
            layout: GuiLaunchLayout::Large,
        }],
        pinned: false,
        picks: vec![GuiLaunchListPick {
            destination: TabIdentity::Home,
            scope: GuiLaunchPickScope::Primary,
            item_key: "home-continue:item-1".to_string(),
        }],
        playlists_pick: Some("pl-1".to_string()),
        incoming_windows: Vec::new(),
        summary_prefs: Vec::new(),
        view_modes: Vec::new(),
        rail_pins: Vec::new(),
    }
}

/// The GUI launch location a session that changed two summary panels leaves:
/// the carousel that hides played rows, and the list that shows them
/// (change `library-summary-panel` design D6).
fn summary_prefs_location() -> GuiLaunchState {
    GuiLaunchState {
        summary_prefs: vec![
            GuiLaunchSummaryPrefs {
                destination: music_destination(),
                mode: GuiLaunchSummaryMode::Carousel,
                hide_played: true,
            },
            GuiLaunchSummaryPrefs {
                destination: TabIdentity::Home,
                mode: GuiLaunchSummaryMode::List,
                hide_played: false,
            },
        ],
        ..first_launch()
    }
}

/// The GUI launch location a session that widened one feed-view library's
/// rolling window leaves.
fn window_location() -> GuiLaunchState {
    GuiLaunchState {
        incoming_windows: vec![GuiLaunchIncomingWindow {
            destination: homevideos_destination(),
            days: GuiLaunchIncomingDays::Days30,
        }],
        ..first_launch()
    }
}

#[test]
fn gui_launch_state_round_trips_a_two_group_location() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    let state = two_group_location();

    save_gui_launch_state_at(&path, &state).unwrap();

    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written["layouts"][0]["layout"], "large");
    assert_eq!(load_gui_launch_state_at(&path), Some(state));
}

/// A file an earlier build wrote without the layouts field still loads, as no
/// saved layout: the destination and its collections survive
/// (gui-library-first-layout design D7).
#[test]
fn gui_launch_state_without_layouts_loads_as_no_saved_layout() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    let mut value = serde_json::to_value(two_group_location()).unwrap();
    value.as_object_mut().unwrap().remove("layouts");
    value.as_object_mut().unwrap().remove("picks");
    value.as_object_mut().unwrap().remove("playlists_pick");
    std::fs::write(&path, value.to_string()).unwrap();

    let loaded = load_gui_launch_state_at(&path).expect("the older file loads");

    assert_eq!(loaded.layouts, Vec::new());
    assert_eq!(loaded.picks, Vec::new());
    assert_eq!(loaded.playlists_pick, None);
    assert_eq!(loaded.destination, music_destination());
    assert_eq!(loaded.collections, two_group_location().collections);
}

/// An aggregate destination's member selection round-trips under the new
/// on-disk target (change `aggregate-libraries` design D5): the entry names the
/// lead member's library id and the checked member ids.
#[test]
fn gui_launch_state_round_trips_an_aggregate_member_selection() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    let destination = TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: "lib-movies-lead".to_string(),
    };
    let state = GuiLaunchState {
        version: GUI_LAUNCH_STATE_VERSION,
        destination: destination.clone(),
        collections: vec![GuiDestinationCollections {
            destination,
            target: GuiLaunchCollectionTarget::Libraries,
            group_ids: vec!["lib-movies-second".to_string()],
            order: None,
            picks: Vec::new(),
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
    };

    save_gui_launch_state_at(&path, &state).unwrap();

    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written["collections"][0]["target"], "libraries");
    assert_eq!(load_gui_launch_state_at(&path), Some(state));
}

/// A file from a newer format never mis-resolves into stale identities: the
/// loader rejects it, so the start falls back to the Client's first choices.
#[test]
fn gui_launch_state_wrong_version_loads_none() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    std::fs::write(&path, r#"{"version":999,"destination":{"type":"home"}}"#).unwrap();

    assert_eq!(load_gui_launch_state_at(&path), None);
}

/// An entry written before collections other than Music existed still loads:
/// the missing target means Music, the missing order means none, and the
/// checked groups and picks survive.
#[test]
fn gui_launch_state_without_target_or_order_loads_as_music() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    let mut value = serde_json::to_value(two_group_location()).unwrap();
    let entry = value["collections"][0].as_object_mut().unwrap();
    entry.remove("target");
    entry.remove("order");
    entry.remove("picks");
    std::fs::write(&path, value.to_string()).unwrap();

    let loaded = load_gui_launch_state_at(&path).expect("the old file loads");

    assert_eq!(
        loaded.collections[0].target,
        GuiLaunchCollectionTarget::Music
    );
    assert_eq!(loaded.collections[0].order, None);
    assert_eq!(loaded.collections[0].picks, Vec::new());
    assert_eq!(
        loaded.collections[0].group_ids,
        two_group_location().collections[0].group_ids
    );
}

/// A file an earlier build wrote without the pinned flag still loads, as
/// unpinned, and its destination restores (design D6).
#[test]
fn gui_launch_state_without_pinned_loads_as_unpinned() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    let mut value = serde_json::to_value(two_group_location()).unwrap();
    value.as_object_mut().unwrap().remove("pinned");
    std::fs::write(&path, value.to_string()).unwrap();

    let loaded = load_gui_launch_state_at(&path).expect("the older file loads");

    assert!(!loaded.pinned);
    assert_eq!(loaded.destination, music_destination());
}

/// A file that holds the Panel focus an earlier build saved still loads: the
/// field is ignored, and its destination restores (design D5).
#[test]
fn gui_launch_state_with_a_saved_panel_focus_still_loads_its_destination() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    std::fs::write(
        &path,
        r#"{"version":1,"destination":{"type":"home"},"panel_focus":"queue"}"#,
    )
    .unwrap();

    let loaded = load_gui_launch_state_at(&path).expect("the older file loads");

    assert_eq!(loaded.destination, TabIdentity::Home);
}

/// The GUI's Reset UI State clears the launch location (D10): after a save
/// and a clear, the next start restores nothing. A file that is already
/// absent is a cleared state, not a failure.
#[test]
fn gui_launch_state_clear_removes_the_location_and_a_missing_file_is_success() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");

    crate::clear_gui_launch_state_at(&path).expect("clearing a missing file succeeds");

    save_gui_launch_state_at(&path, &two_group_location()).unwrap();
    assert!(load_gui_launch_state_at(&path).is_some());

    crate::clear_gui_launch_state_at(&path).unwrap();

    assert_eq!(load_gui_launch_state_at(&path), None);
    crate::clear_gui_launch_state_at(&path).expect("a second clear still succeeds");
}

/// Each summary preference round-trips under its `snake_case` mode name, and
/// Hide played survives beside it (change `library-summary-panel` design D6).
#[test]
fn gui_launch_state_round_trips_summary_prefs() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    let state = summary_prefs_location();

    save_gui_launch_state_at(&path, &state).unwrap();

    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written["summary_prefs"][0]["mode"], "carousel");
    assert_eq!(written["summary_prefs"][1]["mode"], "list");
    assert_eq!(load_gui_launch_state_at(&path), Some(state));
}

/// A file an earlier build wrote without the summary fields still loads, as no
/// saved preference and no saved window: the version is not bumped, and the
/// destination and its collections survive (design D6).
#[test]
fn gui_launch_state_without_summary_fields_loads_as_no_saved_summary_state() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    let mut value = serde_json::to_value(two_group_location()).unwrap();
    value.as_object_mut().unwrap().remove("summary_prefs");
    value.as_object_mut().unwrap().remove("incoming_windows");
    std::fs::write(&path, value.to_string()).unwrap();

    let loaded = load_gui_launch_state_at(&path).expect("the older file loads");

    assert_eq!(loaded.summary_prefs, Vec::new());
    assert_eq!(loaded.incoming_windows, Vec::new());
    assert_eq!(loaded.destination, music_destination());
}

/// A file an earlier build wrote with the window field's old name still loads
/// its windows: `feed_incoming_windows` is an alias of `incoming_windows`, so
/// a widened homevideos window survives the rename (design D6).
#[test]
fn gui_launch_state_legacy_feed_incoming_windows_loads_as_incoming_windows() {
    let scratch = TestTempDir::new();
    let path = scratch.join("gui_launch_state.json");
    let mut value = serde_json::to_value(window_location()).unwrap();
    let object = value.as_object_mut().unwrap();
    let windows = object.remove("incoming_windows").unwrap();
    object.insert("feed_incoming_windows".to_string(), windows);
    std::fs::write(&path, value.to_string()).unwrap();

    let loaded = load_gui_launch_state_at(&path).expect("the older file loads");

    assert_eq!(loaded.incoming_windows, window_location().incoming_windows);
}
