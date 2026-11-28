//! The GUI Library's Shows data path through the GUI tick (add-gui-library-
//! panel design D12, row 7.1, contract a): the App actions the later core
//! surface's commands will apply seed the selection and start the mode's
//! root load, and the tick's library drain applies the fetch completion
//! through the App arms — the same arms the presenting Client's shell drain
//! joins. The Emby answers come from the in-memory mock transport, so no
//! request leaves the process, and no live Owner, Service, or window runs
//! (design D13).

use mbv_client_core::ClientTickHost;
use mbv_gui::gui_core::GuiCore;
use mbv_gui::gui_core::test_support::GuiStateSeams;
use mbv_net::mock_http::MockHttp;

use super::{LIB_EVENT_BOUND, TestCore};
use crate::{test_core_with, test_emby_client};

/// A Shows library's series listing, as the mode load's ranged fetch
/// returns it.
const SERIES: &str = r#"{"Items":[{"Id":"series-a","Name":"Alfred","Type":"Series"},{"Id":"series-b","Name":"Bridgerton","Type":"Series"}],"TotalRecordCount":2}"#;

/// The empty answer the open's eager Upcoming snapshot returns, so the later
/// All series load's response is the one the mode's rows read.
const NO_PREMIERES: &str = r#"{"Items":[],"TotalRecordCount":0}"#;

/// A core thread over an App whose Emby runtime holds a client over `http`,
/// with a Shows library seeded as the active destination: an empty root
/// level with no resolved TV mode, as a first open finds it. The seeding
/// lands after the core exists, so the construction's launch Home load saw
/// no Service and scripts no mock answer (design D13).
fn shows_core(http: &MockHttp) -> TestCore {
    let (app, _cmd_rx) = mbv_client_core::stub_app_with_queue_and_cmd_rx(0);
    let mut test = test_core_with(app);
    test.core
        .app_mut()
        .seed_gui_tv_library_for_test(test_emby_client(http));
    test
}

/// Pump GUI ticks until the root level holds rows: the fetch worker's
/// completion lands on the lib channel, and each round blocks for one more
/// of them instead of sleeping between steps.
fn pump_until_root_rows(test: &mut TestCore) {
    loop {
        assert!(test.core.step(), "the core thread never quits mid-drain");
        if test
            .core
            .app_mut()
            .tv_root_item_ids_for_test(0)
            .as_ref()
            .is_some_and(|ids| !ids.is_empty())
        {
            return;
        }
        assert!(
            test.core
                .app_mut()
                .drain_lib_event_blocking_for_test(LIB_EVENT_BOUND),
            "the All series mode's root load sent no further completion"
        );
    }
}

/// Opening the Shows library lands the series root rows on the App through
/// the GUI tick (row 7.1, contract a; gui-collection-dropdown design D8): the
/// open runs the TUI's own All series load, and the tick's `drain_lib_event`
/// applies the refresh completion's App arm. The mock answers each request by
/// its own path, so the open's eager Upcoming snapshot and the series load
/// cannot take each other's answer.
#[test]
fn opening_shows_in_all_mode_lands_the_series_root_rows_on_the_tick() {
    let http = MockHttp::new();
    http.respond_when("IncludeItemTypes=Series", 200, SERIES);
    http.respond_when("/Shows/Upcoming", 200, NO_PREMIERES);
    let mut test = shows_core(&http);

    open_shows(&mut test, 0);
    pump_until_root_rows(&mut test);

    assert_eq!(
        test.core.app_mut().tv_root_item_ids_for_test(0),
        Some(vec!["series-a".to_string(), "series-b".to_string()]),
        "the series root rows land on the App the GUI tick drains"
    );
}

/// Open one Shows library through the GUI core over the `App` the test holds.
fn open_shows(test: &mut TestCore, lib_idx: usize) {
    let mut core = GuiCore::new(std::mem::replace(
        test.core.app_mut(),
        mbv_gui::test_support::handoff_app(),
    ));
    core.gui_tv_open(lib_idx);
    *test.core.app_mut() = core.into_app();
}
