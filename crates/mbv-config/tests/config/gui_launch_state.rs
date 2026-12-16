//! Launch-state contract for the homevideos tree's saved `Incoming` window
//! (`homevideos-grouped-tree-view` design D6). The field is a same-version
//! addition: an older launch file without it loads as no saved window, each
//! window round-trips under its on-disk name, and a window this build does not
//! know reads as seven days instead of costing the whole file.

use mbv_config::{
    GuiLaunchIncomingDays, GuiLaunchIncomingWindow, GuiLaunchState, TabIdentity, first_launch,
};
use mbv_queue::ServiceKind;

/// The destination a saved window belongs to: an Emby feed-view library.
fn homevideos_destination(library_id: &str) -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: library_id.to_string(),
    }
}

/// A launch location holding one saved `Incoming` window per destination.
fn location_with_windows() -> GuiLaunchState {
    GuiLaunchState {
        feed_incoming_windows: vec![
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

    assert_eq!(loaded.feed_incoming_windows, Vec::new());
    assert_eq!(loaded.destination, TabIdentity::Home);
}

/// The three windows round-trip under the on-disk names `7d`, `14d`, `30d`
/// (design D6).
#[test]
fn gui_launch_state_round_trips_seven_fourteen_and_thirty_day_windows() {
    let state = location_with_windows();

    let written = serde_json::to_value(&state).expect("the location serializes");
    assert_eq!(written["feed_incoming_windows"][0]["days"], "7d");
    assert_eq!(written["feed_incoming_windows"][1]["days"], "14d");
    assert_eq!(written["feed_incoming_windows"][2]["days"], "30d");

    let loaded: GuiLaunchState = serde_json::from_value(written).expect("the location loads");
    assert_eq!(loaded, state);
}

/// A window name this build does not know reads as seven days, and the rest of
/// the location survives (design D6: unknown values fall back to `7d`).
#[test]
fn gui_launch_state_unknown_incoming_window_reads_as_seven_days() {
    let mut written =
        serde_json::to_value(location_with_windows()).expect("the location serializes");
    written["feed_incoming_windows"][1]["days"] = serde_json::json!("90d");

    let loaded: GuiLaunchState = serde_json::from_value(written).expect("the location still loads");

    assert_eq!(
        loaded.feed_incoming_windows[1].days,
        GuiLaunchIncomingDays::Days7
    );
    assert_eq!(
        loaded.feed_incoming_windows[1].destination,
        homevideos_destination("lib-homevideos-b")
    );
    assert_eq!(
        loaded.feed_incoming_windows[2].days,
        GuiLaunchIncomingDays::Days30
    );
}
