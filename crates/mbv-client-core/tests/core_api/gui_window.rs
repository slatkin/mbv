//! The GUI window's Client half (`add-gui-inline-video` row 11.2, design D16 to
//! D19): the Owner's focus request is handed out once with its token, and the
//! Owner's refusal of a second window ends the run through the quit edge with
//! nothing shown. The window's own presentation of both is the GUI Client's.

use mbv_client_core::LinkEventSender;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::{
    App, QUIT_REQUESTED, WindowFocusRequest, inject_local_events,
    make_local_daemon_app_stub_with_cmd_rx_and_compat,
};
use mbv_ctrl::CtrlCompatibility;
use mbv_ctrl::player::PlayerEvent;
use std::sync::atomic::Ordering;

/// An `App` attached to a local Owner, with the channel its player events
/// arrive on.
fn app_with_player_events() -> (App, LinkEventSender) {
    let (mut app, _cmd_rx) =
        make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), CtrlCompatibility::current());
    let events = inject_local_events(&mut app);
    (app, events)
}

/// The Owner's focus request is stored by the dispatch and handed out once, so
/// the window comes forward exactly one time.
#[test]
fn the_focus_request_is_handed_out_once_with_its_token() {
    let _guard = TestStateDirGuard::new();
    let (mut app, events) = app_with_player_events();
    events
        .send(PlayerEvent::FocusWindow {
            activation_token: Some("launch-activation-token-4b1d".to_string()),
        })
        .expect("the fixture's event channel is open");
    app.drain_player_event();

    assert_eq!(
        app.take_focus_window_request(),
        Some(WindowFocusRequest {
            activation_token: Some("launch-activation-token-4b1d".to_string()),
        })
    );
    assert!(app.take_focus_window_request().is_none());
}

/// The Owner's refusal of a second GUI window ends the run through the quit
/// edge, and shows nothing: no toast, no modal.
#[test]
fn the_refusal_ends_the_run_and_shows_nothing() {
    let _guard = TestStateDirGuard::new();
    let previous = QUIT_REQUESTED.swap(false, Ordering::Relaxed);
    let (mut app, events) = app_with_player_events();
    events
        .send(PlayerEvent::GuiWindowAlreadyOpen)
        .expect("the fixture's event channel is open");
    app.drain_player_event();

    let quit = QUIT_REQUESTED.load(Ordering::Relaxed);
    // The flag is process-wide, so the test puts back what it found: a later
    // test in this binary must not start with quit already requested.
    QUIT_REQUESTED.store(previous, Ordering::Relaxed);

    assert!(quit);
    assert_eq!(app.newest_toast_text(), "");
    assert!(app.pending_overlay_is_none_for_test());
}
