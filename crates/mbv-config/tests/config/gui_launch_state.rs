//! Launch-state contract for a destination's saved `Incoming` window: an Emby
//! homevideos tree's (`homevideos-grouped-tree-view` design D6) and an
//! Audiobookshelf Podcasts library's, which share one per-destination table.
//! The field is a same-version addition: an older launch file without it loads
//! as no saved window, each window round-trips under its on-disk name, a
//! window this build does not know reads as seven days instead of costing the
//! whole file, and a file written under the field's old `feed_incoming_windows`
//! name still loads.

use mbv_config::{
    GUI_LAUNCH_STATE_VERSION, GuiDestinationCollections, GuiLaunchCollectionTarget,
    GuiLaunchIncomingDays, GuiLaunchIncomingWindow, GuiLaunchState, GuiRailPin, TabIdentity,
    first_launch,
};
use mbv_queue::ServiceKind;

/// The destination a saved window belongs to: an Emby feed-view library.
fn homevideos_destination(library_id: &str) -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: library_id.to_string(),
    }
}

/// The destination a saved Podcasts window belongs to: an Audiobookshelf
/// podcast library.
fn podcasts_destination(library_id: &str) -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind: ServiceKind::Audiobookshelf,
        library_id: library_id.to_string(),
    }
}

/// A launch location holding one saved `Incoming` window per destination.
fn location_with_windows() -> GuiLaunchState {
    GuiLaunchState {
        incoming_windows: vec![
            GuiLaunchIncomingWindow {
                destination: homevideos_destination("lib-homevideos-a"),
                days: GuiLaunchIncomingDays::Days7,
            },
            GuiLaunchIncomingWindow {
                destination: homevideos_destination("lib-homevideos-b"),
                days: GuiLaunchIncomingDays::Days14,
            },
            GuiLaunchIncomingWindow {
                destination: homevideos_destination("lib-homevideos-c"),
                days: GuiLaunchIncomingDays::Days30,
            },
        ],
        ..first_launch()
    }
}

