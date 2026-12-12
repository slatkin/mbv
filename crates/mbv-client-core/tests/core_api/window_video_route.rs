//! The window video route's Client half (`add-gui-inline-video` row 6.2, design
//! D7): the offer follows the Client's reported availability, the
//! `video-in-window` setting, and the Owner's advertised capability; a state the
//! local Owner link was already sent sends nothing again; and the Owner's core
//! request is handed out once and answered for its run.

use std::sync::mpsc;

use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::{
    App, WindowVideoCoreRequest, inject_local_events,
    make_local_daemon_app_stub_with_cmd_rx_and_compat,
};
use mbv_ctrl::player::PlayerEvent;
use mbv_ctrl::{CTRL_CAP_WINDOW_VIDEO_ROUTE, CtrlCmd, CtrlCompatibility};
use mbv_ui_model::settings::SettingKey;

/// An `App` attached to a local Owner that advertises (`true`) or hides
/// (`false`) `window-video-route`, over the command channel the test holds.
fn app_attached_to_route_owner(advertised: bool) -> (App, mpsc::Receiver<CtrlCmd>) {
    let mut compatibility = CtrlCompatibility::current();
    compatibility.set(CTRL_CAP_WINDOW_VIDEO_ROUTE, advertised);
    let (app, cmd_rx) =
        make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), compatibility);
    // The construction synchronizes this Client's prefs to the Owner it
    // attaches to; the test sees only what its own actions send.
    while cmd_rx.try_recv().is_ok() {}
    (app, cmd_rx)
}

/// Assert the Owner received nothing more on its command channel.
fn assert_no_further_command(cmd_rx: &mpsc::Receiver<CtrlCmd>) {
    assert!(matches!(cmd_rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

/// Available and set on sends one offer, and repeating the state sends nothing.
#[test]
fn an_available_window_with_the_setting_on_offers_the_route_once() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_route_owner(true);
    app.handle_settings_activate(SettingKey::VideoInWindow);

    app.set_window_video_route_offer(true);
    app.set_window_video_route_offer(true);

    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::WindowVideoRouteOffer)
    ));
    assert_no_further_command(&cmd_rx);
}

/// The setting turned off withdraws the offer, once.
#[test]
fn turning_the_setting_off_withdraws_the_offer_once() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_route_owner(true);
    app.handle_settings_activate(SettingKey::VideoInWindow);
    app.set_window_video_route_offer(true);
    while cmd_rx.try_recv().is_ok() {}

    app.handle_settings_activate(SettingKey::VideoInWindow);
    app.run_periodic_maintenance();

    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::WindowVideoRouteWithdraw)
    ));
    assert_no_further_command(&cmd_rx);
}

/// An Owner without the capability is offered nothing, though the setting is on
/// and the window is available.
#[test]
fn an_owner_without_the_capability_is_offered_nothing() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_route_owner(false);
    app.handle_settings_activate(SettingKey::VideoInWindow);

    app.set_window_video_route_offer(true);

    assert_no_further_command(&cmd_rx);
}

/// The Owner's core request is stored by the dispatch, handed out once, and the
/// window's answer reaches the Owner for that run.
#[test]
fn the_core_request_is_handed_out_once_and_its_answer_names_the_run() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_route_owner(true);
    let events = inject_local_events(&mut app);
    events
        .send(PlayerEvent::WindowVideoCoreRequest {
            run: 7,
            socket_path: "/run/mbv/core-7.sock".to_string(),
            options: vec!["--vo=libmpv".to_string()],
        })
        .expect("the fixture's event channel is open");
    app.drain_player_event();

    assert_eq!(
        app.take_window_video_core_request(),
        Some(WindowVideoCoreRequest {
            run: 7,
            socket_path: "/run/mbv/core-7.sock".to_string(),
            options: vec!["--vo=libmpv".to_string()],
        })
    );
    assert!(app.take_window_video_core_request().is_none());

    assert!(app.reply_window_video_core(7, Err("no GL renderer".to_string())));
    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::WindowVideoCoreFailed { run: 7, ref reason }) if reason == "no GL renderer"
    ));
}
