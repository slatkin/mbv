//! One GUI window in the core thread (`mbv_gui::core_thread`):
//! `add-gui-inline-video` design D16 and D19. The Owner's request that this
//! window come forward reaches the window as its own event, once, and the
//! Owner's refusal of a second window ends the run through the quit edge with
//! nothing shown. No window, no live Owner, and no activation runs.

use mbv_client_core::{ClientTickHost, WindowFocusRequest};
use mbv_ctrl::player::PlayerEvent;

use crate::{assert_no_batch, test_core_with};

/// A stored focus request reaches the window once (design D19): the tick that
/// stores it pushes it to the window's channel, and the next tick finds the
/// App's slot empty — the request is handed out once, so the window brings
/// itself forward once.
#[test]
fn a_stored_focus_request_reaches_the_window_once() {
    let (app, events) = mbv_client_core::stub_app_with_local_daemon_events(2);
    events
        .send(PlayerEvent::FocusWindow {
            activation_token: Some("launch-token-2b97".to_owned()),
        })
        .unwrap();
    let mut test = test_core_with(app);

    assert!(test.core.step());
    let request = test
        .focus_window
        .try_recv()
        .expect("the window receives the request to come forward");
    assert_eq!(
        request,
        WindowFocusRequest {
            activation_token: Some("launch-token-2b97".to_owned()),
        }
    );

    assert!(test.core.step());
    test.focus_window
        .try_recv()
        .expect_err("the request is handed out once");
}

/// The Owner's refusal of a second GUI window ends the run through the quit
/// edge (design D16): the dispatch arm sets the run-loop quit signal, the
/// window closes, and nothing is shown — the refused window sends no toast
/// section and reports no exit message. This is the second window's whole
/// answer, so a launch that raced past the launch check shows nothing at all.
#[test]
fn the_window_hello_refusal_ends_the_run_through_the_quit_edge_with_no_toast() {
    let (app, events) = mbv_client_core::stub_app_with_local_daemon_events(2);
    events.send(PlayerEvent::GuiWindowAlreadyOpen).unwrap();
    let mut test = test_core_with(app);

    assert!(!test.core.step(), "the refusal ends the run");
    test.quits
        .try_recv()
        .expect("the quit edge closed the window");
    test.quits
        .try_recv()
        .expect_err("the run ended on one quit edge");
    assert_no_batch(&test.batches);
    assert!(
        test.core.app_mut().exit_message().is_none(),
        "the refusal reports no message: the refused window shows nothing"
    );
}