/// A file an earlier build wrote without the field still loads, as no saved
/// window (design D6: the version is not bumped).
#[test]
fn gui_launch_state_without_incoming_windows_loads_as_no_saved_window() {
    let loaded: GuiLaunchState =
        serde_json::from_str(r#"{"version":1,"destination":{"type":"home"}}"#)
            .expect("an older launch file loads");

    assert_eq!(loaded.incoming_windows, Vec::new());
    assert_eq!(loaded.destination, TabIdentity::Home);
}

/// The three windows round-trip under the on-disk names `7d`, `14d`, `30d`
/// (design D6).
#[test]
fn gui_launch_state_round_trips_seven_fourteen_and_thirty_day_windows() {
    let state = location_with_windows();

    let written = serde_json::to_value(&state).expect("the location serializes");
    assert_eq!(written["incoming_windows"][0]["days"], "7d");
    assert_eq!(written["incoming_windows"][1]["days"], "14d");
    assert_eq!(written["incoming_windows"][2]["days"], "30d");

    let loaded: GuiLaunchState = serde_json::from_value(written).expect("the location loads");
    assert_eq!(loaded, state);
}

/// A window name this build does not know reads as seven days, and the rest of
/// the location survives (design D6: unknown values fall back to `7d`).
#[test]
fn gui_launch_state_unknown_incoming_window_reads_as_seven_days() {
    let mut written =
        serde_json::to_value(location_with_windows()).expect("the location serializes");
    written["incoming_windows"][1]["days"] = serde_json::json!("90d");

    let loaded: GuiLaunchState = serde_json::from_value(written).expect("the location still loads");

    assert_eq!(
        loaded.incoming_windows[1].days,
        GuiLaunchIncomingDays::Days7
    );
    assert_eq!(
        loaded.incoming_windows[1].destination,
        homevideos_destination("lib-homevideos-b")
    );
    assert_eq!(
        loaded.incoming_windows[2].days,
        GuiLaunchIncomingDays::Days30
    );
}

/// One saved `Incoming` window of an Audiobookshelf Podcasts library.
fn location_with_podcasts_window() -> GuiLaunchState {
    GuiLaunchState {
        incoming_windows: vec![GuiLaunchIncomingWindow {
            destination: podcasts_destination("lib-podcasts"),
            days: GuiLaunchIncomingDays::Days14,
        }],
        ..first_launch()
    }
}

/// An Audiobookshelf Podcasts window round-trips in the same per-destination
/// table an Emby homevideos window uses, under the destination identity that
/// tells the two apart.
#[test]
fn gui_launch_state_round_trips_an_audiobookshelf_podcasts_window() {
    let state = location_with_podcasts_window();

    let written = serde_json::to_value(&state).expect("the location serializes");
    assert_eq!(written["incoming_windows"][0]["days"], "14d");

    let loaded: GuiLaunchState = serde_json::from_value(written).expect("the location loads");
    assert_eq!(loaded, state);
}

/// A launch file an earlier build wrote under the field's old
/// `feed_incoming_windows` name still loads its windows.
#[test]
fn gui_launch_state_loads_windows_written_under_the_old_field_name() {
    let state = location_with_podcasts_window();
    let mut old_file = serde_json::to_value(&state).expect("the location serializes");
    let windows = old_file
        .as_object_mut()
        .and_then(|fields| fields.remove("incoming_windows"))
        .expect("the location writes its windows under the current name");
    old_file["feed_incoming_windows"] = windows;

    let loaded: GuiLaunchState =
        serde_json::from_value(old_file).expect("a launch file written under the old key loads");

    assert_eq!(loaded.incoming_windows, state.incoming_windows);
}

/// A location holding one open Movies section.
fn location_with_movies_state() -> GuiLaunchState {
    let destination = homevideos_destination("lib-movies");
    GuiLaunchState {
        collections: vec![GuiDestinationCollections {
            destination,
            target: GuiLaunchCollectionTarget::Movies,
            group_ids: vec!["group-a-c".to_string()],
            order: None,
            picks: Vec::new(),
        }],
        ..first_launch()
    }
}

/// The Movies collection target round-trips under its `snake_case` on-disk name.
#[test]
fn gui_launch_state_round_trips_movies_collection_target() {
    let state = location_with_movies_state();

    let written = serde_json::to_value(&state).expect("the location serializes");
    assert_eq!(written["collections"][0]["target"], "movies");

    let loaded: GuiLaunchState = serde_json::from_value(written).expect("the location loads");
    assert_eq!(loaded, state);
}

/// A launch file written by an older build with retired `view_modes` or
/// `movies_view_modes` fields still loads cleanly without failing.
#[test]
fn gui_launch_state_ignores_retired_view_modes_fields() {
    let loaded: GuiLaunchState = serde_json::from_str(
        r#"{"version":1,"destination":{"type":"home"},"view_modes":[{"destination":{"type":"home"},"mode":"flat"}],"movies_view_modes":[]}"#,
    )
    .expect("a launch file with retired view_modes fields loads");

    assert_eq!(loaded, first_launch());
}

/// The pins a rail holds, in rail order: the Queue first, then a destination,
/// then Playlists (`add-miniview-navigation-rail` design D5).
fn rail_pins() -> Vec<GuiRailPin> {
    vec![
        GuiRailPin::Queue,
        GuiRailPin::Destination {
            destination: homevideos_destination("lib-pinned"),
        },
        GuiRailPin::Playlists,
    ]
}

/// A launch location holding a pinned window's rail.
fn location_with_rail_pins() -> GuiLaunchState {
    GuiLaunchState {
        rail_pins: rail_pins(),
        ..first_launch()
    }
}

/// The rail paints its pins in the order the file saved them, so a round trip
/// of Queue, a destination, and Playlists keeps that order (design D5).
#[test]
fn gui_launch_state_round_trips_rail_pins_in_saved_order() {
    let state = location_with_rail_pins();

    let written = serde_json::to_value(&state).expect("the location serializes");
    let loaded: GuiLaunchState = serde_json::from_value(written).expect("the location loads");

    assert_eq!(loaded.rail_pins, rail_pins());
}

/// A file an earlier build wrote without `rail_pins` still loads, as no saved
/// pin (design D5: the version is not bumped).
#[test]
fn gui_launch_state_without_rail_pins_loads_as_no_saved_pin() {
    let loaded: GuiLaunchState =
        serde_json::from_str(r#"{"version":1,"destination":{"type":"home"}}"#)
            .expect("an older launch file loads");

    assert_eq!(loaded.rail_pins, Vec::new());
    assert_eq!(loaded.version, GUI_LAUNCH_STATE_VERSION);
}
